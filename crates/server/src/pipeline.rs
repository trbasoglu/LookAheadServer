use crate::shm_writer::SharedMemoryWriter;
use lookahead_protocol::filter::OneEuroFilter;
use lookahead_protocol::mapping::{MappingConfig, PoseMapper};
use lookahead_protocol::packet::PosePacket;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;

pub struct PosePipeline {
    shm_writer: Arc<SharedMemoryWriter>,
    mapper: RwLock<PoseMapper>,
    yaw_filter: RwLock<OneEuroFilter>,
    pitch_filter: RwLock<OneEuroFilter>,
    roll_filter: RwLock<OneEuroFilter>,
    packets_counter: AtomicU32,
    packets_last_2s: AtomicU32,
    is_client_connected: AtomicBool,
    is_tracking_active: AtomicBool,
}

impl PosePipeline {
    pub fn new(shm_writer: Arc<SharedMemoryWriter>) -> Arc<Self> {
        Arc::new(Self {
            shm_writer,
            mapper: RwLock::new(PoseMapper::new(MappingConfig::default())),
            yaw_filter: RwLock::new(OneEuroFilter::new(0.8, 0.015, 1.0)),
            pitch_filter: RwLock::new(OneEuroFilter::new(0.8, 0.015, 1.0)),
            roll_filter: RwLock::new(OneEuroFilter::new(0.8, 0.015, 1.0)),
            packets_counter: AtomicU32::new(0),
            packets_last_2s: AtomicU32::new(0),
            is_client_connected: AtomicBool::new(false),
            is_tracking_active: AtomicBool::new(false),
        })
    }

    pub async fn process_incoming_pose(&self, packet: &PosePacket) {
        self.packets_counter.fetch_add(1, Ordering::Relaxed);
        self.is_client_connected.store(true, Ordering::Relaxed);
        self.is_tracking_active.store(packet.is_face_detected, Ordering::Relaxed);

        let time_sec = packet.timestamp_us as f64 / 1_000_000.0;

        // 1. Mapping & deadzone
        let (raw_yaw, raw_pitch, raw_roll) = {
            let mut mapper = self.mapper.write().await;
            mapper.map_pose(packet.yaw, packet.pitch, packet.roll)
        };

        // 2. PC-side One Euro Filter smoothing
        let smooth_yaw = self.yaw_filter.write().await.filter(raw_yaw as f64, time_sec) as f32;
        let smooth_pitch = self.pitch_filter.write().await.filter(raw_pitch as f64, time_sec) as f32;
        let smooth_roll = self.roll_filter.write().await.filter(raw_roll as f64, time_sec) as f32;

        // 3. Write directly into game shared memory
        self.shm_writer.update_pose(
            smooth_yaw,
            smooth_pitch,
            smooth_roll,
            packet.x,
            packet.y,
            packet.z,
        );
    }

    pub async fn tick_timeout_and_smooth_center(&self) {
        let (yaw, pitch, roll) = {
            let mut mapper = self.mapper.write().await;
            mapper.get_interpolated_pose()
        };

        self.shm_writer.update_pose(yaw, pitch, roll, 0.0, 0.0, 0.0);
    }

    pub async fn center(&self) {
        self.mapper.write().await.reset_center();
        self.yaw_filter.write().await.reset();
        self.pitch_filter.write().await.reset();
        self.roll_filter.write().await.reset();
        self.shm_writer.update_pose(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    }

    pub async fn update_mapping(&self, config: MappingConfig) {
        self.mapper.write().await.update_config(config);
    }

    pub fn tick_packet_stats(&self) -> u32 {
        let count = self.packets_counter.swap(0, Ordering::Relaxed);
        self.packets_last_2s.store(count, Ordering::Relaxed);
        if count == 0 {
            self.is_tracking_active.store(false, Ordering::Relaxed);
        }
        count
    }

    pub fn get_packets_last_2s(&self) -> u32 {
        self.packets_last_2s.load(Ordering::Relaxed)
    }

    pub fn is_phone_connected(&self) -> bool {
        self.is_client_connected.load(Ordering::Relaxed)
    }

    pub fn is_tracking_active(&self) -> bool {
        self.is_tracking_active.load(Ordering::Relaxed)
    }
}
