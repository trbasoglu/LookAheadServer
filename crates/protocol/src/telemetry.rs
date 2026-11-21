//! Shared memory written by `lookahead_telemetry.dll` (inside ETS2/ATS) and read by the server.

use std::sync::atomic::{fence, AtomicU32, Ordering};

pub const TELEMETRY_SHM_NAME: &str = "LookAheadTelemetry";
pub const TELEMETRY_SHM_VERSION: u32 = 1;

pub const GAME_UNKNOWN: u32 = 0;
pub const GAME_ETS2: u32 = 1;
pub const GAME_ATS: u32 = 2;

/// All values are SCS SDK units: m/s, meters, seconds, km.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TelemetrySharedData {
    pub version: u32,
    /// Seqlock counter: odd while the plugin is writing.
    pub seq: u32,
    pub game: u32,
    /// 1 while the plugin is loaded and the game is running a session.
    pub active: u32,
    pub paused: u32,
    /// Incremented on every game frame; lets the reader detect a crashed game.
    pub frame: u32,
    pub speed_mps: f32,
    pub speed_limit_mps: f32,
    pub nav_distance_m: f32,
    pub nav_time_s: f32,
    pub fuel_range_km: f32,
    pub _reserved: [u32; 5],
}

pub const TELEMETRY_SHM_SIZE: usize = std::mem::size_of::<TelemetrySharedData>();

/// Writes `data` to `dst` under the seqlock. `dst` must point to mapped, aligned memory.
///
/// # Safety
/// `dst` must be valid for writes of `TelemetrySharedData` and only one writer may exist.
pub unsafe fn seqlock_write(dst: *mut TelemetrySharedData, data: &TelemetrySharedData) {
    let seq = &*(std::ptr::addr_of_mut!((*dst).seq) as *const AtomicU32);
    let start = seq.load(Ordering::Relaxed).wrapping_add(1) | 1;
    seq.store(start, Ordering::Relaxed);
    fence(Ordering::Release);
    let mut copy = *data;
    copy.seq = start;
    std::ptr::write_volatile(dst, copy);
    fence(Ordering::Release);
    seq.store(start.wrapping_add(1), Ordering::Release);
}

/// Reads a consistent snapshot, or `None` if the writer kept the lock for every retry.
///
/// # Safety
/// `src` must be valid for reads of `TelemetrySharedData`.
pub unsafe fn seqlock_read(src: *const TelemetrySharedData) -> Option<TelemetrySharedData> {
    let seq = &*(std::ptr::addr_of!((*src).seq) as *const AtomicU32);
    for _ in 0..8 {
        let before = seq.load(Ordering::Acquire);
        if before & 1 == 1 {
            std::hint::spin_loop();
            continue;
        }
        let data = std::ptr::read_volatile(src);
        fence(Ordering::Acquire);
        if seq.load(Ordering::Relaxed) == before {
            return Some(data);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_then_read_round_trips() {
        let mut shm = TelemetrySharedData::default();
        let data = TelemetrySharedData {
            version: TELEMETRY_SHM_VERSION,
            game: GAME_ETS2,
            active: 1,
            frame: 7,
            speed_mps: 22.2,
            speed_limit_mps: 25.0,
            nav_distance_m: 3200.0,
            nav_time_s: 720.0,
            fuel_range_km: 285.0,
            ..Default::default()
        };
        unsafe {
            seqlock_write(&mut shm, &data);
            let read = seqlock_read(&shm).expect("unlocked");
            assert_eq!(read.seq % 2, 0);
            assert_eq!(TelemetrySharedData { seq: 0, ..read }, data);
        }
    }

    #[test]
    fn read_gives_up_while_writer_holds_lock() {
        let shm = TelemetrySharedData { seq: 3, ..Default::default() };
        assert!(unsafe { seqlock_read(&shm) }.is_none());
    }
}
