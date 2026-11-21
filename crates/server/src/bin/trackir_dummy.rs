//! Stand-in `TrackIR.exe` process.
//!
//! Some TrackIR titles only enable head tracking when a process named `TrackIR.exe`
//! is running; opentrack ships and launches an equivalent dummy for the same reason.
//! It does nothing but idle, and exits on its own once the LookAhead shared memory
//! no longer exists (server and game both closed), so it never lingers.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    use std::time::Duration;
    use windows::core::w;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Memory::{OpenFileMappingW, FILE_MAP_READ};

    // Give the server a moment to create the mapping when launched alongside it.
    std::thread::sleep(Duration::from_secs(5));
    loop {
        match unsafe { OpenFileMappingW(FILE_MAP_READ.0, false, w!("NPClient_SharedMemory")) } {
            Ok(handle) => unsafe {
                let _ = CloseHandle(handle);
            },
            Err(_) => return,
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

#[cfg(not(windows))]
fn main() {}
