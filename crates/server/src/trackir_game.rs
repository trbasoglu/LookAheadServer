//! Which TrackIR game is running, whichever it is: a game is running while it polls
//! NPClient64.dll for the head pose. Until this, only ETS2/ATS were seen, through their telemetry
//! plugin, so the phone took every other game for "no game" and wound tracking down.
//!
//! Polling alone is not enough: games such as Project Wingman stop asking for the pose in menus,
//! hangars, briefings and loading screens, so the game seemed to come and go. Once a game has
//! polled and named itself, it counts as running for as long as its process lives.

use crate::game_title;
use crate::known_games::KnownGames;
use crate::pipeline::PosePipeline;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// A game has polled within this long.
const READING_WINDOW: Duration = Duration::from_secs(2);
const CHECK_INTERVAL: Duration = Duration::from_millis(250);
/// How often a game that stopped polling is looked up among the running processes.
const PROCESS_CHECK_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq)]
pub struct TrackIrGame {
    /// The game's title for people (`Project Wingman`); None if the DLL did not name it.
    pub name: Option<String>,
    /// The program name the DLL wrote (`ProjectWingman-Win64-Shipping`), to follow its process.
    pub exe: Option<String>,
    /// Where the program is, if it could be read.
    pub path: Option<PathBuf>,
}

impl TrackIrGame {
    fn from_exe(exe: Option<String>) -> Self {
        let path = exe.as_deref().and_then(process_path);
        let name = exe.as_deref().map(|exe| game_title::resolve(exe, path.as_deref()));
        Self { name, exe, path }
    }
}

/// `Some` while a game is polling the TrackIR interface, or has polled and is still running.
/// Each game that starts polling is noted in `known`.
pub fn spawn_watcher(pipeline: Arc<PosePipeline>, known: Arc<KnownGames>) -> watch::Receiver<Option<TrackIrGame>> {
    let (tx, rx) = watch::channel(None);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(CHECK_INTERVAL);
        // The count already in memory at start says nothing about now; only a change does.
        let mut last_count = None;
        let mut last_poll: Option<Instant> = None;
        // The game that last polled, kept while its process is alive.
        let mut polled: Option<TrackIrGame> = None;
        let mut process_checked: Option<Instant> = None;
        loop {
            interval.tick().await;
            let output = pipeline.live_snapshot().output;
            let count = output.npclient_poll_count;
            if last_count.is_some_and(|last| last != count) {
                last_poll = Some(Instant::now());
                let exe = output.game_name();
                // The title is looked up once per game, not on every poll.
                if polled.as_ref().is_none_or(|game| game.exe != exe) {
                    let known = Arc::clone(&known);
                    let found = tokio::task::spawn_blocking(move || {
                        let game = TrackIrGame::from_exe(exe);
                        known.record(&game);
                        game
                    })
                    .await;
                    polled = found.ok();
                }
                process_checked = None;
            }
            last_count = Some(count);
            let reading = last_poll.is_some_and(|at| at.elapsed() < READING_WINDOW);
            if !reading {
                match polled.as_ref().and_then(|game| game.exe.as_deref()) {
                    Some(exe) => {
                        if process_checked.is_none_or(|at| at.elapsed() >= PROCESS_CHECK_INTERVAL) {
                            process_checked = Some(Instant::now());
                            if find_process(exe) == Lookup::Gone {
                                polled = None;
                            }
                        }
                    }
                    // Without a name there is no process to follow.
                    None => polled = None,
                }
            }
            let game = polled.clone();
            tx.send_if_modified(|current| {
                if *current == game {
                    false
                } else {
                    match &game {
                        Some(game) => tracing::info!(
                            "TrackIR oyunu algılandı: {} ({})",
                            game.name.as_deref().unwrap_or("?"),
                            game.exe.as_deref().unwrap_or("?")
                        ),
                        None => tracing::info!("TrackIR oyunu kapandı"),
                    }
                    *current = game;
                    true
                }
            });
        }
    });
    rx
}

#[derive(Debug, PartialEq)]
enum Lookup {
    Running(u32),
    Gone,
    /// The process list could not be read: keep the game rather than wind tracking down.
    Unknown,
}

/// The process named `name.exe`. The DLL cuts long names to fit shared memory, so a name at
/// that limit only has to start the program name.
#[cfg(windows)]
fn find_process(name: &str) -> Lookup {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Lookup::Unknown;
    };
    let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut found = Lookup::Gone;
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
    while more {
        let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
        let exe = String::from_utf16_lossy(&entry.szExeFile[..len]);
        if names_match(&exe, name) {
            found = Lookup::Running(entry.th32ProcessID);
            break;
        }
        more = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snapshot) };
    found
}

#[cfg(not(windows))]
fn find_process(_name: &str) -> Lookup {
    Lookup::Unknown
}

/// Where the running program named `name` lives, to find its title.
#[cfg(windows)]
fn process_path(name: &str) -> Option<PathBuf> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let Lookup::Running(pid) = find_process(name) else {
        return None;
    };
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    let result = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut len) };
    let _ = unsafe { CloseHandle(process) };
    result.ok()?;
    Some(PathBuf::from(String::from_utf16_lossy(&buffer[..len as usize])))
}

#[cfg(not(windows))]
fn process_path(_name: &str) -> Option<PathBuf> {
    None
}

/// `exe` (as the system lists it) against the name the DLL wrote.
fn names_match(exe: &str, name: &str) -> bool {
    let encoded = lookahead_protocol::shm::encode_game_exe(exe);
    let end = encoded.iter().position(|&b| b == 0).unwrap_or(encoded.len());
    String::from_utf8_lossy(&encoded[..end]).eq_ignore_ascii_case(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lookahead_protocol::TrackIrSharedData;

    #[test]
    fn matches_the_process_the_dll_named() {
        assert!(names_match("ProjectWingman-Win64-Shipping.exe", "ProjectWingman-Win64-Shipping"));
        assert!(names_match("projectwingman-win64-shipping.EXE", "ProjectWingman-Win64-Shipping"));
        assert!(!names_match("ProjectWingman.exe", "ProjectWingman-Win64-Shipping"));
        let long = format!("{}.exe", "A".repeat(40));
        assert!(names_match(&long, &"A".repeat(31)));
    }

    #[cfg(windows)]
    #[test]
    fn finds_a_running_process_and_its_path() {
        let me = std::env::current_exe().unwrap();
        let name = lookahead_protocol::shm::encode_game_exe(&me.to_string_lossy());
        let name = TrackIrSharedData { game_exe: name, ..Default::default() }.game_name().unwrap();
        assert!(matches!(find_process(&name), Lookup::Running(_)));
        assert_eq!(find_process("no-such-game-lookahead"), Lookup::Gone);
        let path = process_path(&name).unwrap();
        assert_eq!(path.file_name(), me.file_name());
    }
}
