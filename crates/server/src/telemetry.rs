//! Polls the `LookAheadTelemetry` shared memory written by `lookahead_telemetry.dll` and turns it
//! into `TELEMETRY` lines for the phone's control channel.

use lookahead_protocol::telemetry::{
    trailer_body_type_str, TelemetrySharedData, GAME_ATS, GAME_ETS2, TELEMETRY_SHM_VERSION,
    VEHICLE_BUS, VEHICLE_CAR, VEHICLE_PICKUP, VEHICLE_SUV, VEHICLE_TRUCK,
};
use std::time::{Duration, Instant};
use tokio::sync::watch;

const POLL_INTERVAL: Duration = Duration::from_millis(200);
/// No new game frame for this long means the game is gone (crashed or closed without shutdown).
const STALE_AFTER: Duration = Duration::from_secs(3);

/// Starts polling in the background. `None` = no game telemetry available.
pub fn spawn_poller() -> watch::Receiver<Option<TelemetrySharedData>> {
    let (tx, rx) = watch::channel(None);
    tokio::spawn(async move {
        let mut source = platform::Source::default();
        let mut last_frame = None;
        let mut last_change = Instant::now();
        let mut interval = tokio::time::interval(POLL_INTERVAL);
        loop {
            interval.tick().await;
            let raw = source.read();
            if let Some(data) = raw {
                if last_frame != Some(data.frame) {
                    last_frame = Some(data.frame);
                    last_change = Instant::now();
                }
            }
            let live = raw.filter(|data| is_live(data, last_change.elapsed()));
            tx.send_if_modified(|current| {
                if *current == live {
                    false
                } else {
                    *current = live;
                    true
                }
            });
        }
    });
    rx
}

fn is_live(data: &TelemetrySharedData, since_last_frame: Duration) -> bool {
    data.version == TELEMETRY_SHM_VERSION && data.active == 1 && since_last_frame < STALE_AFTER
}

/// Control-channel line. Units stay SI (m/s, m, s, km); the phone converts for display.
pub fn format_line(data: Option<&TelemetrySharedData>) -> String {
    let Some(d) = data else {
        return "TELEMETRY active=0\n".to_string();
    };
    let game = match d.game {
        GAME_ETS2 => "ets2",
        GAME_ATS => "ats",
        _ => "unknown",
    };
    format!(
        "TELEMETRY active=1 game={} paused={} speed={:.2} limit={:.2} nav_dist={:.0} nav_time={:.0} fuel_range={:.1} gear={} cruise_control={:.2} brake_parking={} brake_retarder={} fuel_warning={} lblinker={} rblinker={} light_lblinker={} light_rblinker={} light_beam_low={} light_beam_high={} light_beacon={} light_reverse={} differential_lock={} lift_axle={} game_time={} rest_stop={} mandatory_break={} wipers={} trailer={} wheel_count={} wheelbase={:.2} world_y={:.1} body_type={} rpm={:.0} rpm_max={:.0} world_x={:.1} world_z={:.1} heading={:.1} local_scale={:.2} hazard={} light_brake={} vehicle={}\n",
        game,
        d.paused,
        d.speed_mps,
        d.speed_limit_mps,
        d.nav_distance_m,
        d.nav_time_s,
        d.fuel_range_km,
        d.displayed_gear,
        d.cruise_control_mps,
        d.parking_brake,
        d.retarder_level,
        d.fuel_warning,
        d.lblinker,
        d.rblinker,
        d.light_lblinker,
        d.light_rblinker,
        d.light_beam_low,
        d.light_beam_high,
        d.light_beacon,
        d.light_reverse,
        d.differential_lock,
        d.lift_axle,
        d.game_time_min,
        d.rest_stop_min,
        d.mandatory_break_min,
        d.wipers,
        d.trailer_connected,
        d.truck_wheel_count,
        d.truck_wheelbase_m,
        d.world_y,
        sanitize_body_type(trailer_body_type_str(&d.trailer_body_type)),
        d.engine_rpm,
        d.engine_rpm_max,
        d.world_x,
        d.world_z,
        d.heading_deg,
        d.local_scale,
        d.hazard_warning,
        d.light_brake,
        vehicle_token(d.vehicle_class),
    )
}

fn vehicle_token(class: u32) -> &'static str {
    match class {
        VEHICLE_BUS => "bus",
        VEHICLE_PICKUP => "pickup",
        VEHICLE_SUV => "suv",
        VEHICLE_CAR => "car",
        VEHICLE_TRUCK => "freight_truck",
        _ => "unknown",
    }
}

const BODY_TYPE_MAX: usize = 24;

/// The body type comes from the game and is written into a space-separated `key=value` line, so
/// reduce it to a safe token: ASCII alphanumerics, `_`, `.`, `-`, lower-cased, at most 24 chars.
/// Empty (or empty after filtering) becomes `none`.
fn sanitize_body_type(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        .map(|c| c.to_ascii_lowercase())
        .take(BODY_TYPE_MAX)
        .collect();
    if cleaned.is_empty() {
        "none".to_string()
    } else {
        cleaned
    }
}

#[cfg(windows)]
mod platform {
    use lookahead_protocol::telemetry::{seqlock_read, TelemetrySharedData, TELEMETRY_SHM_SIZE};
    use windows::core::w;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Memory::{
        MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS,
    };

    struct Mapping {
        handle: HANDLE,
        view: MEMORY_MAPPED_VIEW_ADDRESS,
    }

    impl Drop for Mapping {
        fn drop(&mut self) {
            unsafe {
                let _ = UnmapViewOfFile(self.view);
                let _ = CloseHandle(self.handle);
            }
        }
    }

