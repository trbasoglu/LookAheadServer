//! SCS Telemetry SDK plugin for ETS2/ATS. Publishes speed, speed limit, navigation and fuel range
//! to the `LookAheadTelemetry` shared memory, which lookahead-server forwards to the phone.
//!
//! ABI follows the SCS SDK 1.x headers (scssdk_telemetry.h). Besides scalar channels it reads a few
//! configuration attributes (wheel layout, trailer body type) from configuration events.

#![allow(non_camel_case_types)]

use lookahead_protocol::telemetry::{
    TelemetrySharedData, GAME_ATS, GAME_ETS2, GAME_UNKNOWN, TELEMETRY_SHM_VERSION,
    TRAILER_BODY_TYPE_LEN, VEHICLE_BUS, VEHICLE_CAR, VEHICLE_PICKUP, VEHICLE_SUV, VEHICLE_TRUCK, VEHICLE_UNKNOWN,
};
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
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
const SCS_TELEMETRY_EVENT_CONFIGURATION: u32 = 5;

const SCS_VALUE_TYPE_BOOL: u32 = 1;
const SCS_VALUE_TYPE_S32: u32 = 2;
const SCS_VALUE_TYPE_U32: u32 = 3;
const SCS_VALUE_TYPE_FLOAT: u32 = 5;
const SCS_VALUE_TYPE_FVECTOR: u32 = 7;
const SCS_VALUE_TYPE_DPLACEMENT: u32 = 11;
const SCS_VALUE_TYPE_STRING: u32 = 12;
const SCS_U32_NIL: u32 = u32::MAX;
const SCS_TELEMETRY_CHANNEL_FLAG_NONE: u32 = 0;
const SCS_LOG_TYPE_MESSAGE: u32 = 0;

/// Offset of the value union inside `scs_value_t`.
const SCS_VALUE_UNION_OFFSET: usize = 8;
/// `scs_value_dplacement_t` is `dvector position` (3 x f64) then `euler orientation` (3 x f32),
/// so inside the union: x at 0, y at 8, z at 16, heading at 24.
const SCS_DPLACEMENT_X_OFFSET: usize = SCS_VALUE_UNION_OFFSET;
const SCS_DPLACEMENT_Y_OFFSET: usize = SCS_VALUE_UNION_OFFSET + 8;
const SCS_DPLACEMENT_Z_OFFSET: usize = SCS_VALUE_UNION_OFFSET + 16;
const SCS_DPLACEMENT_HEADING_OFFSET: usize = SCS_VALUE_UNION_OFFSET + 24;
/// `fvector.z` sits after x and y (two f32) in the union.
const SCS_FVECTOR_Z_OFFSET: usize = SCS_VALUE_UNION_OFFSET + 8;
/// Configuration ids and attribute names the plugin cares about.
const SCS_CONFIG_ID_TRUCK: &[u8] = b"truck";
const SCS_CONFIG_ID_TRAILER: &[u8] = b"trailer";
const SCS_CONFIG_ID_TRAILER_0: &[u8] = b"trailer.0";
const SCS_ATTR_WHEELS_COUNT: &[u8] = b"wheels.count";
const SCS_ATTR_WHEEL_POSITION: &[u8] = b"wheel.position";
const SCS_ATTR_BODY_TYPE: &[u8] = b"body.type";
const SCS_ATTR_BRAND_ID: &[u8] = b"brand_id";
const SCS_ATTR_ID: &[u8] = b"id";
const SCS_ATTR_NAME: &[u8] = b"name";
/// Present on vehicles with a separate, suspended cab. Only logged for now, to learn whether it
/// tells coaches (one rigid body) from trucks without naming each mod.
const SCS_ATTR_CABIN_POSITION: &[u8] = b"cabin.position";
/// `SCS_TELEMETRY_CONFIG_ATTRIBUTE_rpm_limit`, documented as a float on the truck config.
const SCS_ATTR_RPM_LIMIT: &[u8] = b"rpm.limit";
/// Upper bound on attribute entries walked per event, so a missing terminator cannot loop forever.
const SCS_MAX_CONFIG_ATTRIBUTES: usize = 1024;

/// Full `scs_value_t` (48 bytes on x64): type, 4 bytes padding, then the value union at offset 8.
/// Only the u32 view is a named field; wider members are read with `read_unaligned` at fixed offsets.
#[repr(C)]
pub struct scs_value_t {
    pub value_type: u32,
    pub _padding: u32,
    pub value_u32: u32,
    _rest: [u8; 36],
    /// Forces the 8-byte alignment the real union has (it holds f64 and pointers).
    _align: [u64; 0],
}

/// `scs_named_value_t`: one configuration attribute (`index` is `SCS_U32_NIL` when not an array).
#[repr(C)]
pub struct scs_named_value_t {
    pub name: *const c_char,
    pub index: u32,
    pub _padding: u32,
    pub value: scs_value_t,
}

