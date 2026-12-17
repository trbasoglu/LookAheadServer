use crate::i18n::{fill, s};
use crate::link_quality::LinkQuality;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum Fix {
    ClaimOutput,
    EnableTrackIr(PathBuf),
}

#[derive(Debug, Clone)]
pub struct DiagnosticCheckResult {
    pub name: &'static str,
    pub passed: bool,
    pub details: String,
    /// Shown as a "Düzelt" button when present.
    pub fix: Option<Fix>,
}

impl DiagnosticCheckResult {
    fn ok(name: &'static str, details: impl Into<String>) -> Self {
        Self { name, passed: true, details: details.into(), fix: None }
    }

    fn problem(name: &'static str, details: impl Into<String>, fix: Option<Fix>) -> Self {
        Self { name, passed: false, details: details.into(), fix }
    }
}

pub struct DiagnosticEngine;

impl DiagnosticEngine {
    pub fn run_all(packets_last_second: u32, link: Option<LinkQuality>, telemetry_live: bool) -> Vec<DiagnosticCheckResult> {
        vec![
            Self::check_registry(),
            Self::check_dll_exists(),
            Self::check_game_config(s().d_ets2, "Euro Truck Simulator 2"),
            Self::check_game_config(s().d_ats, "American Truck Simulator"),
            Self::check_firewall(),
            Self::check_incoming_packets(packets_last_second),
            Self::check_link(link),
            Self::check_telemetry(telemetry_live),
        ]
    }

    pub fn check_registry() -> DiagnosticCheckResult {
        let name = s().d_redirect;
        let Some(path) = read_npclient_registry_path() else {
            return DiagnosticCheckResult::problem(name, s().d_redirect_missing, Some(Fix::ClaimOutput));
        };
        let loaded = format!("{path}NPClient64.dll").replace('/', "\\");
        if !path.ends_with('\\') && !path.ends_with('/') {
            DiagnosticCheckResult::problem(name, fill(s().d_redirect_no_slash, &[&loaded]), Some(Fix::ClaimOutput))
        } else if !crate::output::is_ours(Some(&path)) {
            let owner = crate::output::owner_name(Some(&path));
            DiagnosticCheckResult::problem(name, fill(s().d_redirect_other, &[&owner, &loaded]), Some(Fix::ClaimOutput))
        } else if !Path::new(&loaded).exists() {
            DiagnosticCheckResult::problem(name, fill(s().d_redirect_no_file, &[&loaded]), None)
        } else {
            DiagnosticCheckResult::ok(name, s().d_redirect_ok)
        }
    }

    pub fn check_dll_exists() -> DiagnosticCheckResult {
        const NAME: &str = "NPClient64.dll";
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        let dll_path = exe_dir.join("NPClient64.dll");
        if dll_path.exists() {
            DiagnosticCheckResult::ok(NAME, s().d_dll_ok)
        } else {
            DiagnosticCheckResult::problem(NAME, fill(s().d_dll_missing, &[&dll_path.display()]), None)
        }
    }

    fn check_game_config(name: &'static str, game_folder: &str) -> DiagnosticCheckResult {
        let path = get_user_documents_dir().join(game_folder).join("config.cfg");
        if !path.exists() {
            return DiagnosticCheckResult::ok(name, s().d_cfg_missing);
        }
        match std::fs::read_to_string(&path) {
            Ok(content) if content.contains(r#"uset g_trackir "1""#) => {
                DiagnosticCheckResult::ok(name, "g_trackir \"1\"")
            }
            Ok(_) => DiagnosticCheckResult::problem(
                name,
                s().d_cfg_off,
                Some(Fix::EnableTrackIr(path)),
            ),
            Err(_) => DiagnosticCheckResult::problem(name, s().d_cfg_unreadable, None),
        }
    }

    pub fn check_firewall() -> DiagnosticCheckResult {
        DiagnosticCheckResult::ok(s().d_firewall, s().d_firewall_ok)
    }

    pub fn check_incoming_packets(packets_last_second: u32) -> DiagnosticCheckResult {
        let name = s().d_packets;
        if packets_last_second > 0 {
            DiagnosticCheckResult::ok(name, fill(s().d_packets_ok, &[&packets_last_second]))
        } else {
            DiagnosticCheckResult::problem(name, s().d_packets_none, None)
        }
    }

    fn check_link(link: Option<LinkQuality>) -> DiagnosticCheckResult {
        let name = s().d_link;
        match link {
            Some(link) if link.unstable => {
                DiagnosticCheckResult::problem(name, fill(s().d_link_bad, &[&link.late_percent]), None)
            }
            Some(link) => DiagnosticCheckResult::ok(name, fill(s().jitter, &[&link.jitter_ms])),
            // Whether packets come at all is the check before this one.
            None => DiagnosticCheckResult::ok(name, s().d_link_unknown),
        }
    }

    pub fn check_telemetry(live: bool) -> DiagnosticCheckResult {
        let name = s().d_hud;
        if live {
            DiagnosticCheckResult::ok(name, s().d_hud_ok)
        } else {
            DiagnosticCheckResult::problem(name, s().d_hud_none, None)
        }
    }
}

pub fn apply_fix(fix: &Fix) -> anyhow::Result<()> {
    match fix {
        Fix::ClaimOutput => crate::output::claim(),
        Fix::EnableTrackIr(path) => {
            let content = std::fs::read_to_string(path)?;
            std::fs::write(path, enable_trackir(&content))?;
            Ok(())
        }
    }
}

/// Sets `uset g_trackir "1"`, replacing an existing g_trackir line or appending one.
fn enable_trackir(content: &str) -> String {
    let mut found = false;
    let mut lines: Vec<String> = content
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("uset g_trackir ") {
                found = true;
                r#"uset g_trackir "1""#.to_string()
            } else {
                line.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(r#"uset g_trackir "1""#.to_string());
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn get_user_documents_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(userprofile) = std::env::var("USERPROFILE") {
            return PathBuf::from(userprofile).join("Documents");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join("Documents");
    }
    PathBuf::from(".")
}

/// Reads `HKCU\Software\NaturalPoint\NATURALPOINT\NPClient Location\Path`.
#[cfg(windows)]
pub fn read_npclient_registry_path() -> Option<String> {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};

    let mut buffer = [0u16; 1024];
    let mut size = (buffer.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\NaturalPoint\NATURALPOINT\NPClient Location"),
            w!("Path"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status.is_err() {
        return None;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let path = String::from_utf16_lossy(&buffer[..len]);
    (!path.is_empty()).then_some(path)
}

#[cfg(not(windows))]
pub fn read_npclient_registry_path() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unstable_link_is_a_problem() {
        let link = LinkQuality { jitter_ms: 90, late_percent: 18, unstable: true };
        let bad = DiagnosticEngine::check_link(Some(link));
        assert!(!bad.passed && bad.details.contains("18"));
        assert!(DiagnosticEngine::check_link(Some(LinkQuality { unstable: false, ..link })).passed);
        assert!(DiagnosticEngine::check_link(None).passed);
    }

    #[test]
    fn enables_trackir_in_config() {
        assert_eq!(enable_trackir("uset a \"1\"\nuset g_trackir \"0\"\n"), "uset a \"1\"\nuset g_trackir \"1\"\n");
        assert_eq!(enable_trackir("uset a \"1\"\n"), "uset a \"1\"\nuset g_trackir \"1\"\n");
    }
}
