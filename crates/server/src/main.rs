// Release builds on Windows have no console; the window and tray are the UI.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod autostart;
mod diagnostics;
mod i18n;
mod icon;
mod logfile;
mod mdns;
mod output;
mod pairing_key;
mod pipeline;
mod qr;
mod shm_writer;
mod state;
mod tcp;
mod telemetry;
mod game_title;
mod known_games;
mod trackir_game;
mod tray;
mod udp;
mod ui;

use mdns::MdnsBroadcaster;
use output::OutputOwner;
use pipeline::PosePipeline;
use shm_writer::SharedMemoryWriter;
use state::ServerHandle;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tcp::TcpControlServer;
use udp::UdpReceiver;

const PORT: u16 = 4242;

/// Things to undo before the process exits (from the tray "Çık" or closing the window off Windows).
pub struct Cleanup {
    dummy_trackir: Mutex<Option<std::process::Child>>,
    mdns: Mutex<Option<MdnsBroadcaster>>,
}

impl Cleanup {
    pub fn shutdown(&self) {
        if let Some(mut child) = self.dummy_trackir.lock().unwrap().take() {
            let _ = child.kill();
        }
        if let Some(broadcaster) = self.mdns.lock().unwrap().take() {
            broadcaster.unregister();
        }
    }
}

/// TEST BUILD — expires 2026-12-21. Remove before production release.
const EXPIRY: (i32, u32, u32) = (2026, 12, 21);

fn check_expiry() {
    use std::time::{SystemTime, UNIX_EPOCH};
    // Days since epoch for a given (year, month, day) — no external crate needed.
    fn days(y: i32, m: u32, d: u32) -> i64 {
        // Rata Die algorithm
        let m = m as i32; let d = d as i32;
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400) as i64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) as i64 + 2) / 5 + d as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era as i64 * 146097 + doe - 719468
    }
    let now_days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64 / 86400;
    let exp_days = days(EXPIRY.0, EXPIRY.1, EXPIRY.2);
    if now_days >= exp_days {
        eprintln!("Bu test derlemesinin süresi dolmuştur. Lütfen güncel sürümü kullanın.");
        std::process::exit(1);
    }
}

fn main() -> anyhow::Result<()> {
    check_expiry();
    init_logging();
    i18n::init();

    #[cfg(windows)]
    if tray::already_running() {
        return Ok(());
    }

    let start_hidden = std::env::args().any(|a| a == autostart::TRAY_ARG);
    let runtime = tokio::runtime::Runtime::new()?;
    let (handle, cleanup) = runtime.block_on(start_services())?;
    // Network tasks keep running on the runtime's worker threads while the UI owns the main thread.
    let result = ui::run(handle, Arc::clone(&cleanup), start_hidden);
    cleanup.shutdown();
    drop(runtime);
    result
}

async fn start_services() -> anyhow::Result<(Arc<ServerHandle>, Arc<Cleanup>)> {
    tracing::info!("Starting LookAhead PC Server...");

    let local_ip = local_ip_address::local_ip()
        .map(|ip| ip.to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string());

    // Kept between runs, so a paired phone stays paired across restarts and updates.
    let key = pairing_key::load_or_create()?;
    let key_id = pairing_key::fingerprint(&key);
    let auth_key = Arc::new(tokio::sync::RwLock::new(key.clone()));

    let shm_writer = SharedMemoryWriter::new()?;
    // Like opentrack, keep a dummy TrackIR.exe running — some games check for it.
    let dummy_trackir = spawn_dummy_trackir();
    let pipeline = PosePipeline::new(shm_writer);

    let output = Arc::new(Mutex::new(OutputOwner::Ours));
    output::spawn_watcher(Arc::clone(&output));

    // Games that support TrackIR, noted whenever one polls, phone or no phone.
    let known_games = Arc::new(known_games::KnownGames::load());
    let handle = ServerHandle::new(
        Arc::clone(&pipeline),
        telemetry::spawn_poller(),
        trackir_game::spawn_watcher(Arc::clone(&pipeline), Arc::clone(&known_games)),
        known_games,
        output,
        local_ip.clone(),
        PORT,
        key,
    );

    let mdns = MdnsBroadcaster::new().ok();
    if let Some(ref broadcaster) = mdns {
        let _ = broadcaster.register("LookAheadPC", &local_ip, PORT, &key_id);
    }

    let addr: SocketAddr = format!("0.0.0.0:{PORT}").parse()?;
    let udp_receiver = UdpReceiver::new(Arc::clone(&pipeline), Arc::clone(&auth_key));
    tokio::spawn(async move {
        if let Err(e) = udp_receiver.run(addr).await {
            tracing::error!("UDP Receiver error: {}", e);
        }
    });

    let tcp_server = TcpControlServer::new(Arc::clone(&handle), auth_key);
    tokio::spawn(async move {
        if let Err(e) = tcp_server.run(addr).await {
            tracing::error!("TCP Server error: {}", e);
        }
    });

    // Smoothly return to center when the phone stops sending.
    let pipeline_ticker = Arc::clone(&pipeline);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(50));
        loop {
            interval.tick().await;
            pipeline_ticker.tick_timeout_and_smooth_center().await;
        }
    });

    let pipeline_stats = Arc::clone(&pipeline);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        loop {
            interval.tick().await;
            pipeline_stats.tick_packet_stats();
        }
    });

    let cleanup = Arc::new(Cleanup {
        dummy_trackir: Mutex::new(dummy_trackir),
        mdns: Mutex::new(mdns),
    });

    // The address taken at start goes stale after sleep or a network change, and a QR code with
    // the old one never connects. Follow it, and announce the new one over mDNS.
    let watch_handle = Arc::clone(&handle);
    let watch_cleanup = Arc::clone(&cleanup);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        loop {
            interval.tick().await;
            let Ok(ip) = local_ip_address::local_ip().map(|ip| ip.to_string()) else { continue };
            if watch_handle.set_local_ip(&ip) {
                tracing::info!("Yerel IP değişti: {ip}");
                if let Some(broadcaster) = watch_cleanup.mdns.lock().unwrap().as_ref() {
                    let _ = broadcaster.register("LookAheadPC", &ip, PORT, &key_id);
                }
            }
        }
    });
    Ok((handle, cleanup))
}

/// Debug builds log to the console; release builds (no console on Windows) to a file next to the data.
fn init_logging() {
    let filter = tracing_subscriber::EnvFilter::from_default_env().add_directive(tracing::Level::INFO.into());
    if cfg!(debug_assertions) {
        tracing_subscriber::fmt().with_env_filter(filter).init();
        return;
    }
    let dir = pairing_key::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    match logfile::open(dir.join("server.log")) {
        Ok(writer) => tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false)
            .with_writer(writer)
            .init(),
        Err(_) => tracing_subscriber::fmt().with_env_filter(filter).init(),
    }
}

fn spawn_dummy_trackir() -> Option<std::process::Child> {
    if !cfg!(windows) {
        return None;
    }
    let exe = std::env::current_exe().ok()?.parent()?.join("TrackIR.exe");
    match std::process::Command::new(&exe).spawn() {
        Ok(child) => Some(child),
        Err(error) => {
            tracing::warn!("Sahte TrackIR.exe başlatılamadı ({}): {}", exe.display(), error);
            None
        }
    }
}
