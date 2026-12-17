//! Every game that has asked LookAhead for the head pose, kept between runs in
//! `%LOCALAPPDATA%\LookAhead\games.json`. A game is noted as soon as it polls the TrackIR
//! interface, phone or no phone, so the list shows which games support head tracking.

use crate::trackir_game::TrackIrGame;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const FILE_NAME: &str = "games.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KnownGame {
    /// The title shown to people (`Project Wingman`).
    pub name: String,
    /// The program name the DLL wrote; the key of the list.
    pub exe: String,
    /// Where the program was, if it could be read.
    #[serde(default)]
    pub path: Option<String>,
    /// Unix seconds.
    pub first_seen: u64,
    pub last_seen: u64,
    /// How many times it was started and polled.
    #[serde(default)]
    pub sessions: u32,
}

pub struct KnownGames {
    file: Option<PathBuf>,
    games: Mutex<Vec<KnownGame>>,
}

impl KnownGames {
    /// The saved list; empty when there is none or it cannot be read.
    pub fn load() -> Self {
        let file = crate::pairing_key::data_dir().join(FILE_NAME);
        let games = std::fs::read(&file)
            .ok()
            .and_then(|bytes| match serde_json::from_slice(&bytes) {
                Ok(games) => Some(games),
                Err(error) => {
                    tracing::warn!("Oyun listesi okunamadı ({}): {error}", file.display());
                    None
                }
            })
            .unwrap_or_default();
        let known = Self { file: Some(file), games: Mutex::new(games) };
        known.retitle();
        known
    }

    /// Looks the titles up again, so a better way of naming games (Epic's manifests, say)
    /// also fixes games saved before it.
    fn retitle(&self) {
        let changed = {
            let mut games = self.lock();
            let mut changed = false;
            for game in games.iter_mut() {
                let Some(path) = game.path.as_deref().map(std::path::Path::new) else { continue };
                if !path.exists() {
                    continue;
                }
                let title = crate::game_title::resolve(&game.exe, Some(path));
                if title != game.name {
                    tracing::info!("Oyun adı düzeltildi: {} -> {title}", game.name);
                    game.name = title;
                    changed = true;
                }
            }
            changed
        };
        if changed {
            self.save();
        }
    }

    #[cfg(test)]
    pub(crate) fn in_memory() -> Self {
        Self { file: None, games: Mutex::new(Vec::new()) }
    }

    /// Most recently played first.
    pub fn list(&self) -> Vec<KnownGame> {
        let mut games = self.lock().clone();
        games.sort_by_key(|game| std::cmp::Reverse(game.last_seen));
        games
    }

    /// Notes that `game` has started polling. Games without a name cannot be told apart and
    /// are skipped.
    pub fn record(&self, game: &TrackIrGame) {
        let Some(exe) = game.exe.clone() else { return };
        let name = game.name.clone().unwrap_or_else(|| exe.clone());
        let path = game.path.as_ref().map(|p| p.display().to_string());
        let now = now();
        {
            let mut games = self.lock();
            match games.iter_mut().find(|known| known.exe.eq_ignore_ascii_case(&exe)) {
                Some(known) => {
                    known.name = name;
                    known.path = path.or(known.path.take());
                    known.last_seen = now;
                    known.sessions = known.sessions.saturating_add(1);
                }
                None => {
                    tracing::info!("Yeni TrackIR destekli oyun kaydedildi: {name} ({exe})");
                    games.push(KnownGame { name, exe, path, first_seen: now, last_seen: now, sessions: 1 });
                }
            }
        }
        self.save();
    }

    pub fn forget(&self, exe: &str) {
        self.lock().retain(|known| !known.exe.eq_ignore_ascii_case(exe));
        self.save();
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let json = match serde_json::to_vec_pretty(&*self.lock()) {
            Ok(json) => json,
            Err(error) => return tracing::warn!("Oyun listesi yazılamadı: {error}"),
        };
        let saved = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(file, json));
        if let Err(error) = saved {
            tracing::warn!("Oyun listesi kaydedilemedi ({}): {error}", file.display());
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<KnownGame>> {
        self.games.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(exe: &str, name: &str) -> TrackIrGame {
        TrackIrGame { name: Some(name.into()), exe: Some(exe.into()), path: None }
    }

    #[test]
    fn remembers_each_game_once_and_counts_its_sessions() {
        let known = KnownGames::in_memory();
        known.record(&game("ProjectWingman-Win64-Shipping", "Project Wingman"));
        known.record(&game("eurotrucks2", "Euro Truck Simulator 2"));
        known.record(&game("projectwingman-win64-shipping", "Project Wingman"));
        known.record(&TrackIrGame { name: None, exe: None, path: None });
        let list = known.list();
        assert_eq!(list.len(), 2);
        let wingman = list.iter().find(|g| g.name == "Project Wingman").unwrap();
        assert_eq!(wingman.sessions, 2);
        known.forget("ProjectWingman-Win64-Shipping");
        assert_eq!(known.list().len(), 1);
    }

    #[test]
    fn reads_lists_saved_before_new_fields() {
        let json = r#"[{"name":"Project Wingman","exe":"ProjectWingman-Win64-Shipping","first_seen":1,"last_seen":2}]"#;
        let games: Vec<KnownGame> = serde_json::from_str(json).unwrap();
        assert_eq!(games[0].sessions, 0);
        assert_eq!(games[0].path, None);
    }
}
