use crate::link_quality::{LinkMonitor, LinkQuality};
use crate::shm_writer::SharedMemoryWriter;
use lookahead_protocol::packet::PosePacket;
use lookahead_protocol::shm::TrackIrSharedData;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Silence from the phone shorter than this keeps the last view.
const HOLD: Duration = Duration::from_millis(500);
/// After [HOLD], how long the view takes to return to the middle.
const RETURN: Duration = Duration::from_millis(1500);
/// Seconds the shown packet rate is averaged over: a few packets held back by the Wi-Fi count in the
/// next second, so single seconds swing around the rate the phone sends at (114, then 126).
const RATE_SECONDS: usize = 3;

#[derive(Clone, Copy)]
pub struct LivePoseSnapshot {
    pub input_yaw: f32,
    pub input_pitch: f32,
    pub input_roll: f32,
    pub output: TrackIrSharedData,
    /// Averaged over [RATE_SECONDS]; 0 as soon as a second passes without a packet.
    pub packets_per_second: u32,
    pub link: Option<LinkQuality>,
}

#[derive(Clone, Copy)]
struct LastPose {
    yaw: f32,
    pitch: f32,
    roll: f32,
    at: Instant,
}

/// Writes the phone's poses to the game as they are. Smoothing, the deadzone, sensitivity and the
/// steps between camera frames all belong to the phone; the only thing decided here is what the
/// view does when the phone goes quiet, since the phone cannot do that itself.
pub struct PosePipeline {
    shm_writer: Arc<SharedMemoryWriter>,
    last: Mutex<Option<LastPose>>,
    packets_counter: AtomicU32,
    packets_last_2s: AtomicU32,
    recent_counts: Mutex<VecDeque<u32>>,
    started: Instant,
    link_monitor: Mutex<LinkMonitor>,
    /// The last verdict of [Self::link_monitor], renewed every second.
    link: Mutex<Option<LinkQuality>>,
    is_tracking_active: AtomicBool,
}

impl PosePipeline {
    pub fn new(shm_writer: Arc<SharedMemoryWriter>) -> Arc<Self> {
        Arc::new(Self {
            shm_writer,
            last: Mutex::new(None),
            packets_counter: AtomicU32::new(0),
            packets_last_2s: AtomicU32::new(0),
            recent_counts: Mutex::new(VecDeque::new()),
            started: Instant::now(),
            link_monitor: Mutex::new(LinkMonitor::default()),
            link: Mutex::new(None),
            is_tracking_active: AtomicBool::new(false),
        })
    }

    pub fn process_incoming_pose(&self, packet: &PosePacket) {
        self.packets_counter.fetch_add(1, Ordering::Relaxed);
        self.is_tracking_active.store(packet.is_face_detected, Ordering::Relaxed);

        // Only camera poses: older phones stamp the neutral pose from another clock.
        if packet.is_face_detected {
            self.link_monitor.lock().unwrap().note(self.now_us(), packet.timestamp_us);
        }

        // Held across the write, so the return to the middle cannot land on top of a new pose.
        let mut last = self.last.lock().unwrap();
        *last = Some(LastPose { yaw: packet.yaw, pitch: packet.pitch, roll: packet.roll, at: Instant::now() });
        self.shm_writer.update_pose(packet.yaw, packet.pitch, packet.roll, packet.x, packet.y, packet.z);
    }