/// `scs_telemetry_configuration_t`; `attributes` ends with an entry whose `name` is NULL.
#[repr(C)]
pub struct scs_telemetry_configuration_t {
    pub id: *const c_char,
    pub attributes: *const scs_named_value_t,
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
const FIELD_GEAR: usize = 5;
const FIELD_CRUISE_CONTROL: usize = 6;
const FIELD_PARKING_BRAKE: usize = 7;
const FIELD_RETARDER: usize = 8;
const FIELD_FUEL_WARNING: usize = 9;
const FIELD_LBLINKER: usize = 10;
const FIELD_RBLINKER: usize = 11;
const FIELD_LIGHT_LBLINKER: usize = 12;
const FIELD_LIGHT_RBLINKER: usize = 13;
const FIELD_BEAM_LOW: usize = 14;
const FIELD_BEAM_HIGH: usize = 15;
const FIELD_BEACON: usize = 16;
const FIELD_REVERSE: usize = 17;
const FIELD_DIFF_LOCK: usize = 18;
const FIELD_LIFT_AXLE: usize = 19;
const FIELD_GAME_TIME: usize = 20;
const FIELD_REST_STOP: usize = 21;
const FIELD_MANDATORY_BREAK: usize = 22;

const FIELD_WIPERS: usize = 23;
const FIELD_TRAILER_CONNECTED: usize = 24;
/// `truck.world.placement` is one channel but four values. It registers at [`FIELD_WORLD_X`] and
/// `on_channel` fills the next three slots, so these four must stay adjacent and in this order.
const FIELD_WORLD_X: usize = 25;
const FIELD_WORLD_Y: usize = 26;
const FIELD_WORLD_Z: usize = 27;
const FIELD_HEADING: usize = 28;
/// How many consecutive slots a dplacement channel occupies.
const DPLACEMENT_SLOTS: usize = 4;
const FIELD_ENGINE_RPM: usize = 29;
const FIELD_HAZARD_WARNING: usize = 30;
const FIELD_LIGHT_BRAKE: usize = 31;
const FIELD_LOCAL_SCALE: usize = 32;

const FIELD_COUNT: usize = 33;

struct ChannelDef {
    name: &'static CStr,
    slot: usize,
    val_type: u32,
}

/// Fewer than [`FIELD_COUNT`]: the placement channel feeds four slots on its own.
const CHANNEL_COUNT: usize = 30;

const CHANNELS: [ChannelDef; CHANNEL_COUNT] = [
    ChannelDef { name: c"truck.speed", slot: FIELD_SPEED, val_type: SCS_VALUE_TYPE_FLOAT },
    ChannelDef { name: c"truck.navigation.speed.limit", slot: FIELD_LIMIT, val_type: SCS_VALUE_TYPE_FLOAT },
    ChannelDef { name: c"truck.navigation.distance", slot: FIELD_NAV_DISTANCE, val_type: SCS_VALUE_TYPE_FLOAT },
    ChannelDef { name: c"truck.navigation.time", slot: FIELD_NAV_TIME, val_type: SCS_VALUE_TYPE_FLOAT },
    ChannelDef { name: c"truck.fuel.range", slot: FIELD_FUEL_RANGE, val_type: SCS_VALUE_TYPE_FLOAT },
    ChannelDef { name: c"truck.displayed.gear", slot: FIELD_GEAR, val_type: SCS_VALUE_TYPE_S32 },
    ChannelDef { name: c"truck.cruise_control", slot: FIELD_CRUISE_CONTROL, val_type: SCS_VALUE_TYPE_FLOAT },
    ChannelDef { name: c"truck.brake.parking", slot: FIELD_PARKING_BRAKE, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.brake.retarder", slot: FIELD_RETARDER, val_type: SCS_VALUE_TYPE_U32 },
    ChannelDef { name: c"truck.fuel.warning", slot: FIELD_FUEL_WARNING, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.lblinker", slot: FIELD_LBLINKER, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.rblinker", slot: FIELD_RBLINKER, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.light.lblinker", slot: FIELD_LIGHT_LBLINKER, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.light.rblinker", slot: FIELD_LIGHT_RBLINKER, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.light.beam.low", slot: FIELD_BEAM_LOW, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.light.beam.high", slot: FIELD_BEAM_HIGH, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.light.beacon", slot: FIELD_BEACON, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.light.reverse", slot: FIELD_REVERSE, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.differential_lock", slot: FIELD_DIFF_LOCK, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.lift_axle", slot: FIELD_LIFT_AXLE, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"game.time", slot: FIELD_GAME_TIME, val_type: SCS_VALUE_TYPE_U32 },
    ChannelDef { name: c"rest.stop", slot: FIELD_REST_STOP, val_type: SCS_VALUE_TYPE_S32 },
    ChannelDef { name: c"mandatory.break", slot: FIELD_MANDATORY_BREAK, val_type: SCS_VALUE_TYPE_S32 },
    ChannelDef { name: c"truck.wipers", slot: FIELD_WIPERS, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"trailer.0.connected", slot: FIELD_TRAILER_CONNECTED, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.world.placement", slot: FIELD_WORLD_X, val_type: SCS_VALUE_TYPE_DPLACEMENT },
    ChannelDef { name: c"truck.engine.rpm", slot: FIELD_ENGINE_RPM, val_type: SCS_VALUE_TYPE_FLOAT },
    ChannelDef { name: c"truck.hazard.warning", slot: FIELD_HAZARD_WARNING, val_type: SCS_VALUE_TYPE_BOOL },
    ChannelDef { name: c"truck.light.brake", slot: FIELD_LIGHT_BRAKE, val_type: SCS_VALUE_TYPE_BOOL },
    // Not truck-scoped: a common channel, and absent on a 1:1 map.
    ChannelDef { name: c"local.scale", slot: FIELD_LOCAL_SCALE, val_type: SCS_VALUE_TYPE_FLOAT },
];

/// Raw 32-bit values of the latest channels; the game calls back on its main thread.
static FIELDS: [AtomicU32; FIELD_COUNT] = [const { AtomicU32::new(0) }; FIELD_COUNT];
static GAME: AtomicU32 = AtomicU32::new(GAME_UNKNOWN);
static PAUSED: AtomicU32 = AtomicU32::new(1);
static FRAME: AtomicU32 = AtomicU32::new(0);
static SHM: Mutex<Option<shm::Mapping>> = Mutex::new(None);
/// Configuration-derived values. Written only from the configuration callback, and only after the
/// whole event has been parsed into locals, so the frame-end reader never waits on parsing.
static WHEEL_COUNT: AtomicU32 = AtomicU32::new(0);
/// `f32` bits of the wheelbase in meters.
static WHEELBASE: AtomicU32 = AtomicU32::new(0);
static BODY_TYPE: Mutex<[u8; TRAILER_BODY_TYPE_LEN]> = Mutex::new([0; TRAILER_BODY_TYPE_LEN]);
/// `f32` bits of the engine rpm limit (redline) from the truck configuration. 0 = not reported;
/// never a guessed default, so the phone can hide RPM features entirely.
static ENGINE_RPM_MAX: AtomicU32 = AtomicU32::new(0);
static BUS_JOB: AtomicBool = AtomicBool::new(false);
static CARGO_JOB: AtomicBool = AtomicBool::new(false);
static BASE_VEHICLE_CLASS: AtomicU32 = AtomicU32::new(VEHICLE_UNKNOWN);
/// The game's log function, kept for reporting which vehicle was recognised.
static GAME_LOG: Mutex<scs_log_t> = Mutex::new(None);

/// Min/max wheel z in vehicle space; the wheelbase is their span.
#[derive(Default, Clone, Copy)]
struct WheelAccumulator {
    min_z: f32,
    max_z: f32,
    count: u32,
}

impl WheelAccumulator {
    fn add(&mut self, z: f32) {
        if !z.is_finite() {
            return;
        }
        if self.count == 0 {
            self.min_z = z;
            self.max_z = z;
        } else {
            self.min_z = self.min_z.min(z);
            self.max_z = self.max_z.max(z);
        }
        self.count += 1;
    }

    /// A single known wheel (or none) gives no meaningful wheelbase.
    fn wheelbase(&self) -> f32 {
        if self.count < 2 {
            0.0
        } else {
            self.max_z - self.min_z
        }
    }
}

/// Copies `src` into the fixed shared-memory field. Over-long names are cut at a UTF-8 character
/// boundary so the stored bytes stay valid UTF-8; the rest is NUL padding.
fn copy_body_type(src: &[u8]) -> [u8; TRAILER_BODY_TYPE_LEN] {
    let mut len = src.len().min(TRAILER_BODY_TYPE_LEN);
    if len < src.len() {
        while len > 0 && (src[len] & 0xC0) == 0x80 {
            len -= 1;
        }
    }
    let mut out = [0u8; TRAILER_BODY_TYPE_LEN];
    out[..len].copy_from_slice(&src[..len]);
    out
}

fn field_f32(i: usize) -> f32 {
    f32::from_bits(FIELDS[i].load(Ordering::Relaxed))
}

fn field_i32(i: usize) -> i32 {
    FIELDS[i].load(Ordering::Relaxed) as i32
}

fn field_u32(i: usize) -> u32 {
    FIELDS[i].load(Ordering::Relaxed)
}

fn snapshot(active: bool) -> TelemetrySharedData {
    TelemetrySharedData {
        version: TELEMETRY_SHM_VERSION,
        game: GAME.load(Ordering::Relaxed),
        active: active as u32,
        paused: PAUSED.load(Ordering::Relaxed),
        frame: FRAME.load(Ordering::Relaxed),
        speed_mps: field_f32(FIELD_SPEED),
        speed_limit_mps: field_f32(FIELD_LIMIT),
        nav_distance_m: field_f32(FIELD_NAV_DISTANCE),
        nav_time_s: field_f32(FIELD_NAV_TIME),
        fuel_range_km: field_f32(FIELD_FUEL_RANGE),
        displayed_gear: field_i32(FIELD_GEAR),
        cruise_control_mps: field_f32(FIELD_CRUISE_CONTROL),
        parking_brake: field_u32(FIELD_PARKING_BRAKE),
        retarder_level: field_u32(FIELD_RETARDER),
        fuel_warning: field_u32(FIELD_FUEL_WARNING),
        lblinker: field_u32(FIELD_LBLINKER),
        rblinker: field_u32(FIELD_RBLINKER),
        light_lblinker: field_u32(FIELD_LIGHT_LBLINKER),
        light_rblinker: field_u32(FIELD_LIGHT_RBLINKER),
        light_beam_low: field_u32(FIELD_BEAM_LOW),
        light_beam_high: field_u32(FIELD_BEAM_HIGH),
        light_beacon: field_u32(FIELD_BEACON),
        light_reverse: field_u32(FIELD_REVERSE),
        differential_lock: field_u32(FIELD_DIFF_LOCK),
        lift_axle: field_u32(FIELD_LIFT_AXLE),
        game_time_min: field_u32(FIELD_GAME_TIME),
        rest_stop_min: field_i32(FIELD_REST_STOP),
        mandatory_break_min: field_i32(FIELD_MANDATORY_BREAK),
        wipers: field_u32(FIELD_WIPERS),
        trailer_connected: field_u32(FIELD_TRAILER_CONNECTED),
        world_x: field_f32(FIELD_WORLD_X),
        world_y: field_f32(FIELD_WORLD_Y),
        world_z: field_f32(FIELD_WORLD_Z),
        heading_deg: field_f32(FIELD_HEADING),
        local_scale: field_f32(FIELD_LOCAL_SCALE),
        hazard_warning: field_u32(FIELD_HAZARD_WARNING),
        light_brake: field_u32(FIELD_LIGHT_BRAKE),
        truck_wheel_count: WHEEL_COUNT.load(Ordering::Relaxed),
        truck_wheelbase_m: f32::from_bits(WHEELBASE.load(Ordering::Relaxed)),
        engine_rpm: field_f32(FIELD_ENGINE_RPM),
        engine_rpm_max: f32::from_bits(ENGINE_RPM_MAX.load(Ordering::Relaxed)),
        vehicle_class: current_vehicle_class(),
        // try_lock: a stale body type for one frame beats stalling the game's frame-end callback.
        trailer_body_type: BODY_TYPE.try_lock().map(|g| *g).unwrap_or_default(),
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
    if value.is_null() || slot >= FIELDS.len() {
        return;
    }
    let val_type = (*value).value_type;
    let raw: u32 = match val_type {
        SCS_VALUE_TYPE_FLOAT | SCS_VALUE_TYPE_S32 | SCS_VALUE_TYPE_U32 => (*value).value_u32,
        SCS_VALUE_TYPE_BOOL => {
            let b = *(std::ptr::addr_of!((*value).value_u32) as *const u8) != 0;
            b as u32
        }
        // The placement carries position and orientation at once, so it fills four slots and
        // returns rather than yielding a single value.
        SCS_VALUE_TYPE_DPLACEMENT => {
            if slot + DPLACEMENT_SLOTS > FIELDS.len() {
                return;
            }
            let at_f64 = |off: usize| {
                std::ptr::read_unaligned((value as *const u8).add(off) as *const f64)
            };
            let heading_unit = std::ptr::read_unaligned(
                (value as *const u8).add(SCS_DPLACEMENT_HEADING_OFFSET) as *const f32,
            );
            FIELDS[slot].store(narrow(at_f64(SCS_DPLACEMENT_X_OFFSET)), Ordering::Relaxed);
            FIELDS[slot + 1].store(narrow(at_f64(SCS_DPLACEMENT_Y_OFFSET)), Ordering::Relaxed);
            FIELDS[slot + 2].store(narrow(at_f64(SCS_DPLACEMENT_Z_OFFSET)), Ordering::Relaxed);
            FIELDS[slot + 3].store(heading_to_bearing(heading_unit).to_bits(), Ordering::Relaxed);
            return;
        }
        _ => return,
    };
    FIELDS[slot].store(raw, Ordering::Relaxed);
}

/// Narrows an SDK f64 coordinate to the `f32` bits the shared struct stores. A non-finite value
/// becomes 0 rather than propagating a NaN the phone would have to defend against. At the map's
/// coordinate range (tens of kilometres) `f32` still resolves to well under a centimetre.
fn narrow(v: f64) -> u32 {
    if v.is_finite() { (v as f32).to_bits() } else { 0f32.to_bits() }
}

/// Converts `scs_value_euler_t::heading` to a compass bearing in degrees.
///
/// The SDK stores heading in unit range measured *counterclockwise* from north: 0 is north, 0.25
/// west, 0.5 south, 0.75 east. A bearing runs clockwise, so the direction is flipped as well as
/// scaled. The result is normalised into 0..360 because the raw value is only documented as `<0,1)`.
fn heading_to_bearing(heading_unit: f32) -> f32 {
    if !heading_unit.is_finite() {
        return 0.0;
    }
    let deg = (1.0 - heading_unit) * 360.0;
    deg.rem_euclid(360.0)
}

/// Reads the NUL-terminated attribute name; None for a NULL pointer.
unsafe fn attr_name(attr: &scs_named_value_t) -> Option<&[u8]> {
    if attr.name.is_null() {
        None
    } else {
        Some(CStr::from_ptr(attr.name).to_bytes())
    }
}

/// Parses a truck configuration: (`wheels.count`, wheel z accumulator, `rpm.limit`). Starts from
/// fresh locals every call so a smaller truck never inherits a bigger truck's wheelbase, and a
/// truck whose configuration carries no `rpm.limit` reports 0 rather than the previous truck's
/// redline.
unsafe fn parse_truck_config(mut attr: *const scs_named_value_t) -> (u32, WheelAccumulator, f32) {
    let mut wheel_count = 0;
    let mut wheels = WheelAccumulator::default();
    let mut rpm_limit = 0.0f32;
    for _ in 0..SCS_MAX_CONFIG_ATTRIBUTES {
        let Some(a) = attr.as_ref() else { break };
        let Some(name) = attr_name(a) else { break };
        if name == SCS_ATTR_WHEELS_COUNT && a.value.value_type == SCS_VALUE_TYPE_U32 {
            wheel_count = a.value.value_u32;
        } else if name == SCS_ATTR_WHEEL_POSITION && a.value.value_type == SCS_VALUE_TYPE_FVECTOR {
            let z = std::ptr::read_unaligned(
                (&a.value as *const scs_value_t as *const u8).add(SCS_FVECTOR_Z_OFFSET) as *const f32,
            );
            wheels.add(z);
        } else if name == SCS_ATTR_RPM_LIMIT && a.value.value_type == SCS_VALUE_TYPE_FLOAT {
            let v = f32::from_bits(a.value.value_u32);
            // Anything not a usable positive redline stays 0, i.e. "not reported".
            if v.is_finite() && v > 0.0 {
                rpm_limit = v;
            }
        }
        attr = attr.add(1);
    }
    (wheel_count, wheels, rpm_limit)
}

/// Reads a string attribute's value; None for any other type or a NULL pointer. The slice is only
/// valid during the callback.
unsafe fn attr_string(a: &scs_named_value_t) -> Option<&[u8]> {
    if a.value.value_type != SCS_VALUE_TYPE_STRING {
        return None;
    }
    let ptr = std::ptr::read_unaligned(
        (&a.value as *const scs_value_t as *const u8).add(SCS_VALUE_UNION_OFFSET)
            as *const *const c_char,
    );
    (!ptr.is_null()).then(|| CStr::from_ptr(ptr).to_bytes())
}

/// Who built the vehicle in a truck configuration and what it is called; empty when unreported.
#[derive(Default, Debug, PartialEq)]
struct VehicleIdentity {
    brand_id: String,
    id: String,
    name: String,
    has_cabin: bool,
}

unsafe fn parse_vehicle_identity(mut attr: *const scs_named_value_t) -> VehicleIdentity {
    let mut identity = VehicleIdentity::default();
    for _ in 0..SCS_MAX_CONFIG_ATTRIBUTES {
        let Some(a) = attr.as_ref() else { break };
        let Some(name) = attr_name(a) else { break };
        if name == SCS_ATTR_CABIN_POSITION {
            identity.has_cabin = true;
        }
        let field = match name {
            SCS_ATTR_BRAND_ID => Some(&mut identity.brand_id),
            SCS_ATTR_ID => Some(&mut identity.id),
            SCS_ATTR_NAME => Some(&mut identity.name),
            _ => None,
        };
        if let (Some(field), Some(value)) = (field, attr_string(a)) {
            *field = String::from_utf8_lossy(value).into_owned();
        }
        attr = attr.add(1);
    }
    identity
}

/// ETS2's own coaches, by the `id` the truck configuration reports (seen in game.log.txt, 1.62).
/// The SDK has no vehicle type, so a coach in free drive is only known by name. Mod coaches are
/// not listed: they fall back to the bus job and the axle span in [`vehicle_class`].
const ETS2_COACH_IDS: &[&str] = &[
    "vehicle.scania.touring_23",
    "vehicle.volvo.9700_23",
    "vehicle.man.lions_24",
];

/// What the identity alone says: ETS2's coaches and the cars of ATS's "Road Trip: Ford" pack,
/// which the SDK reports as trucks. A Ford has to be named by model: Ford also builds a truck (the
/// F-MAX), so the make alone says nothing. Other identities stay unclassified.
fn classify_vehicle(identity: &VehicleIdentity) -> u32 {
    if ETS2_COACH_IDS.iter().any(|id| identity.id.eq_ignore_ascii_case(id)) {
        return VEHICLE_BUS;
    }
    let plain = |s: &str| -> String {
        s.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
    };
    if !plain(&identity.brand_id).starts_with("ford") {
        return VEHICLE_UNKNOWN;
    }
    let model = format!("{} {}", plain(&identity.id), plain(&identity.name));
    let is = |word: &str| model.contains(word);
    if is("f150") {
        VEHICLE_PICKUP
    } else if is("bronco") {
        VEHICLE_SUV
    } else if is("mustang") || is("crownvic") {
        VEHICLE_CAR
    } else {
        VEHICLE_UNKNOWN
    }
}

/// Front-to-rear axle span above which an unnamed ETS2 vehicle in free drive is taken for a coach.
/// Only mod vehicles reach this rule. Kept high: a long 3-axle coach clears it, while 2-axle mod
/// coaches (about 6 m) do not and long rigid mod trucks may. The connected-trailer flag is no help,
/// as even a coach can report one.
const FREE_DRIVE_COACH_SPAN_M: f32 = 7.0;

/// A named vehicle wins. Otherwise a bus job (SDK 1.17) means a coach and a cargo job means a
/// truck, whoever made the vehicle; only free drive is left to the axle span.
fn vehicle_class(game: u32, base: u32, bus_job: bool, cargo_job: bool, span: f32) -> u32 {
    if base != VEHICLE_UNKNOWN {
        base
    } else if bus_job {
        VEHICLE_BUS
    } else if cargo_job {
        VEHICLE_TRUCK
    } else if game == GAME_ETS2 && span.is_finite() && span >= FREE_DRIVE_COACH_SPAN_M {
        VEHICLE_BUS
    } else {
        VEHICLE_UNKNOWN
    }
}

fn current_vehicle_class() -> u32 {
    vehicle_class(
        GAME.load(Ordering::Relaxed),
        BASE_VEHICLE_CLASS.load(Ordering::Relaxed),
        BUS_JOB.load(Ordering::Relaxed),
        CARGO_JOB.load(Ordering::Relaxed),
        f32::from_bits(WHEELBASE.load(Ordering::Relaxed)),
    )
}

/// Writes one line to the game's log (`game.log.txt`).
unsafe fn log_line(line: String) {
    let Some(log) = GAME_LOG.lock().ok().and_then(|g| *g) else {
        return;
    };
    if let Ok(line) = std::ffi::CString::new(line) {
        log(SCS_LOG_TYPE_MESSAGE, line.as_ptr());
    }
}

/// Logs what was recognised, with the inputs behind it, so a new vehicle can be added from the log.
unsafe fn log_vehicle(identity: &VehicleIdentity, wheelbase: f32) {
    log_line(format!(
        "LookAhead: vehicle brand_id={} id={} name={} wheelbase={:.2} cabin={} class={}",
        identity.brand_id,
        identity.id,
        identity.name,
        wheelbase,
        u8::from(identity.has_cabin),
        current_vehicle_class()
    ));
}

/// Logs a job starting or ending, since it can change the class after the vehicle line.
unsafe fn log_job(kind: &str, active: bool) {
    log_line(format!(
        "LookAhead: {}={} class={}",
        kind,
        u8::from(active),
        current_vehicle_class()
    ));
}

/// Parses a trailer configuration into the NUL-padded body type; all zeros when absent or empty.
/// The string pointer is only valid during the callback (the SDK documents no longer lifetime),
/// so the bytes are copied here and no pointer is kept.
unsafe fn parse_trailer_config(mut attr: *const scs_named_value_t) -> [u8; TRAILER_BODY_TYPE_LEN] {
    let mut body = [0u8; TRAILER_BODY_TYPE_LEN];
    for _ in 0..SCS_MAX_CONFIG_ATTRIBUTES {
        let Some(a) = attr.as_ref() else { break };
        let Some(name) = attr_name(a) else { break };
        if name == SCS_ATTR_BODY_TYPE && a.value.value_type == SCS_VALUE_TYPE_STRING {
            let ptr = std::ptr::read_unaligned(
                (&a.value as *const scs_value_t as *const u8).add(SCS_VALUE_UNION_OFFSET)
                    as *const *const c_char,
            );
            if !ptr.is_null() {
                body = copy_body_type(CStr::from_ptr(ptr).to_bytes());
            }
        }
        attr = attr.add(1);
    }
    body
}

unsafe fn on_configuration(info: *const c_void) {
    let Some(cfg) = (info as *const scs_telemetry_configuration_t).as_ref() else {
        return;
    };
    if cfg.id.is_null() || cfg.attributes.is_null() {
        return;
    }
    match CStr::from_ptr(cfg.id).to_bytes() {
        SCS_CONFIG_ID_TRUCK => {
            let (count, wheels, rpm_limit) = parse_truck_config(cfg.attributes);
            WHEEL_COUNT.store(count, Ordering::Relaxed);
            WHEELBASE.store(wheels.wheelbase().to_bits(), Ordering::Relaxed);
            ENGINE_RPM_MAX.store(rpm_limit.to_bits(), Ordering::Relaxed);
            let identity = parse_vehicle_identity(cfg.attributes);
            BASE_VEHICLE_CLASS.store(classify_vehicle(&identity), Ordering::Relaxed);
            log_vehicle(&identity, wheels.wheelbase());
        }
        // The SDK sends an empty attribute array when the corresponding job ends.
        b"bus_job" => {
            let active = !(*cfg.attributes).name.is_null();
            if BUS_JOB.swap(active, Ordering::Relaxed) != active {
                log_job("bus_job", active);
            }
        }
        b"job" => {
            let active = !(*cfg.attributes).name.is_null();
            if CARGO_JOB.swap(active, Ordering::Relaxed) != active {
                log_job("job", active);
            }
        }
        // "trailer" is the backward-compatible alias of "trailer.0"; trailer.1..9 are ignored.
        SCS_CONFIG_ID_TRAILER | SCS_CONFIG_ID_TRAILER_0 => {
            let body = parse_trailer_config(cfg.attributes);
            if let Ok(mut guard) = BODY_TYPE.lock() {
                *guard = body;
            }
        }
        _ => {}
    }
}

unsafe extern "system" fn on_event(event: u32, info: *const c_void, _context: scs_context_t) {
    match event {
        SCS_TELEMETRY_EVENT_FRAME_END => {
            FRAME.fetch_add(1, Ordering::Relaxed);
            publish(true);
        }
        SCS_TELEMETRY_EVENT_PAUSED => PAUSED.store(1, Ordering::Relaxed),
        SCS_TELEMETRY_EVENT_STARTED => PAUSED.store(0, Ordering::Relaxed),
        SCS_TELEMETRY_EVENT_CONFIGURATION => on_configuration(info),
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
    WHEEL_COUNT.store(0, Ordering::Relaxed);
    WHEELBASE.store(0, Ordering::Relaxed);
    ENGINE_RPM_MAX.store(0, Ordering::Relaxed);
    BUS_JOB.store(false, Ordering::Relaxed);
    CARGO_JOB.store(false, Ordering::Relaxed);
    BASE_VEHICLE_CLASS.store(VEHICLE_UNKNOWN, Ordering::Relaxed);
    if let Ok(mut guard) = GAME_LOG.lock() {
        *guard = params.common.log;
    }
    if let Ok(mut guard) = BODY_TYPE.lock() {
        *guard = [0; TRAILER_BODY_TYPE_LEN];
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
    // The initial configuration is only delivered if we register during init. A failure here is
    // not fatal: the wheel/body-type values then just stay 0.
    register_event(SCS_TELEMETRY_EVENT_CONFIGURATION, on_event, std::ptr::null_mut());
    // A channel missing in an older game build is not fatal: the value just stays 0.
    for ch in CHANNELS {
        let res = register_channel(
            ch.name.as_ptr(),
            SCS_U32_NIL,
            ch.val_type,
            SCS_TELEMETRY_CHANNEL_FLAG_NONE,
            on_channel,
            ch.slot as scs_context_t,
        );
        // If s32 was unsupported for rest.stop or mandatory.break, retry with u32 (and vice versa):
        if res != SCS_RESULT_OK && (ch.val_type == SCS_VALUE_TYPE_S32 || ch.val_type == SCS_VALUE_TYPE_U32) {
            let alt_type = if ch.val_type == SCS_VALUE_TYPE_S32 {
                SCS_VALUE_TYPE_U32
            } else {
                SCS_VALUE_TYPE_S32
            };
            register_channel(
                ch.name.as_ptr(),
                SCS_U32_NIL,
                alt_type,
                SCS_TELEMETRY_CHANNEL_FLAG_NONE,
                on_channel,
                ch.slot as scs_context_t,
            );
        }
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
        assert_eq!(std::mem::offset_of!(scs_value_t, value_u32), 8);
    }

    #[test]
    fn config_structs_match_sdk_x64_layout() {
        assert_eq!(std::mem::size_of::<scs_value_t>(), 48);
        assert_eq!(std::mem::align_of::<scs_value_t>(), 8);
        assert_eq!(std::mem::size_of::<scs_named_value_t>(), 64);
        assert_eq!(std::mem::offset_of!(scs_named_value_t, index), 8);
        assert_eq!(std::mem::offset_of!(scs_named_value_t, value), 16);
        assert_eq!(std::mem::size_of::<scs_telemetry_configuration_t>(), 16);
        assert_eq!(std::mem::offset_of!(scs_telemetry_configuration_t, attributes), 8);
    }

    /// Mirrors `scs_value_t` holding a `dplacement`, so the offsets are checked against the real
    /// SDK layout (`dvector position` then `euler orientation`) rather than against themselves.
    #[repr(C)]
    struct DplacementValue {
        value_type: u32,
        _padding: u32,
        x: f64,
        y: f64,
        z: f64,
        heading: f32,
        pitch: f32,
        roll: f32,
        _tail: u32,
    }

    #[test]
    fn placement_channel_fills_position_and_bearing() {
        assert_eq!(std::mem::size_of::<DplacementValue>(), 48);
        assert_eq!(std::mem::align_of::<DplacementValue>(), 8);

        let v = DplacementValue {
            value_type: SCS_VALUE_TYPE_DPLACEMENT,
            _padding: 0,
            x: -10345.5,
            y: 142.25,
            z: 48120.5,
            // Unit range, counterclockwise: 0.25 is west.
            heading: 0.25,
            pitch: 0.01,
            roll: -0.02,
            _tail: 0,
        };
        unsafe {
            on_channel(
                std::ptr::null(),
                SCS_U32_NIL,
                &v as *const DplacementValue as *const scs_value_t,
                FIELD_WORLD_X as scs_context_t,
            );
        }
        assert_eq!(field_f32(FIELD_WORLD_X), -10345.5);
        assert_eq!(field_f32(FIELD_WORLD_Y), 142.25);
        assert_eq!(field_f32(FIELD_WORLD_Z), 48120.5);
        assert_eq!(field_f32(FIELD_HEADING), 270.0, "0.25 CCW from north is a bearing of 270");
    }

    #[test]
    fn bearing_flips_the_sdk_counterclockwise_heading() {
        assert_eq!(heading_to_bearing(0.0), 0.0, "north");
        assert_eq!(heading_to_bearing(0.25), 270.0, "west");
        assert_eq!(heading_to_bearing(0.5), 180.0, "south");
        assert_eq!(heading_to_bearing(0.75), 90.0, "east");
        // Normalised, never 360 and never negative.
        assert_eq!(heading_to_bearing(1.0), 0.0);
        assert_eq!(heading_to_bearing(f32::NAN), 0.0);
    }

    #[test]
    fn narrow_rejects_non_finite_coordinates() {
        assert_eq!(f32::from_bits(narrow(1234.5)), 1234.5);
        assert_eq!(f32::from_bits(narrow(f64::NAN)), 0.0);
        assert_eq!(f32::from_bits(narrow(f64::INFINITY)), 0.0);
    }

    /// The placement channel writes four consecutive slots, so the table must not overlap or run
    /// past the end of `FIELDS`.
    #[test]
    fn channel_table_slots_are_unique_and_in_range() {
        let mut seen = [false; FIELD_COUNT];
        for ch in CHANNELS {
            let width = if ch.val_type == SCS_VALUE_TYPE_DPLACEMENT { DPLACEMENT_SLOTS } else { 1 };
            assert!(ch.slot + width <= FIELD_COUNT, "{:?} runs past FIELDS", ch.name);
            for i in 0..width {
                assert!(!seen[ch.slot + i], "slot {} claimed twice", ch.slot + i);
                seen[ch.slot + i] = true;
            }
        }
        assert!(seen.iter().all(|&s| s), "every field must be fed by some channel");
    }

    #[test]
    fn wheelbase_spans_min_to_max_z() {
        let mut acc = WheelAccumulator::default();
        assert_eq!(acc.wheelbase(), 0.0);
        acc.add(-3.5);
        assert_eq!(acc.wheelbase(), 0.0, "one wheel is not enough");
        acc.add(1.5);
        acc.add(0.0);
        assert_eq!(acc.wheelbase(), 5.0);
        acc.add(f32::NAN);
        assert_eq!(acc.wheelbase(), 5.0, "non-finite values are ignored");
    }

    #[test]
    fn body_type_copy_pads_and_truncates() {
        let short = copy_body_type(b"curtainside");
        assert_eq!(&short[..11], b"curtainside");
        assert!(short[11..].iter().all(|&b| b == 0));
        assert_eq!(copy_body_type(b""), [0u8; TRAILER_BODY_TYPE_LEN]);

        let long = [b'a'; 40];
        let cut = copy_body_type(&long);
        assert_eq!(cut, [b'a'; TRAILER_BODY_TYPE_LEN]);

        // 31 ASCII bytes + a 2-byte char straddling the limit: cut before it, stay valid UTF-8.
        let mut tricky = vec![b'a'; 31];
        tricky.extend_from_slice("é".as_bytes());
        let cut = copy_body_type(&tricky);
        assert_eq!(&cut[..31], &[b'a'; 31][..]);
        assert_eq!(cut[31], 0);
        assert!(std::str::from_utf8(&cut[..31]).is_ok());
    }

    fn named_u32(name: &'static CStr, v: u32) -> scs_named_value_t {
        let mut a = blank(name);
        a.value.value_type = SCS_VALUE_TYPE_U32;
        a.value.value_u32 = v;
        a
    }

    fn named_float(name: &'static CStr, v: f32) -> scs_named_value_t {
        let mut a = blank(name);
        a.value.value_type = SCS_VALUE_TYPE_FLOAT;
        a.value.value_u32 = v.to_bits();
        a
    }

    fn named_fvec_z(name: &'static CStr, z: f32) -> scs_named_value_t {
        let mut a = blank(name);
        a.value.value_type = SCS_VALUE_TYPE_FVECTOR;
        a.value._rest[4..8].copy_from_slice(&z.to_ne_bytes()); // union offset 8 + 8 = z
        a
    }

    fn named_string(name: &'static CStr, s: &'static CStr) -> scs_named_value_t {
        let mut a = blank(name);
        a.value.value_type = SCS_VALUE_TYPE_STRING;
        let p = s.as_ptr() as usize;
        a.value.value_u32 = 0;
        // pointer occupies union offset 8..16 = value_u32 (4 bytes) + _rest[0..4]
        let bytes = p.to_ne_bytes();
        a.value.value_u32 = u32::from_ne_bytes(bytes[0..4].try_into().unwrap());
        a.value._rest[0..4].copy_from_slice(&bytes[4..8]);
        a
    }

    fn blank(name: &'static CStr) -> scs_named_value_t {
        scs_named_value_t {
            name: name.as_ptr(),
            index: SCS_U32_NIL,
            _padding: 0,
            value: scs_value_t { value_type: 0, _padding: 0, value_u32: 0, _rest: [0; 36], _align: [] },
        }
    }

    fn terminator() -> scs_named_value_t {
        let mut t = blank(c"");
        t.name = std::ptr::null();
        t
    }

    #[test]
    fn vehicle_identity_comes_from_the_truck_config() {
        let attrs = [
            named_string(c"brand_id", c"ford"),
            named_string(c"id", c"vehicle.ford.f_150"),
            named_string(c"name", c"F-150"),
            named_u32(c"wheels.count", 4),
            terminator(),
        ];
        let identity = unsafe { parse_vehicle_identity(attrs.as_ptr()) };
        assert_eq!(
            identity,
            VehicleIdentity {
                brand_id: "ford".into(),
                id: "vehicle.ford.f_150".into(),
                name: "F-150".into(),
                has_cabin: false,
            }
        );
        assert_eq!(classify_vehicle(&identity), VEHICLE_PICKUP);
    }

    #[test]
    fn cabin_position_marks_a_separate_cab() {
        let attrs = [
            named_string(c"brand_id", c"scania"),
            named_fvec_z(c"cabin.position", 1.2),
            terminator(),
        ];
        assert!(unsafe { parse_vehicle_identity(attrs.as_ptr()) }.has_cabin);
        let attrs = [named_string(c"brand_id", c"scania"), terminator()];
        assert!(!unsafe { parse_vehicle_identity(attrs.as_ptr()) }.has_cabin);
    }

    #[test]
    fn ets2_coaches_are_known_by_id() {
        let class = |brand: &str, id: &str| {
            classify_vehicle(&VehicleIdentity {
                brand_id: brand.into(),
                id: id.into(),
                ..Default::default()
            })
        };
        // The ids are the ones ETS2 1.62 wrote to game.log.txt.
        assert_eq!(class("scania", "vehicle.scania.touring_23"), VEHICLE_BUS);
        assert_eq!(class("volvo", "vehicle.volvo.9700_23"), VEHICLE_BUS);
        assert_eq!(class("man", "vehicle.man.lions_24"), VEHICLE_BUS);
        assert_eq!(class("man", "VEHICLE.MAN.LIONS_24"), VEHICLE_BUS);
        // Their makes also build trucks, so the make alone is not enough.
        assert_eq!(class("scania", "vehicle.scania.s_2016"), VEHICLE_UNKNOWN);
        assert_eq!(class("volvo", "vehicle.volvo.fh16_2012"), VEHICLE_UNKNOWN);
    }

    #[test]
    fn named_vehicles_win_and_jobs_decide_before_the_axle_span() {
        // A named coach stays a coach in free drive however short its axle span.
        assert_eq!(vehicle_class(GAME_ETS2, VEHICLE_BUS, false, false, 6.0), VEHICLE_BUS);
        // A mod coach on a bus job, whatever its span.
        assert_eq!(vehicle_class(GAME_ETS2, VEHICLE_UNKNOWN, true, false, 6.0), VEHICLE_BUS);
        // A long mod truck hauling cargo is not mistaken for a coach.
        assert_eq!(vehicle_class(GAME_ETS2, VEHICLE_UNKNOWN, false, true, 7.5), VEHICLE_TRUCK);
        // Free drive: only the span is left.
        assert_eq!(vehicle_class(GAME_ETS2, VEHICLE_UNKNOWN, false, false, 7.0), VEHICLE_BUS);
        assert_eq!(vehicle_class(GAME_ETS2, VEHICLE_UNKNOWN, false, false, 6.99), VEHICLE_UNKNOWN);
        assert_eq!(vehicle_class(GAME_ETS2, VEHICLE_UNKNOWN, false, false, f32::NAN), VEHICLE_UNKNOWN);
        // ATS has no coaches; its long-nosed tractors exceed the span.
        assert_eq!(vehicle_class(GAME_ATS, VEHICLE_UNKNOWN, false, false, 7.91), VEHICLE_UNKNOWN);
        assert_eq!(vehicle_class(GAME_ATS, VEHICLE_CAR, false, true, 2.9), VEHICLE_CAR);
    }

    #[test]
    fn unrecognised_identities_remain_unknown() {
        let class = |brand: &str, id: &str, name: &str| {
            classify_vehicle(&VehicleIdentity {
                brand_id: brand.into(),
                id: id.into(),
                name: name.into(),
                ..Default::default()
            })
        };
        assert_eq!(class("ford", "", "Bronco"), VEHICLE_SUV);
        assert_eq!(class("ford", "vehicle.ford.mustang_67", ""), VEHICLE_CAR);
        assert_eq!(class("ford", "", "Crown Victoria"), VEHICLE_CAR);
        assert_eq!(class("ford", "vehicle.ford.fmax", "F-MAX"), VEHICLE_UNKNOWN);
        assert_eq!(class("peterbilt", "vehicle.peterbilt.389", "389"), VEHICLE_UNKNOWN);
        assert_eq!(class("mod", "", "Bronco"), VEHICLE_UNKNOWN);
        assert_eq!(class("", "", ""), VEHICLE_UNKNOWN);
    }

    #[test]
    fn ets2_coach_with_connected_trailer_in_free_drive_and_on_a_route() {
        fn configure(id: &CStr, attrs: &[scs_named_value_t]) {
            let config = scs_telemetry_configuration_t { id: id.as_ptr(), attributes: attrs.as_ptr() };
            unsafe { on_configuration((&config as *const scs_telemetry_configuration_t).cast()) };
        }
        GAME.store(GAME_ETS2, Ordering::Relaxed);
        FIELDS[FIELD_TRAILER_CONNECTED].store(1, Ordering::Relaxed);
        let coach = [named_fvec_z(c"wheel.position", -3.0), named_fvec_z(c"wheel.position", 4.91), terminator()];
        configure(c"truck", &coach);
        let free_drive = snapshot(true);
        assert_eq!(free_drive.trailer_connected, 1);
        assert_eq!(free_drive.vehicle_class, VEHICLE_BUS);
        configure(c"job", &[named_string(c"cargo.id", c"logs"), terminator()]);
        assert_eq!(snapshot(true).vehicle_class, VEHICLE_TRUCK);
        configure(c"job", &[terminator()]);
        configure(c"bus_job", &[named_u32(c"bus.stages.count", 3), terminator()]);
        configure(c"truck", &[named_string(c"id", c"unknown"), terminator()]);
        assert_eq!(snapshot(true).vehicle_class, VEHICLE_BUS);
        configure(c"bus_job", &[terminator()]);
        assert_eq!(snapshot(true).vehicle_class, VEHICLE_UNKNOWN);
        assert_eq!(vehicle_class(GAME_ATS, VEHICLE_UNKNOWN, false, false, 7.91), VEHICLE_UNKNOWN);
    }

    #[test]
    fn truck_config_parses_wheels() {
        let attrs = [
            named_u32(c"wheels.count", 6),
            named_fvec_z(c"wheel.position", -4.0),
            named_fvec_z(c"wheel.position", 0.5),
            named_fvec_z(c"wheel.position", 1.5),
            terminator(),
        ];
        let (count, wheels, _) = unsafe { parse_truck_config(attrs.as_ptr()) };
        assert_eq!(count, 6);
        assert_eq!(wheels.wheelbase(), 5.5);
        // A fresh parse starts from scratch: a smaller truck does not keep the bigger wheelbase.
        let small = [named_u32(c"wheels.count", 4), named_fvec_z(c"wheel.position", 1.0), terminator()];
        let (count, wheels, _) = unsafe { parse_truck_config(small.as_ptr()) };
        assert_eq!((count, wheels.wheelbase()), (4, 0.0));
    }

    #[test]
    fn truck_config_parses_rpm_limit_and_defaults_to_zero() {
        let with = [named_float(c"rpm.limit", 2500.0), terminator()];
        assert_eq!(unsafe { parse_truck_config(with.as_ptr()) }.2, 2500.0);
        // Absent, wrong type, or not a usable positive value: 0 = "not reported", never a guess.
        let without = [named_u32(c"wheels.count", 6), terminator()];
        assert_eq!(unsafe { parse_truck_config(without.as_ptr()) }.2, 0.0);
        let wrong_type = [named_u32(c"rpm.limit", 2500), terminator()];
        assert_eq!(unsafe { parse_truck_config(wrong_type.as_ptr()) }.2, 0.0);
        for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            let attrs = [named_float(c"rpm.limit", bad), terminator()];
            assert_eq!(unsafe { parse_truck_config(attrs.as_ptr()) }.2, 0.0);
        }
    }

    #[test]
    fn trailer_config_copies_string_and_clears_when_absent() {
        let with = [named_string(c"body.type", c"curtainside"), terminator()];
        let body = unsafe { parse_trailer_config(with.as_ptr()) };
        assert_eq!(lookahead_protocol::telemetry::trailer_body_type_str(&body), "curtainside");
        let without = [terminator()];
        assert_eq!(unsafe { parse_trailer_config(without.as_ptr()) }, [0u8; TRAILER_BODY_TYPE_LEN]);
    }

    #[test]
    fn game_ids() {
        assert_eq!(game_from_id(c"eut2"), GAME_ETS2);
        assert_eq!(game_from_id(c"ats"), GAME_ATS);
        assert_eq!(game_from_id(c"other"), GAME_UNKNOWN);
    }
}
