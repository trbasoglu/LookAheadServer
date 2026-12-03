#![allow(non_snake_case)]

use std::os::raw::c_char;
#[cfg(not(windows))]
use lookahead_protocol::TrackIrSharedData;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const NP_OK: u32 = 0;
pub const NP_ERR_DEVICE_NOT_PRESENT: u32 = 1;
pub const NP_ERR_UNSUPPORTED_OS: u32 = 2;
pub const NP_ERR_INVALID_ARG: u32 = 3;
pub const NP_ERR_DLL_NOT_FOUND: u32 = 4;
pub const NP_ERR_NO_DATA: u32 = 5;
pub const NP_ERR_INTERNAL_DATA: u32 = 6;

static IS_RUNNING: AtomicBool = AtomicBool::new(false);
static FRAME_COUNTER: AtomicU32 = AtomicU32::new(0);

#[repr(C, packed)]
pub struct NPClientSignature {
    pub dll_signature: [c_char; 200],
    pub app_signature: [c_char; 200],
}

/// TrackIR 5 `tir_data_t` layout: header, checksum, six axes, and nine padding floats.
#[repr(C, packed)]
pub struct NPData {
    pub status: i16,
    pub frame: u16,
    pub checksum: u32,
    pub roll: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub padding: [f32; 9],
}

const _: [(); 68] = [(); std::mem::size_of::<NPData>()];