    /// Call regularly: returns the view to the middle when the phone stops sending.
    pub fn tick_silence(&self) {
        let last = self.last.lock().unwrap();
        let Some(pose) = *last else {
            self.shm_writer.update_pose(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            return;
        };
        if let Some(t) = share_left(pose.at.elapsed()) {
            self.shm_writer.update_pose(pose.yaw * t, pose.pitch * t, pose.roll * t, 0.0, 0.0, 0.0);
        }
    }

    pub fn center(&self) {
        let mut last = self.last.lock().unwrap();
        *last = None;
        self.shm_writer.update_pose(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    }

    pub fn tick_packet_stats(&self) -> u32 {
        let count = self.packets_counter.swap(0, Ordering::Relaxed);
        self.packets_last_2s.store(count, Ordering::Relaxed);
        if count == 0 {
            self.is_tracking_active.store(false, Ordering::Relaxed);
        }
        self.note_rate(count);
        self.update_link();
        count
    }

    fn note_rate(&self, count: u32) {
        let mut recent = self.recent_counts.lock().unwrap();
        if count == 0 {
            recent.clear();
            return;
        }
        recent.push_back(count);
        if recent.len() > RATE_SECONDS {
            recent.pop_front();
        }
    }

    fn update_link(&self) {
        let now = self.link_monitor.lock().unwrap().evaluate(self.now_us());
        let before = std::mem::replace(&mut *self.link.lock().unwrap(), now);
        let was_unstable = before.is_some_and(|link| link.unstable);
        match now {
            Some(link) if link.unstable && !was_unstable => tracing::warn!(
                "Bağlantı dalgalı: pozların %{} kadarı geç geldi, dalgalanma {} ms",
                link.late_percent,
                link.jitter_ms
            ),
            Some(link) if !link.unstable && was_unstable => {
                tracing::info!("Bağlantı düzeldi: dalgalanma {} ms", link.jitter_ms)
            }
            _ => {}
        }
    }

    fn now_us(&self) -> i64 {
        self.started.elapsed().as_micros() as i64
    }

    /// None while there are too few poses to tell.
    pub fn link(&self) -> Option<LinkQuality> {
        *self.link.lock().unwrap()
    }

    /// For display; see [LivePoseSnapshot::packets_per_second].
    pub fn packets_per_second(&self) -> u32 {
        let recent = self.recent_counts.lock().unwrap();
        let seconds = recent.len().max(1) as u32;
        (recent.iter().sum::<u32>() + seconds / 2) / seconds
    }

    pub fn live_snapshot(&self) -> LivePoseSnapshot {
        let (yaw, pitch, roll) = self.last.lock().unwrap().map_or((0.0, 0.0, 0.0), |p| (p.yaw, p.pitch, p.roll));
        LivePoseSnapshot {
            input_yaw: yaw,
            input_pitch: pitch,
            input_roll: roll,
            output: self.shm_writer.snapshot(),
            packets_per_second: self.packets_per_second(),
            link: self.link(),
        }
    }

    pub fn get_packets_last_2s(&self) -> u32 {
        self.packets_last_2s.load(Ordering::Relaxed)
    }

    pub fn is_tracking_active(&self) -> bool {
        self.is_tracking_active.load(Ordering::Relaxed)
    }
}

/// How much of the last pose is left after `silence`, 1.0 to 0.0; None while the pose is live.
fn share_left(silence: Duration) -> Option<f32> {
    let returning = silence.checked_sub(HOLD)?;
    Some(1.0 - (returning.as_secs_f32() / RETURN.as_secs_f32()).min(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poses_reach_the_game_unchanged() {
        let pipeline = PosePipeline::new(SharedMemoryWriter::for_test());
        // Small angles and roll used to be cut or zeroed here.
        for yaw in [1.0_f32, 60.0, -75.0] {
            let packet = PosePacket { yaw, pitch: 0.5, roll: 7.0, is_face_detected: true, ..Default::default() };
            pipeline.process_incoming_pose(&packet);
            pipeline.tick_silence();
            let out = pipeline.live_snapshot().output;
            assert_eq!(({ out.yaw }, { out.pitch }, { out.roll }), (yaw, 0.5, 7.0));
        }
        pipeline.center();
        assert_eq!({ pipeline.live_snapshot().output.yaw }, 0.0);
    }

    #[test]
    fn the_shown_rate_evens_out_bursts_and_stops_at_once() {
        let pipeline = PosePipeline::new(SharedMemoryWriter::for_test());
        let mut shown = Vec::new();
        for count in [120, 114, 126, 120, 0] {
            for _ in 0..count {
                pipeline.process_incoming_pose(&PosePacket::default());
            }
            assert_eq!(pipeline.tick_packet_stats(), count);
            shown.push(pipeline.live_snapshot().packets_per_second);
        }
        assert_eq!(shown, [120, 117, 120, 120, 0]);
    }

    #[test]
    fn silence_holds_the_view_then_returns_it() {
        let ms = Duration::from_millis;
        assert_eq!(share_left(ms(499)), None);
        assert_eq!(share_left(ms(500)), Some(1.0));
        assert_eq!(share_left(ms(1250)), Some(0.5));
        assert_eq!(share_left(ms(9000)), Some(0.0));
    }
}
