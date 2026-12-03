use lookahead_protocol::shm::TrackIrSharedData;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

pub struct SharedMemoryWriter {
    data_id: AtomicU32,
    #[cfg(windows)]
    win_handle: windows::Win32::Foundation::HANDLE,
    #[cfg(windows)]
    win_view: *mut std::ffi::c_void,
    #[cfg(not(windows))]
    fallback_data: std::sync::RwLock<TrackIrSharedData>,
}

unsafe impl Send for SharedMemoryWriter {}
unsafe impl Sync for SharedMemoryWriter {}

impl SharedMemoryWriter {
    pub fn new() -> anyhow::Result<Arc<Self>> {
        #[cfg(windows)]
        {
            use windows::core::w;
            use windows::Win32::System::Memory::{
                CreateFileMappingW, MapViewOfFile, FILE_MAP_ALL_ACCESS, PAGE_READWRITE,
            };
            use std::mem::size_of;

            unsafe {
                let size = size_of::<TrackIrSharedData>() as u32;
                let handle = CreateFileMappingW(
                    windows::Win32::Foundation::INVALID_HANDLE_VALUE,
                    None,
                    PAGE_READWRITE,
                    0,
                    size,
                    w!("NPClient_SharedMemory"),
                )?;

                let view = MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, size as usize);
                if view.Value.is_null() {
                    let _ = windows::Win32::Foundation::CloseHandle(handle);
                    return Err(anyhow::anyhow!("Failed to map view of shared memory"));
                }

                Ok(Arc::new(Self {
                    data_id: AtomicU32::new(1),
                    win_handle: handle,
                    win_view: view.Value,
                }))
            }
        }

        #[cfg(not(windows))]
        {
            Ok(Arc::new(Self {
                data_id: AtomicU32::new(1),
                fallback_data: std::sync::RwLock::new(TrackIrSharedData::default()),
            }))
        }
    }

    pub fn snapshot(&self) -> TrackIrSharedData {
        #[cfg(windows)]
        unsafe {
            if !self.win_view.is_null() {
                return std::ptr::read_volatile(self.win_view as *const TrackIrSharedData);
            }
            TrackIrSharedData::default()
        }
        #[cfg(not(windows))]
        {
            self.fallback_data.read().map(|value| *value).unwrap_or_default()
        }
    }

    pub fn update_pose(&self, yaw: f32, pitch: f32, roll: f32, x: f32, y: f32, z: f32) {
        let id = self.data_id.fetch_add(1, Ordering::Relaxed);

        let data = TrackIrSharedData {
            data_id: id,
            cam_views: 0,
            yaw,
            pitch,
            roll,
            x,
            y,
            z,
            raw_x: x,
            raw_y: y,
            raw_z: z,
            status: 1, // Active tracking
            npclient_poll_count: 0, // Written by NPClient64.dll, preserved below.
            npclient_last_status: 0, // Written by NPClient64.dll, preserved below.
            game_exe: [0; lookahead_protocol::shm::GAME_EXE_LEN], // Written by NPClient64.dll, preserved below.
        };

        #[cfg(windows)]
        unsafe {
            if !self.win_view.is_null() {
                let bytes_before_poll_counter = std::mem::offset_of!(TrackIrSharedData, npclient_poll_count);
                std::ptr::copy_nonoverlapping(
                    (&data as *const TrackIrSharedData).cast::<u8>(),
                    self.win_view.cast::<u8>(),
                    bytes_before_poll_counter,
                );
            }
        }

        #[cfg(not(windows))]
        {
            if let Ok(mut lock) = self.fallback_data.write() {
                *lock = data;
            }
        }
    }
}

impl Drop for SharedMemoryWriter {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            if !self.win_view.is_null() {
                let _ = windows::Win32::System::Memory::UnmapViewOfFile(
                    windows::Win32::System::Memory::MEMORY_MAPPED_VIEW_ADDRESS {
                        Value: self.win_view,
                    },
                );
            }
            if !self.win_handle.is_invalid() {
                let _ = windows::Win32::Foundation::CloseHandle(self.win_handle);
            }
        }
    }
}