    // Only used from the single poller task.
    unsafe impl Send for Mapping {}

    #[derive(Default)]
    pub struct Source {
        mapping: Option<Mapping>,
    }

    impl Source {
        /// The plugin creates the mapping when the game starts, so keep retrying until it exists.
        pub fn read(&mut self) -> Option<TelemetrySharedData> {
            if self.mapping.is_none() {
                self.mapping = open();
            }
            let mapping = self.mapping.as_ref()?;
            unsafe { seqlock_read(mapping.view.Value.cast()) }
        }
    }

    fn open() -> Option<Mapping> {
        unsafe {
            let handle = OpenFileMappingW(FILE_MAP_READ.0, false, w!("LookAheadTelemetry")).ok()?;
            let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, TELEMETRY_SHM_SIZE);
            if view.Value.is_null() {
                let _ = CloseHandle(handle);
                return None;
            }
            Some(Mapping { handle, view })
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use lookahead_protocol::telemetry::TelemetrySharedData;

    #[derive(Default)]
    pub struct Source;

    impl Source {
        pub fn read(&mut self) -> Option<TelemetrySharedData> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(s: &str) -> [u8; lookahead_protocol::telemetry::TRAILER_BODY_TYPE_LEN] {
        let mut out = [0u8; lookahead_protocol::telemetry::TRAILER_BODY_TYPE_LEN];
        let n = s.len().min(out.len());
        out[..n].copy_from_slice(&s.as_bytes()[..n]);
        out
    }

    fn body_token(raw: &str) -> String {
        let d = TelemetrySharedData { trailer_body_type: body(raw), ..sample() };
        let line = format_line(Some(&d));
        assert_eq!(line.matches('\n').count(), 1);
        assert!(line.ends_with('\n'));
        // body_type is no longer the last key, so cut at the following space.
        let after = line.trim_end_matches('\n').split(" body_type=").nth(1).unwrap();
        let value = after.split(' ').next().unwrap().to_string();
        assert!(!value.contains(' ') && !value.contains('='));
        assert!(line.trim_end().split(' ').skip(1).all(|kv| kv.matches('=').count() == 1));
        value
    }

    #[test]
    fn body_type_is_sanitized() {
        assert_eq!(body_token("curtainside"), "curtainside");
        assert_eq!(body_token(""), "none");
        assert_eq!(body_token("dry van"), "dryvan");
        assert_eq!(body_token("a=b"), "ab");
        assert_eq!(body_token("box\nTELEMETRY active=0"), "boxtelemetryactive0");
        assert_eq!(body_token("Flat_Bed-1.0"), "flat_bed-1.0");
        assert_eq!(body_token(&"x".repeat(31)), "x".repeat(24));
        assert_eq!(body_token("küçük"), "kk");
        assert_eq!(body_token("日本語"), "none");
    }

    fn sample() -> TelemetrySharedData {
        TelemetrySharedData {
            version: TELEMETRY_SHM_VERSION,
            game: GAME_ETS2,
            active: 1,
            speed_mps: 22.222,
            speed_limit_mps: 25.0,
            nav_distance_m: 3200.4,
            nav_time_s: 719.6,
            fuel_range_km: 285.04,
            displayed_gear: 12,
            cruise_control_mps: 25.0,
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
            wipers: 1,
            trailer_connected: 1,
            truck_wheel_count: 6,
            truck_wheelbase_m: 6.1,
            world_y: 142.28,
            world_x: -10345.52,
            world_z: 48120.46,
            heading_deg: 270.04,
            local_scale: 19.0,
            hazard_warning: 1,
            light_brake: 1,
            trailer_body_type: body("Curtainside"),
            engine_rpm: 1450.6,
            engine_rpm_max: 2500.0,
            ..Default::default()
        }
    }

    #[test]
    fn formats_active_line() {
        assert_eq!(
            format_line(Some(&sample())),
            "TELEMETRY active=1 game=ets2 paused=0 speed=22.22 limit=25.00 nav_dist=3200 nav_time=720 fuel_range=285.0 gear=12 cruise_control=25.00 brake_parking=0 brake_retarder=2 fuel_warning=1 lblinker=0 rblinker=1 light_lblinker=0 light_rblinker=1 light_beam_low=1 light_beam_high=0 light_beacon=1 light_reverse=0 differential_lock=0 lift_axle=1 game_time=1440 rest_stop=360 mandatory_break=120 wipers=1 trailer=1 wheel_count=6 wheelbase=6.10 world_y=142.3 body_type=curtainside rpm=1451 rpm_max=2500 world_x=-10345.5 world_z=48120.5 heading=270.0 local_scale=19.00 hazard=1 light_brake=1 vehicle=unknown\n"
        );
    }

    #[test]
    fn formats_the_vehicle_class() {
        let line = format_line(Some(&TelemetrySharedData { vehicle_class: VEHICLE_SUV, ..sample() }));
        assert!(line.ends_with(" vehicle=suv\n"));
        let line = format_line(Some(&TelemetrySharedData { vehicle_class: VEHICLE_BUS, ..sample() }));
        assert!(line.ends_with(" vehicle=bus\n"));
    }

    #[test]
    fn formats_inactive_line() {
        assert_eq!(format_line(None), "TELEMETRY active=0\n");
    }

    #[test]
    fn stale_or_inactive_data_is_not_live() {
        let data = sample();
        assert!(is_live(&data, Duration::from_secs(1)));
        assert!(!is_live(&data, STALE_AFTER));
        assert!(!is_live(&TelemetrySharedData { active: 0, ..data }, Duration::ZERO));
        assert!(!is_live(&TelemetrySharedData { version: 99, ..data }, Duration::ZERO));
    }
}
