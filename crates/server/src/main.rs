mod diagnostics;
mod mdns;
mod pipeline;
mod qr;
mod shm_writer;
mod tcp;
mod tray;
mod udp;

use mdns::MdnsBroadcaster;
use pipeline::PosePipeline;
use shm_writer::SharedMemoryWriter;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tcp::TcpControlServer;
use tokio::io::{AsyncBufReadExt, BufReader};
use tray::TrayManager;
use udp::UdpReceiver;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();

    tracing::info!("Starting LookAhead PC Server...");

    // 1. Detect local IPv4 address
    let local_ip = local_ip_address::local_ip()
        .map(|ip| ip.to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = 4242;

    // 2. Generate session auth key
    let auth_key = Arc::new(tokio::sync::RwLock::new("lookahead_sec_key_2026".to_string()));

    // 3. Initialize Shared Memory Writer
    let shm_writer = SharedMemoryWriter::new()?;

    // 4. Initialize Pose Pipeline
    let pipeline = PosePipeline::new(shm_writer);

    // 5. Broadcast via mDNS
    let mdns = MdnsBroadcaster::new().ok();
    if let Some(ref broadcaster) = mdns {
        let _ = broadcaster.register("LookAheadPC", &local_ip, port);
    }

    // 6. Spawn UDP Receiver
    let udp_addr: SocketAddr = format!("0.0.0.0:{}", port).parse()?;
    let udp_receiver = UdpReceiver::new(Arc::clone(&pipeline), Arc::clone(&auth_key));
    tokio::spawn(async move {
        if let Err(e) = udp_receiver.run(udp_addr).await {
            tracing::error!("UDP Receiver error: {}", e);
        }
    });

    // 7. Spawn TCP Control Server
    let tcp_addr: SocketAddr = format!("0.0.0.0:{}", port).parse()?;
    let tcp_server = TcpControlServer::new(Arc::clone(&pipeline), Arc::clone(&auth_key));
    tokio::spawn(async move {
        if let Err(e) = tcp_server.run(tcp_addr).await {
            tracing::error!("TCP Server error: {}", e);
        }
    });

    // 8. Background timer for timeout lerping (smoothly returning to center on disconnect)
    let pipeline_ticker = Arc::clone(&pipeline);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(50));
        loop {
            interval.tick().await;
            pipeline_ticker.tick_timeout_and_smooth_center().await;
        }
    });

    // 9. Stats ticker (1 Hz)
    let pipeline_stats = Arc::clone(&pipeline);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        loop {
            interval.tick().await;
            pipeline_stats.tick_packet_stats();
        }
    });

    // 10. Tray Menu Dashboard
    let tray_manager = Arc::new(TrayManager::new(
        Arc::clone(&pipeline),
        Arc::clone(&auth_key),
        local_ip,
        port,
    ));

    tray_manager.print_status_banner().await;

    // Interactive CLI reader for Tray actions
    let stdin = tokio::io::stdin();
    let mut reader = BufReader::new(stdin).lines();

    while let Ok(Some(line)) = reader.next_line().await {
        match line.trim() {
            "1" => {
                tray_manager.show_qr().await;
            }
            "2" => {
                tray_manager.center().await;
            }
            "3" => {
                tray_manager.claim_output();
            }
            "4" => {
                tray_manager.run_diagnostics();
            }
            "5" => {
                tray_manager.toggle_autostart();
            }
            "6" | "q" | "exit" => {
                println!("LookAhead sunucusu kapatılıyor...");
                if let Some(broadcaster) = mdns {
                    broadcaster.unregister();
                }
                break;
            }
            _ => {
                tray_manager.print_status_banner().await;
            }
        }
    }

    Ok(())
}
