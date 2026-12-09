use crate::pipeline::PosePipeline;
use crate::state::{PhoneCommand, ServerHandle, SessionGuard, Update};
use crate::telemetry;
use crate::trackir_game::TrackIrGame;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use lookahead_protocol::mapping::MappingConfig;
use lookahead_protocol::packet::{COMPAT_LEVEL, MIN_PHONE_LEVEL, PROTOCOL_VERSION};
use sha2::Sha256;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::OwnedWriteHalf;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, Mutex};

type HmacSha256 = Hmac<Sha256>;

/// The phone pings every second, so this long with no line means it is gone without a goodbye
/// (Wi-Fi dropped, phone asleep). Without it such a session stayed "connected" forever.
const IDLE_TIMEOUT: Duration = Duration::from_secs(10);

/// Reads one line, giving up after [IDLE_TIMEOUT]. Ok(0) is a closed connection, as with read_line.
async fn read_line_timed<R: tokio::io::AsyncBufRead + Unpin>(reader: &mut R, line: &mut String) -> anyhow::Result<usize> {
    match tokio::time::timeout(IDLE_TIMEOUT, reader.read_line(line)).await {
        Ok(result) => Ok(result?),
        Err(_) => anyhow::bail!("no message from the phone for {} s", IDLE_TIMEOUT.as_secs()),
    }
}

pub struct TcpControlServer {
    pipeline: Arc<PosePipeline>,
    auth_key: Arc<tokio::sync::RwLock<String>>,
    handle: Arc<ServerHandle>,
}

impl TcpControlServer {
    pub fn new(handle: Arc<ServerHandle>, auth_key: Arc<tokio::sync::RwLock<String>>) -> Self {
        Self { pipeline: Arc::clone(&handle.pipeline), auth_key, handle }
    }

    pub async fn run(self, bind_addr: SocketAddr) -> anyhow::Result<()> {
        let listener = TcpListener::bind(bind_addr).await?;
        tracing::info!("TCP Control server listening on {}", bind_addr);

        loop {
            match listener.accept().await {
                Ok((stream, peer)) => {
                    tracing::info!("Client connected via TCP: {}", peer);
                    let pipeline = Arc::clone(&self.pipeline);
                    let auth_key = Arc::clone(&self.auth_key);
                    let handle = Arc::clone(&self.handle);

                    tokio::spawn(async move {
                        if let Err(e) = handle_client(stream, peer.ip(), pipeline, auth_key, handle).await {
                            tracing::warn!("Client connection ended: {}", e);
                        }
                    });
                }
                Err(e) => tracing::warn!("TCP accept error: {}", e),
            }
        }
    }
}

async fn handle_client(
    stream: TcpStream,
    peer: IpAddr,
    pipeline: Arc<PosePipeline>,
    auth_key: Arc<tokio::sync::RwLock<String>>,
    handle: Arc<ServerHandle>,
) -> anyhow::Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let mut line = String::new();

    if read_line_timed(&mut reader, &mut line).await? == 0 {
        return Ok(());
    }
    let Some(version) = hello_version(&line) else {
        writer.write_all(b"DENIED\n").await?;
        return Ok(());
    };

    if version != u32::from(PROTOCOL_VERSION) {
        // Shown only beside the connection hint while no phone is connected, and only for a while,
        // so an unauthenticated line cannot hide anything.
        handle.note_version_mismatch(version, u32::from(PROTOCOL_VERSION));
        writer.write_all(format!("DENIED v={PROTOCOL_VERSION}\n").as_bytes()).await?;
        return Ok(());
    }

    let key_text = auth_key.read().await.clone();
    let key = URL_SAFE_NO_PAD
        .decode(key_text.as_bytes())
        .map_err(|_| anyhow::anyhow!("invalid server pairing key"))?;
    if key.len() != 32 {
        writer.write_all(b"DENIED\n").await?;
        anyhow::bail!("pairing key must be 32 bytes");
    }

    let mut nonce = [0u8; 16];
    getrandom::getrandom(&mut nonce)
        .map_err(|e| anyhow::anyhow!("system random source failed: {e:?}"))?;
    let nonce_hex = encode_hex(&nonce);
    writer.write_all(format!("CHALLENGE {}\n", nonce_hex).as_bytes()).await?;
    writer.flush().await?;

    line.clear();
    if read_line_timed(&mut reader, &mut line).await? == 0 {
        return Ok(());
    }
    let Some(auth_hex) = line.trim().strip_prefix("AUTH ") else {
        writer.write_all(b"DENIED\n").await?;
        return Ok(());
    };
    let Ok(auth_bytes) = decode_hex(auth_hex) else {
        writer.write_all(b"DENIED\n").await?;
        return Ok(());
    };

    let mut mac = HmacSha256::new_from_slice(&key)?;
    mac.update(&nonce);
    if mac.verify_slice(&auth_bytes).is_err() {
        writer.write_all(b"DENIED\n").await?;
        tracing::warn!("Rejected client with invalid AUTH response");
        return Ok(());
    }

    let session = handle.phone_connected(peer);
    let ok = format!("OK name={} level={COMPAT_LEVEL}\n", percent_encode(crate::i18n::s().pc_name));
    writer.write_all(ok.as_bytes()).await?;
    writer.flush().await?;
    tracing::info!("Client authenticated over TCP");

    let writer = Arc::new(Mutex::new(writer));
    let pusher = tokio::spawn(push_to_phone(
        Arc::clone(&writer),
        handle.telemetry.clone(),
        handle.trackir_game.clone(),
        handle.subscribe_commands(),
    ));
    let result = command_loop(&mut reader, &writer, &pipeline, &session).await;
    pusher.abort();
    result
}

