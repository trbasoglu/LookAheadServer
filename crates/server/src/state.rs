//! State shared between the network tasks (tokio), the window (egui) and the tray thread.

use crate::known_games::KnownGames;
use crate::output::OutputOwner;
use crate::pipeline::PosePipeline;
use crate::trackir_game::TrackIrGame;
use lookahead_protocol::telemetry::TelemetrySharedData;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::sync::{broadcast, watch};

/// Messages pushed to every connected phone on the control channel.
#[derive(Clone, Copy, Debug)]
pub enum PhoneCommand {
    Center,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    WaitingForPhone,
    NoFace,
    Tracking,
    /// Another program (e.g. opentrack) owns the TrackIR output.
    OutputTaken(String),
}

pub struct ServerHandle {
    pub pipeline: Arc<PosePipeline>,
    pub telemetry: watch::Receiver<Option<TelemetrySharedData>>,
    /// Any TrackIR game polling for the head pose right now, ETS2/ATS or not.
    pub trackir_game: watch::Receiver<Option<TrackIrGame>>,
    /// Every game that has polled the TrackIR interface, kept between runs.
    pub known_games: Arc<KnownGames>,
    pub output: Arc<Mutex<OutputOwner>>,
    /// The address the QR code and mDNS give out. Changes while running (sleep, another network).
    local_ip: Mutex<String>,
    pub port: u16,
    key: String,
    commands: broadcast::Sender<PhoneCommand>,
    sessions: AtomicU32,
    connect_events: AtomicU64,
    last_phone: Mutex<Option<(IpAddr, Instant)>>,
}

impl ServerHandle {
    pub fn new(
        pipeline: Arc<PosePipeline>,
        telemetry: watch::Receiver<Option<TelemetrySharedData>>,
        trackir_game: watch::Receiver<Option<TrackIrGame>>,
        known_games: Arc<KnownGames>,
        output: Arc<Mutex<OutputOwner>>,
        local_ip: String,
        port: u16,
        key: String,
    ) -> Arc<Self> {
        Arc::new(Self {
            pipeline,
            telemetry,
            trackir_game,
            known_games,
            output,
            local_ip: Mutex::new(local_ip),
            port,
            key,
            commands: broadcast::channel(8).0,
            sessions: AtomicU32::new(0),
            connect_events: AtomicU64::new(0),
            last_phone: Mutex::new(None),
        })
    }

    pub fn local_ip(&self) -> String {
        self.local_ip.lock().unwrap().clone()
    }

    /// Returns true if the address changed.
    pub fn set_local_ip(&self, ip: &str) -> bool {
        let mut current = self.local_ip.lock().unwrap();
        if *current == ip {
            return false;
        }
        *current = ip.to_string();
        true
    }

    /// The QR payload for the address as it is now.
    pub fn pairing_url(&self) -> String {
        crate::qr::pairing_url(&self.local_ip(), self.port, &self.key, crate::i18n::s().pc_name)
    }

    pub fn subscribe_commands(&self) -> broadcast::Receiver<PhoneCommand> {
        self.commands.subscribe()
    }

    /// The phone owns the calibration, so recentering is done there.
    pub fn center(&self) {
        let _ = self.commands.send(PhoneCommand::Center);
    }

    /// Call after a phone authenticates; the session counts as connected until the guard drops.
    pub fn phone_connected(self: &Arc<Self>, peer: IpAddr) -> SessionGuard {
        self.sessions.fetch_add(1, Ordering::Relaxed);
        self.connect_events.fetch_add(1, Ordering::Relaxed);
        *self.last_phone.lock().unwrap() = Some((peer, Instant::now()));
        SessionGuard(Arc::clone(self))
    }

    pub fn phone_sessions(&self) -> u32 {
        self.sessions.load(Ordering::Relaxed)
    }

    /// Increases on every successful phone connection (closes the pairing window).
    pub fn connect_events(&self) -> u64 {
        self.connect_events.load(Ordering::Relaxed)
    }

    pub fn last_phone(&self) -> Option<(IpAddr, Instant)> {
        *self.last_phone.lock().unwrap()
    }

    pub fn trackir_game_now(&self) -> Option<TrackIrGame> {
        self.trackir_game.borrow().clone()
    }

    pub fn telemetry_now(&self) -> Option<TelemetrySharedData> {
        *self.telemetry.borrow()
    }

    pub fn status(&self) -> Status {
        if let OutputOwner::Other { name } = &*self.output.lock().unwrap() {
            return Status::OutputTaken(name.clone());
        }
        if self.phone_sessions() == 0 {
            Status::WaitingForPhone
        } else if self.pipeline.get_packets_last_2s() > 0 && self.pipeline.is_tracking_active() {
            Status::Tracking
        } else {
            Status::NoFace
        }
    }
}

pub struct SessionGuard(Arc<ServerHandle>);

impl Drop for SessionGuard {
    fn drop(&mut self) {
        self.0.sessions.fetch_sub(1, Ordering::Relaxed);
    }
}
