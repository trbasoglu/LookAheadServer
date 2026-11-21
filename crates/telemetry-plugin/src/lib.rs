//! SCS Telemetry SDK plugin for ETS2/ATS. Publishes speed, speed limit, navigation and fuel range
//! to the `LookAheadTelemetry` shared memory, which lookahead-server forwards to the phone.
//!
//! ABI follows the SCS SDK 1.x headers (scssdk_telemetry.h); only float channels are used.

#![allow(non_camel_case_types)]

use lookahead_protocol::telemetry::{
    TelemetrySharedData, GAME_ATS, GAME_ETS2, GAME_UNKNOWN, TELEMETRY_SHM_VERSION,
};
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

type scs_result_t = i32;
type scs_context_t = *mut c_void;

const SCS_RESULT_OK: scs_result_t = 0;
const SCS_RESULT_UNSUPPORTED: scs_result_t = -1;
const SCS_RESULT_GENERIC_ERROR: scs_result_t = -7;

const SCS_TELEMETRY_VERSION_1_00: u32 = 0x0001_0000;
const SCS_TELEMETRY_VERSION_1_01: u32 = 0x0001_0001;

const SCS_TELEMETRY_EVENT_FRAME_END: u32 = 2;
const SCS_TELEMETRY_EVENT_PAUSED: u32 = 3;
const SCS_TELEMETRY_EVENT_STARTED: u32 = 4;

const SCS_VALUE_TYPE_FLOAT: u32 = 5;
const SCS_U32_NIL: u32 = u32::MAX;
const SCS_TELEMETRY_CHANNEL_FLAG_NONE: u32 = 0;
const SCS_LOG_TYPE_MESSAGE: u32 = 0;

/// Prefix of `scs_value_t`: type, 4 bytes padding, then the value union.
#[repr(C)]
pub struct scs_value_t {
    value_type: u32,
    _padding: u32,
    value_float: f32,
}

type scs_log_t = Option<unsafe extern "system" fn(log_type: u32, message: *const c_char)>;
type scs_event_callback_t =
    unsafe extern "system" fn(event: u32, event_info: *const c_void, context: scs_context_t);
type scs_channel_callback_t = unsafe extern "system" fn(
    name: *const c_char,
    index: u32,
    value: *const scs_value_t,
    context: scs_context_t,
);

#[repr(C)]
pub struct scs_sdk_init_params_v100_t {
    game_name: *const c_char,
    game_id: *const c_char,
    game_version: u32,
    log: scs_log_t,
}

#[repr(C)]
pub struct scs_telemetry_init_params_v100_t {
    common: scs_sdk_init_params_v100_t,
    register_for_event: Option<
        unsafe extern "system" fn(u32, scs_event_callback_t, scs_context_t) -> scs_result_t,
    >,
    unregister_from_event: Option<unsafe extern "system" fn(u32) -> scs_result_t>,
    register_for_channel: Option<
        unsafe extern "system" fn(
            *const c_char,
            u32,
            u32,
            u32,
            scs_channel_callback_t,
            scs_context_t,
        ) -> scs_result_t,
    >,
    unregister_from_channel: Option<unsafe extern "system" fn(*const c_char, u32, u32) -> scs_result_t>,
}

const FIELD_SPEED: usize = 0;
const FIELD_LIMIT: usize = 1;
const FIELD_NAV_DISTANCE: usize = 2;
const FIELD_NAV_TIME: usize = 3;
const FIELD_FUEL_RANGE: usize = 4;

const CHANNELS: [(&CStr, usize); 5] = [
    (c"truck.speed", FIELD_SPEED),
    (c"truck.navigation.speed.limit", FIELD_LIMIT),
    (c"truck.navigation.distance", FIELD_NAV_DISTANCE),
    (c"truck.navigation.time", FIELD_NAV_TIME),
    (c"truck.fuel.range", FIELD_FUEL_RANGE),
];

/// f32 bits of the latest channel values; the game calls back on its main thread.
static FIELDS: [AtomicU32; 5] = [const { AtomicU32::new(0) }; 5];
static GAME: AtomicU32 = AtomicU32::new(GAME_UNKNOWN);
static PAUSED: AtomicU32 = AtomicU32::new(1);
static FRAME: AtomicU32 = AtomicU32::new(0);
static SHM: Mutex<Option<shm::Mapping>> = Mutex::new(None);

fn field(i: usize) -> f32 {
    f32::from_bits(FIELDS[i].load(Ordering::Relaxed))
}

fn snapshot(active: bool) -> TelemetrySharedData {
    TelemetrySharedData {
        version: TELEMETRY_SHM_VERSION,
        game: GAME.load(Ordering::Relaxed),
        active: active as u32,
        paused: PAUSED.load(Ordering::Relaxed),
        frame: FRAME.load(Ordering::Relaxed),
        speed_mps: field(FIELD_SPEED),
        speed_limit_mps: field(FIELD_LIMIT),
        nav_distance_m: field(FIELD_NAV_DISTANCE),
        nav_time_s: field(FIELD_NAV_TIME),
        fuel_range_km: field(FIELD_FUEL_RANGE),
        ..Default::default()
    }
}

fn publish(active: bool) {
    if let Ok(guard) = SHM.lock() {
        if let Some(mapping) = guard.as_ref() {
            mapping.write(&snapshot(active));
        }
    }
}

unsafe extern "system" fn on_channel(
    _name: *const c_char,
    _index: u32,
    value: *const scs_value_t,
    context: scs_context_t,
) {
    let slot = context as usize;
    if value.is_null() || slot >= FIELDS.len() || (*value).value_type != SCS_VALUE_TYPE_FLOAT {
        return;
    }
    FIELDS[slot].store((*value).value_float.to_bits(), Ordering::Relaxed);
}

