//! Which TrackIR game is running, whichever it is: a game is running while it polls
//! NPClient64.dll for the head pose. Until this, only ETS2/ATS were seen, through their telemetry
//! plugin, so the phone took every other game for "no game" and wound tracking down.

use crate::pipeline::PosePipeline;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// A game has polled within this long.
const READING_WINDOW: Duration = Duration::from_secs(2);
const CHECK_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, PartialEq)]
pub struct TrackIrGame {
    /// The game's program name, as the DLL wrote it; None if it did not.
    pub name: Option<String>,
}

/// `Some` while a game is polling the TrackIR interface.
pub fn spawn_watcher(pipeline: Arc<PosePipeline>) -> watch::Receiver<Option<TrackIrGame>> {
    let (tx, rx) = watch::channel(None);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(CHECK_INTERVAL);
        // The count already in memory at start says nothing about now; only a change does.
        let mut last_count = None;
        let mut last_poll: Option<Instant> = None;
        loop {
            interval.tick().await;
            let output = pipeline.live_snapshot().output;
            let count = output.npclient_poll_count;
            if last_count.is_some_and(|last| last != count) {
                last_poll = Some(Instant::now());
            }
            last_count = Some(count);
            let game = last_poll
                .filter(|at| at.elapsed() < READING_WINDOW)
                .map(|_| TrackIrGame { name: output.game_name() });
            tx.send_if_modified(|current| {
                if *current == game {
                    false
                } else {
                    if let Some(game) = &game {
                        tracing::info!("TrackIR oyunu algılandı: {}", game.name.as_deref().unwrap_or("?"));
                    }
                    *current = game;
                    true
                }
            });
        }
    });
    rx
}
