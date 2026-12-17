use crate::state::ServerHandle;
use lookahead_protocol::packet::{PosePacket, TOTAL_PACKET_SIZE};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::UdpSocket;

/// Poses per log line: about ten seconds at the phone's 120 a second.
const LOG_EVERY: u64 = 1_200;

pub struct UdpReceiver {
    handle: Arc<ServerHandle>,
    auth_key: Arc<tokio::sync::RwLock<String>>,
}

impl UdpReceiver {
    pub fn new(handle: Arc<ServerHandle>, auth_key: Arc<tokio::sync::RwLock<String>>) -> Self {
        Self { handle, auth_key }
    }

    pub async fn run(self, bind_addr: SocketAddr) -> anyhow::Result<()> {
        let socket = UdpSocket::bind(bind_addr).await?;
        tracing::info!("UDP Pose receiver listening on {}", bind_addr);

        let mut buf = [0u8; 512];
        let mut session_drops = 0u64;
        let mut missing_session_drops = 0u64;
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
                            if let Err(reason) = self.handle.accept_sequence(peer, packet.sequence, packet.timestamp_us) {
                                let count = if reason == crate::state::NO_UDP_SESSION {
                                    &mut missing_session_drops
                                } else {
                                    &mut session_drops
                                };
                                *count += 1;
                                if *count == 1 || count.is_multiple_of(LOG_EVERY) {
                                    tracing::warn!("Dropped {count} authenticated UDP poses; latest from {peer}: {reason}");
                                }
                                continue;
                            }
                            accepted_packets += 1;
                            if accepted_packets == 1 || accepted_packets.is_multiple_of(LOG_EVERY) {
                                tracing::info!("Accepted {} authenticated UDP pose packets (latest from {})", accepted_packets, peer);
                            }
                            self.handle.pipeline.process_incoming_pose(&packet);
                        }
                        Err(e) => {
                            rejected_packets += 1;
                            if rejected_packets == 1 || rejected_packets % LOG_EVERY == 0 {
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
