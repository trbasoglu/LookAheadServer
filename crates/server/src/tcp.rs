use crate::pipeline::PosePipeline;
use crate::state::{PhoneCommand, ServerHandle};
use crate::telemetry;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use lookahead_protocol::mapping::MappingConfig;
use sha2::Sha256;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::OwnedWriteHalf;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, Mutex};

type HmacSha256 = Hmac<Sha256>;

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

    if reader.read_line(&mut line).await? == 0 || line.trim_end() != "HELLO v=2" {
        writer.write_all(b"DENIED\n").await?;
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
    if reader.read_line(&mut line).await? == 0 {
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

    writer.write_all(format!("OK name={}\n", percent_encode(crate::i18n::s().pc_name)).as_bytes()).await?;
    writer.flush().await?;
    tracing::info!("Client authenticated over TCP");

    let _session = handle.phone_connected(peer);
    let writer = Arc::new(Mutex::new(writer));
    let pusher = tokio::spawn(push_to_phone(
        Arc::clone(&writer),
        handle.telemetry.clone(),
        handle.subscribe_commands(),
    ));
    let result = command_loop(&mut reader, &writer, &pipeline).await;
    pusher.abort();
    result
}

/// Forwards PC commands (e.g. Merkezle) immediately and telemetry at 5 Hz; while there is no
/// telemetry, repeats `active=0` every 2 s.
async fn push_to_phone(
    writer: Arc<Mutex<OwnedWriteHalf>>,
    mut telemetry: tokio::sync::watch::Receiver<Option<lookahead_protocol::telemetry::TelemetrySharedData>>,
    mut commands: broadcast::Receiver<PhoneCommand>,
) {
    let mut interval = tokio::time::interval(Duration::from_millis(200));
    let mut idle_ticks = 0u32;
    let mut was_live = None;
    loop {
        tokio::select! {
            _ = interval.tick() => {}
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

async fn command_loop(
    reader: &mut BufReader<tokio::net::tcp::OwnedReadHalf>,
    writer: &Mutex<OwnedWriteHalf>,
    pipeline: &PosePipeline,
) -> anyhow::Result<()> {
    let mut line = String::new();
    loop {
        line.clear();
        let bytes_read = reader.read_line(&mut line).await?;
        if bytes_read == 0 {
            break;
        }

        match line.trim() {
            "PING" => writer.lock().await.write_all(b"PONG\n").await?,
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
