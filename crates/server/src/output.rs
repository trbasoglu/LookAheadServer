//! Keeps the TrackIR output (NPClient registry redirect) pointed at this server automatically.

use crate::diagnostics::read_npclient_registry_path;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum OutputOwner {
    Ours,
    Other { name: String },
}

const CHECK_INTERVAL: Duration = Duration::from_secs(5);
/// Two reclaims inside this window mean another running program keeps taking the output back;
/// fighting it would flip the game between trackers, so we stop and warn instead.
const FIGHT_WINDOW: Duration = Duration::from_secs(60);
const MAX_RECLAIMS_IN_WINDOW: usize = 2;

pub fn spawn_watcher(owner: Arc<Mutex<OutputOwner>>) {
    std::thread::Builder::new()
        .name("output-watcher".into())
        .spawn(move || {
            let mut reclaims: VecDeque<Instant> = VecDeque::new();
            loop {
                let path = read_npclient_registry_path();
                let next = if cfg!(not(windows)) || is_ours(path.as_deref()) {
                    OutputOwner::Ours
                } else {
                    reclaims.retain(|t| t.elapsed() < FIGHT_WINDOW);
                    let name = owner_name(path.as_deref());
                    if reclaims.len() >= MAX_RECLAIMS_IN_WINDOW {
                        OutputOwner::Other { name }
                    } else {
                        match claim() {
                            Ok(()) => {
                                if path.is_some() {
                                    tracing::info!("TrackIR çıkışını {name} almıştı, geri alındı");
                                }
                                reclaims.push_back(Instant::now());
                                OutputOwner::Ours
                            }
                            Err(error) => {
                                tracing::warn!("TrackIR çıkışı alınamadı: {error}");
                                OutputOwner::Other { name }
                            }
                        }
                    }
                };
                *owner.lock().unwrap() = next;
                std::thread::sleep(CHECK_INTERVAL);
            }
        })
        .expect("spawn output watcher");
}

fn our_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Games load exactly `Path + "NPClient64.dll"`, so compare that concatenation.
pub fn is_ours(path: Option<&str>) -> bool {
    let Some(path) = path else { return false };
    let loaded = format!("{path}NPClient64.dll").replace('/', "\\");
    let ours = our_dir().join("NPClient64.dll");
    ours.to_string_lossy().eq_ignore_ascii_case(&loaded)
}

/// Human name for whoever owns the redirect, from its folder.
pub fn owner_name(path: Option<&str>) -> String {
    let Some(path) = path else {
        return crate::i18n::s().other_program.into();
    };
    let lower = path.to_lowercase();
    if lower.contains("opentrack") {
        "opentrack".into()
    } else if lower.contains("freetrack") {
        "FreeTrack".into()
    } else if lower.contains("naturalpoint") || lower.contains("trackir") {
        "TrackIR".into()
    } else {
        path.trim_end_matches(['\\', '/'])
            .rsplit(['\\', '/'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(crate::i18n::s().other_program)
            .to_string()
    }
}

/// Points `HKCU\Software\NaturalPoint\NATURALPOINT\NPClient Location\Path` at this server's folder.
#[cfg(windows)]
pub fn claim() -> anyhow::Result<()> {
    use windows::core::w;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    // Games build the path as `Path + "NPClient64.dll"` (plain strcat), so it must end with '\'.
    let mut dir = our_dir().to_string_lossy().to_string();
    if !dir.ends_with('\\') && !dir.ends_with('/') {
        dir.push('\\');
    }
    remember_previous_owner();
    let wide: Vec<u16> = dir.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\NaturalPoint\NATURALPOINT\NPClient Location"),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .ok()?;
        let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
        let result = RegSetValueExW(hkey, w!("Path"), 0, REG_SZ, Some(bytes)).ok();
        let _ = RegCloseKey(hkey);
        result?;
    }
    Ok(())
}

/// Saves the redirect we are about to replace (e.g. opentrack's) once, so the uninstaller can put
/// it back. Same key the old install script used.
#[cfg(windows)]
fn remember_previous_owner() {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};

    let Some(current) = read_npclient_registry_path() else { return };
    if is_ours(Some(&current)) {
        return;
    }
    unsafe {
        let mut size = 0u32;
        let already_saved = RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\LookAhead"),
            w!("PreviousNPClientPath"),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
        .is_ok();
        if already_saved {
            return;
        }
        let wide: Vec<u16> = current.encode_utf16().chain(std::iter::once(0)).collect();
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\LookAhead"),
            w!("PreviousNPClientPath"),
            REG_SZ.0,
            Some(wide.as_ptr().cast()),
            (wide.len() * 2) as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn claim() -> anyhow::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_known_owners() {
        assert_eq!(owner_name(Some(r"C:\Program Files\opentrack\")), "opentrack");
        assert_eq!(owner_name(Some(r"C:\Program Files (x86)\NaturalPoint\TrackIR5\")), "TrackIR");
        assert_eq!(owner_name(Some(r"D:\Tools\HeadCam\")), "HeadCam");
        assert_eq!(owner_name(None), crate::i18n::s().other_program);
    }
}
