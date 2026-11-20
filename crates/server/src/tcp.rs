use crate::pipeline::PosePipeline;
use lookahead_protocol::mapping::MappingConfig;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

pub struct TcpControlServer {
    pipeline: Arc<PosePipeline>,
    auth_key: Arc<tokio::sync::RwLock<String>>,
}

impl TcpControlServer {
    pub fn new(pipeline: Arc<PosePipeline>, auth_key: Arc<tokio::sync::RwLock<String>>) -> Self {
        Self { pipeline, auth_key }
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

                    tokio::spawn(async move {
                        if let Err(e) = handle_client(stream, pipeline, auth_key).await {
                            tracing::warn!("Client connection ended: {}", e);
                        }
                    });
                }
                Err(e) => {
                    tracing::warn!("TCP accept error: {}", e);
                }
            }
        }
    }
}

async fn handle_client(
    stream: TcpStream,
    pipeline: Arc<PosePipeline>,
    _auth_key: Arc<tokio::sync::RwLock<String>>,
) -> anyhow::Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut buf_reader = BufReader::new(reader);
    let mut line = String::new();

    loop {
        line.clear();
        let bytes_read = buf_reader.read_line(&mut line).await?;
        if bytes_read == 0 {
            break;
        }

        let cmd = line.trim();
        if cmd == "PING" {
            writer.write_all(b"PONG\n").await?;
        } else if cmd.starts_with("LOOKAHEAD_CLIENT_HELLO") {
            tracing::info!("Handshake received: {}", cmd);
            writer.write_all(b"LOOKAHEAD_SERVER_OK;v=1.0\n").await?;
        } else if cmd == "CMD:CENTER" {
            tracing::info!("Center command received from phone");
            pipeline.center().await;
            writer.write_all(b"ACK:CENTER\n").await?;
        } else if cmd.starts_with("CMD:SETTINGS") {
            parse_and_apply_settings(cmd, &pipeline).await;
            writer.write_all(b"SYNC_OK\n").await?;
        }
    }

    Ok(())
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
