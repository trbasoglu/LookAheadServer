//! State shared between the network tasks (tokio), the window (egui) and the tray thread.

use crate::output::OutputOwner;
use crate::pipeline::PosePipeline;
use crate::trackir_game::TrackIrGame;
use lookahead_protocol::telemetry::TelemetrySharedData;
use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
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

/// Which side is too old for the other, so the user can be told what to update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Update {
    Phone,
    Pc,
}

impl Update {
    /// `theirs` against `ours`: a protocol version or a compatibility level.
    pub fn needed(theirs: u32, ours: u32) -> Option<Update> {
        match theirs.cmp(&ours) {
            std::cmp::Ordering::Less => Some(Update::Phone),
            std::cmp::Ordering::Greater => Some(Update::Pc),
            std::cmp::Ordering::Equal => None,
        }
    }
}

struct StreamPosition {
    port: u16,
    sequence: u32,
    timestamp_us: u64,
}

pub struct ServerHandle {
    pub pipeline: Arc<PosePipeline>,
    pub telemetry: watch::Receiver<Option<TelemetrySharedData>>,
    /// Any TrackIR game polling for the head pose right now, ETS2/ATS or not.
    pub trackir_game: watch::Receiver<Option<TrackIrGame>>,
    pub output: Arc<Mutex<OutputOwner>>,
    /// The address the QR code and mDNS give out. Changes while running (sleep, another network).
    local_ip: Mutex<String>,
    pub port: u16,
    key: String,
    commands: broadcast::Sender<PhoneCommand>,
    sessions: AtomicU32,
    connect_events: AtomicU64,
    last_phone: Mutex<Option<(IpAddr, Instant)>>,
    sequences: Mutex<BTreeMap<u64, (IpAddr, Option<StreamPosition>)>>,
    update: Mutex<BTreeMap<u64, Update>>,
}

impl ServerHandle {
    pub fn new(
        pipeline: Arc<PosePipeline>,
        telemetry: watch::Receiver<Option<TelemetrySharedData>>,
        trackir_game: watch::Receiver<Option<TrackIrGame>>,
        output: Arc<Mutex<OutputOwner>>,
        local_ip: String,
        port: u16,
        key: String,
    ) -> Arc<Self> {
        Arc::new(Self {
            pipeline,
            telemetry,
            trackir_game,
            output,
            local_ip: Mutex::new(local_ip),
            port,
            key,
            commands: broadcast::channel(8).0,
            sessions: AtomicU32::new(0),
            connect_events: AtomicU64::new(0),
            last_phone: Mutex::new(None),
            sequences: Mutex::new(BTreeMap::new()),
            update: Mutex::new(BTreeMap::new()),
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
        let id = self.connect_events.fetch_add(1, Ordering::Relaxed);
        *self.last_phone.lock().unwrap() = Some((peer, Instant::now()));
        self.sequences.lock().unwrap().insert(id, (peer, None));
        SessionGuard { handle: Arc::clone(self), id }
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

    /// Use the newest authenticated control session for this IP, across UDP port changes.
    pub fn accept_sequence(&self, peer: SocketAddr, sequence: u32, timestamp_us: u64) -> Result<(), &'static str> {
        let mut sessions = self.sequences.lock().unwrap();
        let (_, last) = sessions.values_mut().rev().find(|(ip, _)| *ip == peer.ip())
            .ok_or("no authenticated TCP session for UDP source IP")?;
        if let Some(prev) = last {
            // Android's pose timestamp survives socket recreation. Require a newer pose
            // before switching ports so delayed packets cannot switch the stream back.
            if prev.port != peer.port() {
                if timestamp_us <= prev.timestamp_us {
                    return Err("stale pose from another UDP port");
                }
            } else if timestamp_us < prev.timestamp_us ||
                !(1..=i32::MAX as u32).contains(&sequence.wrapping_sub(prev.sequence)) {
                return Err("stale pose on active UDP port");
            }
        }
        *last = Some(StreamPosition { port: peer.port(), sequence, timestamp_us });
        Ok(())
    }

    pub fn update_needed(&self) -> Option<Update> {
        self.update.lock().unwrap().values().next_back().copied()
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

pub struct SessionGuard {
    handle: Arc<ServerHandle>,
    id: u64,
}

impl SessionGuard {
    /// What this phone's level shows.
    pub fn set_update(&self, update: Option<Update>) {
        let mut notice = self.handle.update.lock().unwrap();
        match update {
            Some(update) => notice.insert(self.id, update),
            None => notice.remove(&self.id),
        };
    }
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        self.handle.sequences.lock().unwrap().remove(&self.id);
        self.set_update(None);
        self.handle.sessions.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_takes_its_notice_with_it() {
        let handle = ServerHandle::new(
            PosePipeline::new(crate::shm_writer::SharedMemoryWriter::new().unwrap()),
            watch::channel(None).1,
            watch::channel(None).1,
            Arc::new(Mutex::new(OutputOwner::Ours)),
            String::new(),
            0,
            String::new(),
        );
        let peer = IpAddr::from([127, 0, 0, 1]);
        let current = handle.phone_connected(peer);
        let first = SocketAddr::new(peer, 4120);
        let second = SocketAddr::new(peer, 4121);
        assert!(handle.accept_sequence(first, u32::MAX, 1).is_ok());
        assert!(handle.accept_sequence(first, 0, 2).is_ok());
        assert!(handle.accept_sequence(first, 108000, 3).is_ok());
        assert!(handle.accept_sequence(second, 0, 4).is_ok());
        assert!(handle.accept_sequence(first, 108000, 3).is_err());
        assert!(handle.accept_sequence(second, 0, 4).is_err());
        current.set_update(None);
        let old = handle.phone_connected(peer);
        old.set_update(Some(Update::Phone));
        assert_eq!(handle.update_needed(), Some(Update::Phone));
        drop(old);
        drop(current);
        assert!(handle.accept_sequence(second, 1, 5).is_err());
        assert_eq!(handle.update_needed(), None);
    }
}