/// Forwards PC commands (e.g. Merkezle) immediately and telemetry at 5 Hz; while there is no
/// telemetry, repeats `active=0` every 2 s. The game status (`STATUS`) goes out when it changes
/// and every 2 s, so the phone knows a game is running even without telemetry.
async fn push_to_phone(
    writer: Arc<Mutex<OwnedWriteHalf>>,
    mut telemetry: tokio::sync::watch::Receiver<Option<lookahead_protocol::telemetry::TelemetrySharedData>>,
    mut trackir_game: tokio::sync::watch::Receiver<Option<TrackIrGame>>,
    mut commands: broadcast::Receiver<PhoneCommand>,
) {
    let mut interval = tokio::time::interval(Duration::from_millis(200));
    let mut idle_ticks = 0u32;
    let mut was_live = None;
    let mut status_ticks = 0u32;
    loop {
        let mut send_status = false;
        tokio::select! {
            _ = interval.tick() => {
                status_ticks += 1;
                if status_ticks >= 10 {
                    send_status = true;
                }
            }
            changed = trackir_game.changed() => {
                if changed.is_err() {
                    return;
                }
                send_status = true;
            }
            command = commands.recv() => {
                let line: &[u8] = match command {
                    Ok(PhoneCommand::Center) => b"CENTER\n",
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => return,
                };
                if writer.lock().await.write_all(line).await.is_err() {
                    return;
                }
                continue;
            }
        }
        if send_status {
            status_ticks = 0;
            let game = trackir_game.borrow_and_update().clone();
            let line = status_line(game.as_ref(), telemetry.borrow().is_some());
            if writer.lock().await.write_all(line.as_bytes()).await.is_err() {
                return;
            }
        }
        let current = *telemetry.borrow_and_update();
        let live = current.is_some();
        if !live && was_live == Some(false) && idle_ticks < 10 {
            idle_ticks += 1;
            continue;
        }
        idle_ticks = 0;
        was_live = Some(live);
        let line = telemetry::format_line(current.as_ref());
        if writer.lock().await.write_all(line.as_bytes()).await.is_err() {
            break;
        }
    }
}

/// `STATUS game=<any game> reading=<a TrackIR game polls> [name=<its program name>]`.
fn status_line(game: Option<&TrackIrGame>, telemetry_live: bool) -> String {
    let reading = game.is_some();
    let mut line = format!(
        "STATUS game={} reading={}",
        u8::from(reading || telemetry_live),
        u8::from(reading)
    );
    if let Some(name) = game.and_then(|g| g.name.as_deref()) {
        line.push_str(" name=");
        line.push_str(&percent_encode(name));
    }
    line.push('\n');
    line
}

