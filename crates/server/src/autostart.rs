//! "Windows ile başlat": a value under HKCU\...\CurrentVersion\Run that starts the server hidden in the tray.

pub const TRAY_ARG: &str = "--tray";

#[cfg(windows)]
mod imp {
    use windows::core::{w, PCWSTR};
    use windows::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
    };

    const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
    const VALUE: PCWSTR = w!("LookAhead");

    pub fn is_enabled() -> bool {
        let mut size = 0u32;
        unsafe {
            RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE, RRF_RT_REG_SZ, None, None, Some(&mut size)).is_ok()
        }
    }

    pub fn set(enabled: bool) -> anyhow::Result<()> {
        unsafe {
            if enabled {
                let exe = std::env::current_exe()?;
                let command = format!("\"{}\" {}", exe.display(), super::TRAY_ARG);
                let wide: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    RUN_KEY,
                    VALUE,
                    REG_SZ.0,
                    Some(wide.as_ptr().cast()),
                    (wide.len() * 2) as u32,
                )
                .ok()?;
            } else {
                let result = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE);
                // Already absent is fine.
                if result.is_err() && is_enabled() {
                    result.ok()?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use std::sync::atomic::{AtomicBool, Ordering};

    static ENABLED: AtomicBool = AtomicBool::new(false);

    pub fn is_enabled() -> bool {
        ENABLED.load(Ordering::Relaxed)
    }

    pub fn set(enabled: bool) -> anyhow::Result<()> {
        ENABLED.store(enabled, Ordering::Relaxed);
        Ok(())
    }
}

pub use imp::{is_enabled, set};
