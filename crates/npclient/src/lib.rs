#![allow(non_snake_case)]

use std::os::raw::c_char;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};

pub const NP_OK: u32 = 0;
pub const NP_ERR_DEVICE_NOT_PRESENT: u32 = 1;
pub const NP_ERR_UNSUPPORTED_OS: u32 = 2;
pub const NP_ERR_INVALID_ARG: u32 = 3;
pub const NP_ERR_DLL_NOT_FOUND: u32 = 4;
pub const NP_ERR_NO_DATA: u32 = 5;
pub const NP_ERR_INTERNAL_DATA: u32 = 6;

static IS_RUNNING: AtomicBool = AtomicBool::new(false);

#[repr(C, packed)]
pub struct NPClientSignature {
    pub dll_signature: [c_char; 200],
    pub app_signature: [c_char; 200],
}

#[repr(C, packed)]
pub struct NPData {
    pub data_fields: u16,
    pub frame_signature: u16,
    pub roll: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub raw_x: f32,
    pub raw_y: f32,
    pub raw_z: f32,
}

#[cfg(windows)]
mod win_shm {
    use std::ffi::c_void;
    use std::ptr;
    use windows::core::w;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Memory::{
        MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ,
    };
    use lookahead_protocol::TrackIrSharedData;

    pub struct SharedMemReader {
        handle: HANDLE,
        view: *const c_void,
    }

    impl SharedMemReader {
        pub fn open() -> Option<Self> {
            unsafe {
                let handle = OpenFileMappingW(FILE_MAP_READ.0, false, w!("NPClient_SharedMemory"))
                    .ok()?;
                let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, std::mem::size_of::<TrackIrSharedData>());
                if view.is_null() {
                    let _ = CloseHandle(handle);
                    return None;
                }
                Some(Self { handle, view: view.0 })
            }
        }

        pub fn read_data(&self) -> Option<TrackIrSharedData> {
            if self.view.is_null() {
                return None;
            }
            unsafe {
                Some(*(self.view as *const TrackIrSharedData))
            }
        }
    }

    impl Drop for SharedMemReader {
        fn drop(&mut self) {
            unsafe {
                if !self.view.is_null() {
                    let _ = UnmapViewOfFile(windows::Win32::System::Memory::MEMORY_MAPPED_VIEW_ADDRESS {
                        Value: self.view as *mut c_void,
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
    let signature = &mut *sig;
    let dll_sig = b"NaturalPoint TrackIR\0";
    let app_sig = b"NaturalPoint TrackIR Software\0";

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
pub unsafe extern "system" fn NP_RegisterProgramProfileId(_id: u16) -> u32 {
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
pub unsafe extern "system" fn NP_GetData(data: *mut NPData) -> u32 {
    if data.is_null() {
        return NP_ERR_INVALID_ARG;
    }

    #[cfg(windows)]
    {
        if let Some(reader) = win_shm::SharedMemReader::open() {
            if let Some(shm_data) = reader.read_data() {
                let out = &mut *data;
                out.data_fields = 0x3F; // All 6 DOF enabled
                out.frame_signature = (shm_data.data_id & 0xFFFF) as u16;
                // TrackIR rotation units
                out.yaw = shm_data.yaw;
                out.pitch = shm_data.pitch;
                out.roll = shm_data.roll;
                out.x = shm_data.x;
                out.y = shm_data.y;
                out.z = shm_data.z;
                return NP_OK;
            }
        }
    }

    // Default neutral pose if shared memory not connected
    let out = &mut *data;
    out.data_fields = 0x3F;
    out.frame_signature = 0;
    out.yaw = 0.0;
    out.pitch = 0.0;
    out.roll = 0.0;
    out.x = 0.0;
    out.y = 0.0;
    out.z = 0.0;

    NP_OK
}