#[cfg(windows)]
mod win_shm {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU32, Ordering};
    use windows::core::w;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Memory::{
        MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ, FILE_MAP_WRITE,
    };
    use lookahead_protocol::TrackIrSharedData;

    pub struct SharedMemReader {
        handle: HANDLE,
        view: *mut c_void,
    }

    impl SharedMemReader {
        pub fn open() -> Option<Self> {
            unsafe {
                let access = FILE_MAP_READ.0 | FILE_MAP_WRITE.0;
                let handle = OpenFileMappingW(access, false, w!("NPClient_SharedMemory"))
                    .ok()?;
                let view = MapViewOfFile(
                    handle,
                    windows::Win32::System::Memory::FILE_MAP(access),
                    0,
                    0,
                    std::mem::size_of::<TrackIrSharedData>(),
                );
                if view.Value.is_null() {
                    let _ = CloseHandle(handle);
                    return None;
                }
                Some(Self { handle, view: view.Value })
            }
        }

        pub fn read_data(&self) -> TrackIrSharedData {
            unsafe {
                let poll_offset = std::mem::offset_of!(TrackIrSharedData, npclient_poll_count);
                let poll_counter = self.view.add(poll_offset).cast::<AtomicU32>();
                (&*poll_counter).fetch_add(1, Ordering::Relaxed);
                std::ptr::read_volatile(self.view as *const TrackIrSharedData)
            }
        }

        /// Writes the name of the game that loaded this DLL, so the server can say which it is.
        pub fn report_game(&self) {
            use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
            let mut path = [0u16; 1024];
            let len = unsafe { GetModuleFileNameW(None, &mut path) } as usize;
            let encoded = lookahead_protocol::shm::encode_game_exe(&String::from_utf16_lossy(&path[..len.min(path.len())]));
            unsafe {
                let offset = std::mem::offset_of!(TrackIrSharedData, game_exe);
                std::ptr::copy_nonoverlapping(encoded.as_ptr(), self.view.add(offset).cast::<u8>(), encoded.len());
            }
        }

        pub fn report_status(&self, value: u32) {
            unsafe {
                let offset = std::mem::offset_of!(TrackIrSharedData, npclient_last_status);
                (&*self.view.add(offset).cast::<AtomicU32>()).store(value, Ordering::Relaxed);
            }
        }
    }

    // The game polls NP_GetData every frame; keep the mapping open instead of
    // re-opening it each call. Retried until the server has created it.
    static READER: std::sync::Mutex<Option<SharedMemReader>> = std::sync::Mutex::new(None);
    unsafe impl Send for SharedMemReader {}

    pub fn with_reader<T>(f: impl FnOnce(&SharedMemReader) -> T) -> Option<T> {
        let mut guard = READER.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = SharedMemReader::open();
            if let Some(reader) = guard.as_ref() {
                reader.report_game();
            }
        }
        guard.as_ref().map(f)
    }

    impl Drop for SharedMemReader {
        fn drop(&mut self) {
            unsafe {
                if !self.view.is_null() {
                    let _ = UnmapViewOfFile(windows::Win32::System::Memory::MEMORY_MAPPED_VIEW_ADDRESS {
                        Value: self.view,
                    });
                }
                if !self.handle.is_invalid() {
                    let _ = CloseHandle(self.handle);
                }
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn NP_GetSignature(sig: *mut NPClientSignature) -> u32 {
    if sig.is_null() {
        return NP_ERR_INVALID_ARG;
    }

    // TrackIR-compatible games compare these exact signature strings during DLL discovery.
    let dll_sig = b"precise head tracking\n put your head into the game\n now go look around\n\n Copyright EyeControl Technologies\0";
    let app_sig = b"hardware camera\n software processing data\n track user movement\n\n Copyright EyeControl Technologies\0";
    let mut signature = NPClientSignature {
        dll_signature: [0; 200],
        app_signature: [0; 200],
    };
    ptr::copy_nonoverlapping(
        dll_sig.as_ptr() as *const c_char,
        signature.dll_signature.as_mut_ptr(),
        dll_sig.len(),
    );
    ptr::copy_nonoverlapping(
        app_sig.as_ptr() as *const c_char,
        signature.app_signature.as_mut_ptr(),
        app_sig.len(),
    );
    ptr::write_unaligned(sig, signature);
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_RegisterWindowHandle(_hwnd: usize) -> u32 {
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_UnregisterWindowHandle() -> u32 {
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_RegisterProgramProfileID(_id: u16) -> u32 {
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_QueryVersion(version: *mut u16) -> u32 {
    if !version.is_null() {
        *version = 0x0500; // TrackIR 5.0 compatible
    }
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_RequestData(_flags: u16) -> u32 {
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_Start() -> u32 {
    IS_RUNNING.store(true, Ordering::SeqCst);
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_Stop() -> u32 {
    IS_RUNNING.store(false, Ordering::SeqCst);
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_StartDataTransmission() -> u32 {
    IS_RUNNING.store(true, Ordering::SeqCst);
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_StopDataTransmission() -> u32 {
    IS_RUNNING.store(false, Ordering::SeqCst);
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_StartCursor() -> u32 {
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_StopCursor() -> u32 {
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_ReCenter() -> u32 {
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_GetParameter(_parameter: i32, _value: i32) -> u32 {
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_SetParameter(_parameter: i32, _value: i32) -> u32 {
    NP_OK
}

#[no_mangle]
pub unsafe extern "system" fn NP_GetData(data: *mut NPData) -> u32 {
    if data.is_null() {
        return NP_ERR_INVALID_ARG;
    }

    #[cfg(windows)]
    let shared_data = win_shm::with_reader(|reader| reader.read_data());
    #[cfg(not(windows))]
    let shared_data: Option<TrackIrSharedData> = None;

    // Like opentrack's NPClient: report active whenever the server publishes a live pose.
    // Do not gate on NP_StartDataTransmission — not every game calls it, and gating
    // made the DLL answer "disabled" with a zero pose while the game kept polling.
    let sample = shared_data.filter(|sample| sample.status != 0);
    let status: i16 = if sample.is_some() { 0 } else { 1 }; // TrackIR: 0=active, 1=disabled
    let pose = sample.unwrap_or_default();
    let mut output = NPData {
        status,
        frame: FRAME_COUNTER.fetch_add(1, Ordering::Relaxed) as u16,
        checksum: 0,
        // LookAhead transports degrees; NPClient expects each radian as 16383 / PI units.
        // TrackIR's yaw and pitch run opposite to the LookAhead pose convention, so they
        // are inverted here — the same flip opentrack applies in proto-ft
        // (`yaw = -headpose[Yaw]`, `pitch = -headpose[Pitch]`, roll unchanged).
        roll: angle_to_trackir_units(pose.roll),
        pitch: angle_to_trackir_units(-pose.pitch),
        yaw: angle_to_trackir_units(-pose.yaw),
        x: position_to_trackir_units(pose.x),
        y: position_to_trackir_units(pose.y),
        z: position_to_trackir_units(pose.z),
        padding: [0.0; 9],
    };

    let bytes = std::slice::from_raw_parts(
        (&output as *const NPData).cast::<u8>(),
        std::mem::size_of::<NPData>(),
    );
    output.checksum = trackir_checksum(bytes);
    ptr::write_unaligned(data, output);

    #[cfg(windows)]
    {
        let started = if IS_RUNNING.load(Ordering::Relaxed) { 0x100 } else { 0 };
        let _ = win_shm::with_reader(|reader| reader.report_status(status as u32 | started));
    }

    if status == 0 { NP_OK } else { NP_ERR_DEVICE_NOT_PRESENT }
}

fn angle_to_trackir_units(degrees: f32) -> f32 {
    (degrees * (16_383.0 / 180.0)).clamp(-16_383.0, 16_383.0)
}

fn position_to_trackir_units(millimeters: f32) -> f32 {
    (millimeters * (16_383.0 / 500.0)).clamp(-16_383.0, 16_383.0)
}

/// Checksum used by the TrackIR 5 client data structure.
fn trackir_checksum(bytes: &[u8]) -> u32 {
    let mut checksum = bytes.len() as u32;
    let mut chunks = bytes.chunks_exact(4);
    for chunk in &mut chunks {
        let first = i16::from_le_bytes([chunk[0], chunk[1]]) as i32 as u32;
        let second = i16::from_le_bytes([chunk[2], chunk[3]]) as i32 as u32;
        checksum = checksum.wrapping_add(first);
        let mixed = second ^ checksum.wrapping_shl(5);
        checksum ^= mixed.wrapping_shl(11);
        checksum = checksum.wrapping_add(checksum >> 11);
    }

    let remainder = chunks.remainder();
    match remainder.len() {
        3 => {
            let first = i16::from_le_bytes([remainder[0], remainder[1]]) as i32 as u32;
            let third = remainder[2] as i8 as i32 as u32;
            checksum = checksum.wrapping_add(first);
            let mixed = third.wrapping_shl(2) ^ checksum;
            checksum ^= mixed.wrapping_shl(16);
            checksum = checksum.wrapping_add(checksum >> 11);
        }
        2 => {
            let second = i16::from_le_bytes([remainder[0], remainder[1]]) as i32 as u32;
            checksum = checksum.wrapping_add(second);
            checksum ^= checksum.wrapping_shl(11);
            checksum = checksum.wrapping_add(checksum >> 17);
        }
        1 => {
            let first = remainder[0] as i8 as i32 as u32;
            checksum = checksum.wrapping_add(first);
            checksum ^= checksum.wrapping_shl(10);
            checksum = checksum.wrapping_add(checksum >> 1);
        }
        _ => {}
    }

    checksum ^= checksum.wrapping_shl(3);
    checksum = checksum.wrapping_add(checksum >> 5);
    checksum ^= checksum.wrapping_shl(4);
    checksum = checksum.wrapping_add(checksum >> 17);
    checksum ^= checksum.wrapping_shl(25);
    checksum.wrapping_add(checksum >> 6)
}
