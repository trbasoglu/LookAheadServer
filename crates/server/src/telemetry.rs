//! Polls the `LookAheadTelemetry` shared memory written by `lookahead_telemetry.dll` and turns it
//! into `TELEMETRY` lines for the phone's control channel.

use lookahead_protocol::telemetry::{TelemetrySharedData, GAME_ATS, GAME_ETS2, TELEMETRY_SHM_VERSION};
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
        "TELEMETRY active=1 game={} paused={} speed={:.2} limit={:.2} nav_dist={:.0} nav_time={:.0} fuel_range={:.1}\n",
        game,
        d.paused,
        d.speed_mps,
        d.speed_limit_mps,
        d.nav_distance_m,
        d.nav_time_s,
        d.fuel_range_km,
    )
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
            ..Default::default()
        }
    }

    #[test]
    fn formats_active_line() {
        assert_eq!(
            format_line(Some(&sample())),
            "TELEMETRY active=1 game=ets2 paused=0 speed=22.22 limit=25.00 nav_dist=3200 nav_time=720 fuel_range=285.0\n"
        );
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
