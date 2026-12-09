//! Shared memory written by `lookahead_telemetry.dll` (inside ETS2/ATS) and read by the server.

use std::sync::atomic::{fence, AtomicU32, Ordering};

pub const TELEMETRY_SHM_NAME: &str = "LookAheadTelemetry";
pub const TELEMETRY_SHM_VERSION: u32 = 5;

pub const GAME_UNKNOWN: u32 = 0;
pub const GAME_ETS2: u32 = 1;
pub const GAME_ATS: u32 = 2;

/// Values of [`TelemetrySharedData::vehicle_class`]. Zero also covers older plugins that labelled every unrecognised vehicle a truck.
pub const VEHICLE_UNKNOWN: u32 = 0;
pub const VEHICLE_PICKUP: u32 = 1;
pub const VEHICLE_SUV: u32 = 2;
pub const VEHICLE_CAR: u32 = 3;
pub const VEHICLE_BUS: u32 = 4;
pub const VEHICLE_TRUCK: u32 = 5;

/// All values are SCS SDK units: m/s, meters, seconds, km, minutes.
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
    pub displayed_gear: i32,
    pub cruise_control_mps: f32,
    pub parking_brake: u32,
    pub retarder_level: u32,
    pub fuel_warning: u32,
    pub lblinker: u32,
    pub rblinker: u32,
    pub light_lblinker: u32,
    pub light_rblinker: u32,
    pub light_beam_low: u32,
    pub light_beam_high: u32,
    pub light_beacon: u32,
    pub light_reverse: u32,
    pub differential_lock: u32,
    pub lift_axle: u32,
    pub game_time_min: u32,
    pub rest_stop_min: i32,
    pub mandatory_break_min: i32,

    // --- v3: inputs for vehicle/scene derivation on the phone ---
    /// `truck.wipers`. Stands in for rain, which the SDK does not expose.
    pub wipers: u32,
    /// `trailer.0.connected`.
    pub trailer_connected: u32,
    /// `wheels.count` from the truck configuration.
    pub truck_wheel_count: u32,
    /// Longitudinal spread of the truck's wheel positions, in meters: the distance between the
    /// front-most and rear-most axle. The SDK has no "is a coach" flag, so the phone classifies
    /// from this plus [`trailer_connected`].
    pub truck_wheelbase_m: f32,
    /// Altitude in meters, from the `truck.world.placement` position. Used instead of map
    /// coordinates, whose scale differs per region.
    pub world_y: f32,
    /// `body.type` of the first trailer, NUL-padded UTF-8 ("" when no trailer). Lower-case
    /// SDK token such as `curtainside`, `refrigerated`, `tanker`, `flatbed`, `lowbed`.
    pub trailer_body_type: [u8; TRAILER_BODY_TYPE_LEN],

    // --- v4: engine RPM ---
    /// `truck.engine.rpm`. Live engine speed in revolutions per minute.
    /// 0 means "not reported" (channel missing or no session); there is no default RPM.
    pub engine_rpm: f32,
    /// `rpm.limit` from the truck configuration: the redline, in revolutions per minute.
    /// 0 means "not reported" — consumers must then treat RPM as unavailable rather than
    /// substituting a guessed maximum.
    pub engine_rpm_max: f32,

    // --- v5: world placement, map scale and the two lights that were being guessed ---
    /// X of `truck.world.placement.position`, in meters, narrowed from the SDK's f64. The map is a
    /// scaled model of a real region, so this is a game-world coordinate, not a projected one.
    pub world_x: f32,
    /// Z of `truck.world.placement.position`, in meters. Together with [`world_x`] this locates the
    /// truck on the map; Z runs roughly north-south.
    pub world_z: f32,
    /// Compass bearing of the truck in degrees, 0..360, clockwise from north. The SDK reports
    /// `orientation.heading` in unit range and *counterclockwise*; the plugin converts it, so
    /// consumers can use this directly as an azimuth.
    pub heading_deg: f32,
    /// `local.scale`: how many simulated seconds pass per real second, which is also the map's
    /// distance scale. 0 means "not reported" — games with a real 1:1 map omit the channel.
    pub local_scale: f32,
    /// `truck.hazard.warning`: the logical switch state, true even between blinks.
    pub hazard_warning: u32,
    /// `truck.light.brake`: the brake light, straight from the SDK rather than inferred from the
    /// parking brake, the retarder and deceleration.
    pub light_brake: u32,

    /// One of the `VEHICLE_*` values, from the truck configuration's make and model. Carved out of
    /// the reserved words without a version bump: zero already means what an older plugin writes.
    pub vehicle_class: u32,

    pub _reserved: [u32; 1],
}

/// Fixed width of [`TelemetrySharedData::trailer_body_type`], including padding.
pub const TRAILER_BODY_TYPE_LEN: usize = 32;

/// Reads [`TelemetrySharedData::trailer_body_type`] as a `&str`, stopping at the first NUL.
/// Returns `""` for an empty or non-UTF-8 value.
pub fn trailer_body_type_str(raw: &[u8; TRAILER_BODY_TYPE_LEN]) -> &str {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    std::str::from_utf8(&raw[..end]).unwrap_or("")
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
            displayed_gear: 12,
            cruise_control_mps: 22.2,
            parking_brake: 0,
            retarder_level: 2,
            fuel_warning: 1,
            lblinker: 0,
            rblinker: 1,
            light_lblinker: 0,
            light_rblinker: 1,
            light_beam_low: 1,
            light_beam_high: 0,
            light_beacon: 1,
            light_reverse: 0,
            differential_lock: 0,
            lift_axle: 1,
            game_time_min: 1440,
            rest_stop_min: 360,
            mandatory_break_min: 120,
            ..Default::default()
        };
        unsafe {
            seqlock_write(&mut shm, &data);
            let read = seqlock_read(&shm).expect("unlocked");
            assert_eq!(read.seq % 2, 0);
            assert_eq!(TelemetrySharedData { seq: 0, ..read }, data);
        }
    }

    /// New fields must be carved out of `_reserved` so the mapping keeps its size: the DLL and the
    /// server map the same region, and a size change breaks a pair whose versions already differ.
    #[test]
    fn layout_size_is_stable() {
        assert_eq!(TELEMETRY_SHM_SIZE, 208);
    }

    #[test]
    fn v5_placement_fields_round_trip() {
        let mut shm = TelemetrySharedData::default();
        let data = TelemetrySharedData {
            version: TELEMETRY_SHM_VERSION,
            world_x: -10345.5,
            world_z: 48120.25,
            heading_deg: 271.5,
            local_scale: 19.0,
            hazard_warning: 1,
            light_brake: 1,
            ..Default::default()
        };
        unsafe {
            seqlock_write(&mut shm, &data);
            let read = seqlock_read(&shm).expect("unlocked");
            assert_eq!(TelemetrySharedData { seq: 0, ..read }, data);
        }
    }

    #[test]
    fn read_gives_up_while_writer_holds_lock() {
        let shm = TelemetrySharedData { seq: 3, ..Default::default() };
        assert!(unsafe { seqlock_read(&shm) }.is_none());
    }
}
