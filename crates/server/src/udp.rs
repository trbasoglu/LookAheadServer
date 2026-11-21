use crate::pipeline::PosePipeline;
use lookahead_protocol::packet::{PosePacket, TOTAL_PACKET_SIZE};
use std::collections::HashMap;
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
        // Sequence numbers restart when Android recreates its UDP socket. Track each source
        // endpoint independently so a newly paired/restarted client is not discarded as stale.
        let mut last_sequence_by_peer: HashMap<SocketAddr, u32> = HashMap::new();
        let mut accepted_packets = 0u64;
        let mut rejected_packets = 0u64;

        loop {
            match socket.recv_from(&mut buf).await {
                Ok((len, peer)) => {
                    if len < TOTAL_PACKET_SIZE {
                        continue;
                    }

                    let key = self.auth_key.read().await;
                    let key_ref = if key.is_empty() { None } else { Some(key.as_str()) };

                    match PosePacket::parse(&buf[..len], key_ref) {
                        Ok(packet) => {
                            // Drop duplicate or out-of-order packets from this socket only.
                            if let Some(last_sequence) = last_sequence_by_peer.get(&peer).copied() {
                                if packet.sequence <= last_sequence
                                    && last_sequence.wrapping_sub(packet.sequence) < 10000
                                {
                                    continue;
                                }
                            }
                            last_sequence_by_peer.insert(peer, packet.sequence);
                            accepted_packets += 1;
                            if accepted_packets == 1 || accepted_packets % 120 == 0 {
                                tracing::info!("Accepted {} authenticated UDP pose packets (latest from {})", accepted_packets, peer);
                            }
                            self.pipeline.process_incoming_pose(&packet).await;
                        }
                        Err(e) => {
                            rejected_packets += 1;
                            if rejected_packets == 1 || rejected_packets % 120 == 0 {
                                tracing::warn!("Dropped {} invalid UDP pose packets; latest reason: {}", rejected_packets, e);
                            }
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