async fn command_loop(
    reader: &mut BufReader<tokio::net::tcp::OwnedReadHalf>,
    writer: &Mutex<OwnedWriteHalf>,
    pipeline: &PosePipeline,
    session: &SessionGuard,
) -> anyhow::Result<()> {
    let mut line = String::new();
    // Allow APP to arrive after the first heartbeat.
    let mut level_known = false;
    let mut ping_seen = false;
    loop {
        line.clear();
        let bytes_read = read_line_timed(reader, &mut line).await?;
        if bytes_read == 0 {
            break;
        }

        match line.trim() {
            "PING" => {
                if ping_seen && !level_known {
                    level_known = true;
                    session.set_update(phone_update(0));
                }
                ping_seen = true;
                writer.lock().await.write_all(b"PONG\n").await?
            }
            cmd if cmd == "APP" || cmd.starts_with("APP ") => {
                level_known = true;
                session.set_update(phone_update(app_level(cmd)));
            }
            "CMD:CENTER" => {
                tracing::info!("Center command received from phone");
                pipeline.center().await;
                writer.lock().await.write_all(b"ACK:CENTER\n").await?;
            }
            cmd if cmd.starts_with("CMD:SETTINGS") => {
                parse_and_apply_settings(cmd, pipeline).await;
                writer.lock().await.write_all(b"SYNC_OK\n").await?;
            }
            _ => {}
        }
    }

    Ok(())
}

/// Which side to update for a phone at `level`: newer than us means this PC is behind; older is
/// fine down to [MIN_PHONE_LEVEL].
fn phone_update(level: u32) -> Option<Update> {
    match Update::needed(level, COMPAT_LEVEL) {
        Some(Update::Phone) if level >= MIN_PHONE_LEVEL => None,
        other => other,
    }
}

/// The version in `HELLO v=<n>`, or None for anything else.
fn hello_version(line: &str) -> Option<u32> {
    line.trim_end().strip_prefix("HELLO v=")?.parse().ok()
}

/// The level in `APP level=<n>`; 0 when it is missing.
fn app_level(cmd: &str) -> u32 {
    cmd.split_whitespace()
        .find_map(|part| part.strip_prefix("level="))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

/// The phone URL-decodes the name, so everything but unreserved ASCII is escaped.
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

fn decode_hex(input: &str) -> Result<Vec<u8>, ()> {
    if input.len() % 2 != 0 {
        return Err(());
    }
    input
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let high = (pair[0] as char).to_digit(16).ok_or(())?;
            let low = (pair[1] as char).to_digit(16).ok_or(())?;
            Ok(((high << 4) | low) as u8)
        })
        .collect()
}

async fn parse_and_apply_settings(cmd: &str, pipeline: &PosePipeline) {
    let mut config = MappingConfig::default();

    for part in cmd.split(';') {
        let mut kv = part.split('=');
        if let (Some(k), Some(v)) = (kv.next(), kv.next()) {
            match k {
                "yaw_sens" => {
                    if let Ok(val) = v.parse::<f32>() {
                        config.yaw_scale = val;
                    }
                }
                "pitch_sens" => {
                    if let Ok(val) = v.parse::<f32>() {
                        config.pitch_scale = val;
                    }
                }
                "roll" => {
                    config.roll_scale = if v == "1" { 1.0 } else { 0.0 };
                }
                _ => {}
            }
        }
    }

    pipeline.update_mapping(config).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_which_side_is_out_of_date() {
        assert_eq!(hello_version("HELLO v=2\n"), Some(2));
        assert_eq!(hello_version("GET / HTTP/1.1"), None);
        assert_eq!(app_level("APP level=3"), 3);
        assert_eq!(app_level("APP"), 0);
        assert_eq!(Update::needed(0, 1), Some(Update::Phone));
        assert_eq!(Update::needed(2, 1), Some(Update::Pc));
        assert_eq!(Update::needed(1, 1), None);
        assert_eq!(phone_update(0), Some(Update::Phone), "phones from before APP lack the bus class");
        assert_eq!(phone_update(1), Some(Update::Phone), "level-1 phones lack the bus class");
        assert_eq!(phone_update(COMPAT_LEVEL), None);
        assert_eq!(phone_update(COMPAT_LEVEL + 1), Some(Update::Pc));
    }

    #[test]
    fn status_names_the_game_for_the_phone() {
        let game = TrackIrGame { name: Some("Bus Simulator 21".into()), exe: Some("BusSimulator21".into()), path: None };
        assert_eq!(status_line(Some(&game), false), "STATUS game=1 reading=1 name=Bus%20Simulator%2021\n");
        assert_eq!(status_line(None, true), "STATUS game=1 reading=0\n");
        assert_eq!(status_line(None, false), "STATUS game=0 reading=0\n");
    }
}