unsafe extern "system" fn on_event(event: u32, _info: *const c_void, _context: scs_context_t) {
    match event {
        SCS_TELEMETRY_EVENT_FRAME_END => {
            FRAME.fetch_add(1, Ordering::Relaxed);
            publish(true);
        }
        SCS_TELEMETRY_EVENT_PAUSED => PAUSED.store(1, Ordering::Relaxed),
        SCS_TELEMETRY_EVENT_STARTED => PAUSED.store(0, Ordering::Relaxed),
        _ => {}
    }
}

fn game_from_id(id: &CStr) -> u32 {
    match id.to_bytes() {
        b"eut2" => GAME_ETS2,
        b"ats" => GAME_ATS,
        _ => GAME_UNKNOWN,
    }
}

/// # Safety
/// Called by the game with a valid `params` pointer for the requested `version`.
#[no_mangle]
pub unsafe extern "system" fn scs_telemetry_init(
    version: u32,
    params: *const scs_telemetry_init_params_v100_t,
) -> scs_result_t {
    if version != SCS_TELEMETRY_VERSION_1_00 && version != SCS_TELEMETRY_VERSION_1_01 {
        return SCS_RESULT_UNSUPPORTED;
    }
    let Some(params) = params.as_ref() else {
        return SCS_RESULT_GENERIC_ERROR;
    };
    let (Some(register_event), Some(register_channel)) =
        (params.register_for_event, params.register_for_channel)
    else {
        return SCS_RESULT_GENERIC_ERROR;
    };

    let game = if params.common.game_id.is_null() {
        GAME_UNKNOWN
    } else {
        game_from_id(CStr::from_ptr(params.common.game_id))
    };
    GAME.store(game, Ordering::Relaxed);
    PAUSED.store(1, Ordering::Relaxed);
    for f in &FIELDS {
        f.store(0, Ordering::Relaxed);
    }

    let Some(mapping) = shm::Mapping::create() else {
        return SCS_RESULT_GENERIC_ERROR;
    };
    if let Ok(mut guard) = SHM.lock() {
        *guard = Some(mapping);
    }

    for event in [
        SCS_TELEMETRY_EVENT_FRAME_END,
        SCS_TELEMETRY_EVENT_PAUSED,
        SCS_TELEMETRY_EVENT_STARTED,
    ] {
        if register_event(event, on_event, std::ptr::null_mut()) != SCS_RESULT_OK {
            scs_telemetry_shutdown();
            return SCS_RESULT_GENERIC_ERROR;
        }
    }
    // A channel missing in an older game build is not fatal: the value just stays 0.
    for (name, slot) in CHANNELS {
        register_channel(
            name.as_ptr(),
            SCS_U32_NIL,
            SCS_VALUE_TYPE_FLOAT,
            SCS_TELEMETRY_CHANNEL_FLAG_NONE,
            on_channel,
            slot as scs_context_t,
        );
    }

    if let Some(log) = params.common.log {
        log(SCS_LOG_TYPE_MESSAGE, c"LookAhead telemetry plugin loaded".as_ptr());
    }
    publish(true);
    SCS_RESULT_OK
}

/// The game unregisters all callbacks itself before calling this.
#[no_mangle]
pub extern "system" fn scs_telemetry_shutdown() {
    publish(false);
    if let Ok(mut guard) = SHM.lock() {
        *guard = None;
    }
}

#[cfg(windows)]
mod shm {
    use lookahead_protocol::telemetry::{seqlock_write, TelemetrySharedData, TELEMETRY_SHM_SIZE};
    use windows::core::w;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows::Win32::System::Memory::{
        CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_ALL_ACCESS,
        MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
    };

    pub struct Mapping {
        handle: HANDLE,
        view: MEMORY_MAPPED_VIEW_ADDRESS,
    }

    // The mapping is only touched under the SHM mutex.
    unsafe impl Send for Mapping {}

    impl Mapping {
        pub fn create() -> Option<Self> {
            unsafe {
                let handle = CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    None,
                    PAGE_READWRITE,
                    0,
                    TELEMETRY_SHM_SIZE as u32,
                    w!("LookAheadTelemetry"),
                )
                .ok()?;
                let view = MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, TELEMETRY_SHM_SIZE);
                if view.Value.is_null() {
                    let _ = CloseHandle(handle);
                    return None;
                }
                Some(Self { handle, view })
            }
        }

        pub fn write(&self, data: &TelemetrySharedData) {
            unsafe { seqlock_write(self.view.Value.cast(), data) }
        }
    }

    impl Drop for Mapping {
        fn drop(&mut self) {
            unsafe {
                let _ = UnmapViewOfFile(self.view);
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

/// Non-Windows builds keep the workspace compiling; the games only load the Windows DLL.
#[cfg(not(windows))]
mod shm {
    use lookahead_protocol::telemetry::TelemetrySharedData;

    pub struct Mapping;

    impl Mapping {
        pub fn create() -> Option<Self> {
            Some(Self)
        }

        pub fn write(&self, _data: &TelemetrySharedData) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_params_match_sdk_x64_layout() {
        assert_eq!(std::mem::size_of::<scs_sdk_init_params_v100_t>(), 32);
        assert_eq!(std::mem::size_of::<scs_telemetry_init_params_v100_t>(), 64);
        assert_eq!(std::mem::offset_of!(scs_value_t, value_float), 8);
    }

    #[test]
    fn game_ids() {
        assert_eq!(game_from_id(c"eut2"), GAME_ETS2);
        assert_eq!(game_from_id(c"ats"), GAME_ATS);
        assert_eq!(game_from_id(c"other"), GAME_UNKNOWN);
    }
}
