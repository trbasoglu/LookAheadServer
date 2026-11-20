use crate::pipeline::PosePipeline;
use lookahead_protocol::packet::{PosePacket, TOTAL_PACKET_SIZE};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::UdpSocket;

pub struct UdpReceiver {
    pipeline: Arc<PosePipeline>,
    auth_key: Arc<tokio::sync::RwLock<String>>,
}

impl UdpReceiver {
    pub fn new(pipeline: Arc<PosePipeline>, auth_key: Arc<tokio::sync::RwLock<String>>) -> Self {
        Self { pipeline, auth_key }
    }

    pub async fn run(self, bind_addr: SocketAddr) -> anyhow::Result<()> {
        let socket = UdpSocket::bind(bind_addr).await?;
        tracing::info!("UDP Pose receiver listening on {}", bind_addr);

        let mut buf = [0u8; 512];
        let mut last_sequence: u32 = 0;

        loop {
            match socket.recv_from(&mut buf).await {
                Ok((len, _peer)) => {
                    if len < TOTAL_PACKET_SIZE {
                        continue;
                    }

                    let key = self.auth_key.read().await;
                    let key_ref = if key.is_empty() { None } else { Some(key.as_str()) };

                    match PosePacket::parse(&buf[..len], key_ref) {
                        Ok(packet) => {
                            // Drop duplicate or out-of-order packets
                            if packet.sequence <= last_sequence && last_sequence.wrapping_sub(packet.sequence) < 10000 {
                                continue;
                            }
                            last_sequence = packet.sequence;
                            self.pipeline.process_incoming_pose(&packet).await;
                        }
                        Err(e) => {
                            tracing::trace!("UDP packet dropped: {}", e);
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!("UDP receive error: {}", e);
                }
            }
        }
    }
}
