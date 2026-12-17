//! State shared between the network tasks (tokio), the window (egui) and the tray thread.

use crate::known_games::KnownGames;
use crate::output::OutputOwner;
use crate::pipeline::PosePipeline;
use crate::trackir_game::TrackIrGame;
use lookahead_protocol::telemetry::TelemetrySharedData;
use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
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

pub(crate) const NO_UDP_SESSION: &str = "no authenticated TCP session for UDP source IP; reconnect TCP from the same IP (required after server restart or reconnect grace expiry)";

/// How long an ended control session still vouches for its IP's UDP poses, so tracking survives
/// the control client's reconnect backoff (1, 2, 4, 8, then 10 s) after a Wi-Fi hiccup.
const UDP_GRACE: Duration = Duration::from_secs(30);

/// How long a refused protocol version is shown while no phone is connected.
const MISMATCH_SHOWN: Duration = Duration::from_secs(120);

/// Within one stream the sequence only moves this little: up to this far ahead is the next pose
/// (lost packets in between), up to this far behind a delayed or replayed one.
const REPLAY_WINDOW: u32 = 10_000;

/// After a restart, how long the old stream's packets are still in flight and refused.
const RETIRED_FOR: Duration = Duration::from_secs(2);

/// A step back shorter than this is a late or reordered pose, never a restart: Wi-Fi reorders
/// only a few packets. A restart from a stream shorter than this is missed, and the new stream is
/// taken once its sequence passes the old one, within about a second at 60 Hz.
const MIN_RESTART_STEP: u32 = 64;

struct StreamPosition {
    port: u16,
    sequence: u32,
    /// The newest timestamp accepted in this stream, from either clock: a restart must beat it.
    /// Anyone on the network can resend an old signed pose, but not one newer than all of these.
    newest_timestamp_us: u64,
    /// Ports of streams that restarts replaced, each until [RETIRED_FOR] has passed: their late
    /// packets must not take the stream back.
    retired: Vec<(u16, Instant)>,
    /// Where the stream was when it last restarted on the same port, until [RETIRED_FOR] has
    /// passed: there only the sequence tells the old stream's late packets apart.
    retired_sequence: Option<(u32, Instant)>,
}

/// How far apart two sequences are, either way round.
fn distance(a: u32, b: u32) -> u32 {
    a.wrapping_sub(b).min(b.wrapping_sub(a))
}

struct Session {
    ip: IpAddr,
    stream: Option<StreamPosition>,
    update: Option<Update>,
    /// When the control connection closed; UDP from its IP is still accepted for [UDP_GRACE].
    ended: Option<Instant>,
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
    /// By connection id, so the newest session is last.
    phones: Mutex<BTreeMap<u64, Session>>,
    /// A phone refused at HELLO for its protocol version, and when.
    mismatch: Mutex<Option<(Update, Instant)>>,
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
            phones: Mutex::new(BTreeMap::new()),
            mismatch: Mutex::new(None),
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
        let mut phones = self.phones.lock().unwrap();
        phones.retain(|_, s| s.ended.is_none_or(|t| t.elapsed() < UDP_GRACE));
        phones.insert(id, Session { ip: peer, stream: None, update: None, ended: None });
        *self.mismatch.lock().unwrap() = None;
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

    /// Accepts a pose from the newest live control session for its IP or, with none live, the one
    /// that ended last, if within [UDP_GRACE]: the phone was streaming to that one.
    ///
    /// The sequence orders poses, and carries on when the phone recreates its UDP socket. The phone
    /// stamps camera poses and its neutral pose from different clocks, so timestamps are compared
    /// only when the sequence breaks off (anything but up to [REPLAY_WINDOW] ahead). That is a
    /// delayed or replayed pose, or a recreated pose streamer starting again near zero, on the same
    /// port or a new one. A restart is taken only with a timestamp newer than any so far, so one led
    /// by a neutral pose (the lower clock) waits for the first camera pose.
    pub fn accept_sequence(&self, peer: SocketAddr, sequence: u32, timestamp_us: u64) -> Result<(), &'static str> {
        let mut phones = self.phones.lock().unwrap();
        let ip = peer.ip();
        let live = phones.iter().rev().find(|(_, s)| s.ip == ip && s.ended.is_none());
        let in_grace = || phones.iter()
            .filter(|(_, s)| s.ip == ip && s.ended.is_some_and(|t| t.elapsed() < UDP_GRACE))
            .max_by_key(|(_, s)| s.ended);
        let Some((&id, _)) = live.or_else(in_grace) else {
            return Err(NO_UDP_SESSION);
        };
        let session = phones.get_mut(&id).expect("found above");
        let port = peer.port();
        let mut retired = Vec::new();
        let mut retired_sequence = None;
        let mut newest_timestamp_us = timestamp_us;
        if let Some(prev) = &session.stream {
            retired = prev.retired.iter().copied().filter(|(_, at)| at.elapsed() < RETIRED_FOR).collect();
            if retired.iter().any(|&(old, _)| old == port) {
                return Err("late pose from a restarted stream's old UDP port");
            }
            retired_sequence = prev.retired_sequence.filter(|(_, at)| at.elapsed() < RETIRED_FOR);
            let ahead = sequence.wrapping_sub(prev.sequence);
            let behind = prev.sequence.wrapping_sub(sequence);
            if (1..=REPLAY_WINDOW).contains(&ahead) {
                // Taken without a timestamp check, so a late packet from before a restart on this
                // port, which carries on the old sequence, must be told apart here.
                if retired_sequence.is_some_and(|(old, _)| distance(sequence, old) < distance(sequence, prev.sequence)) {
                    return Err("late pose from before the stream restarted");
                }
            } else {
                // A restart lands far nearer zero than the stream had got. A pose only a little
                // behind is late or reordered, and must not rewind the stream: a delayed camera
                // pose can be newer than everything since, which came from the neutral clock. The
                // same sequence again is a repeat, or a restart whose last start got no further.
                let restart = behind == 0
                    || behind > REPLAY_WINDOW
                    || (behind >= MIN_RESTART_STEP && sequence < behind / 2);
                if !restart {
                    return Err("stale or repeated pose sequence");
                }
                if timestamp_us <= prev.newest_timestamp_us {
                    return Err("pose stream restarted with an older timestamp");
                }
                if port != prev.port {
                    retired.push((prev.port, Instant::now()));
                } else {
                    retired_sequence = Some((prev.sequence, Instant::now()));
                }
            }
            newest_timestamp_us = newest_timestamp_us.max(prev.newest_timestamp_us);
        }
        session.stream = Some(StreamPosition { port, sequence, newest_timestamp_us, retired, retired_sequence });
        Ok(())
    }

    /// Call when a phone is refused at HELLO for its protocol version.
    pub fn note_version_mismatch(&self, theirs: u32, ours: u32) {
        if let Some(update) = Update::needed(theirs, ours) {
            *self.mismatch.lock().unwrap() = Some((update, Instant::now()));
        }
    }

    /// The newest connected phone's notice; with none connected, a recent protocol refusal.
    pub fn update_needed(&self) -> Option<Update> {
        if let Some(newest) = self.phones.lock().unwrap().values().rev().find(|s| s.ended.is_none()) {
            return newest.update;
        }
        self.mismatch.lock().unwrap()
            .filter(|(_, at)| at.elapsed() < MISMATCH_SHOWN)
            .map(|(update, _)| update)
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
        if let Some(session) = self.handle.phones.lock().unwrap().get_mut(&self.id) {
            session.update = update;
        }
    }
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        if let Some(session) = self.handle.phones.lock().unwrap().get_mut(&self.id) {
            session.ended = Some(Instant::now());
            session.update = None;
        }
        self.handle.sessions.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handle() -> Arc<ServerHandle> {
        ServerHandle::new(
            PosePipeline::new(crate::shm_writer::SharedMemoryWriter::for_test()),
            watch::channel(None).1,
            watch::channel(None).1,
            Arc::new(KnownGames::in_memory()),
            Arc::new(Mutex::new(OutputOwner::Ours)),
            String::new(),
            0,
            String::new(),
        )
    }

    #[test]
    fn poses_follow_the_sequence_across_ports_and_clocks() {
        let handle = handle();
        let peer = IpAddr::from([127, 0, 0, 1]);
        let first = SocketAddr::new(peer, 4120);
        let second = SocketAddr::new(peer, 4121);
        assert!(handle.accept_sequence(first, 1, 1).is_err(), "no session yet");
        let session = handle.phone_connected(peer);
        assert!(handle.accept_sequence(first, u32::MAX, 500).is_ok());
        assert!(handle.accept_sequence(first, 0, 600).is_ok(), "wraps");
        assert!(handle.accept_sequence(first, 108_000, 400).is_err(), "far ahead needs a newer timestamp");
        assert!(handle.accept_sequence(first, 108_000, 700).is_ok());
        // The neutral pose comes from another clock, so its timestamp may be lower.
        assert!(handle.accept_sequence(first, 108_001, 10).is_ok());
        // A new socket keeps the sequence going; the old port's late packets are behind it.
        assert!(handle.accept_sequence(second, 108_002, 800).is_ok());
        assert!(handle.accept_sequence(first, 108_000, 700).is_err());
        assert!(handle.accept_sequence(second, 108_002, 800).is_err(), "repeat");
        // A recreated streamer starts again at 0 with a newer timestamp.
        assert!(handle.accept_sequence(second, 1, 900).is_ok());
        assert!(handle.accept_sequence(second, 108_001, 10).is_err(), "old pose replayed");
        // Poses keep flowing while the control client reconnects.
        drop(session);
        assert!(handle.accept_sequence(second, 2, 1000).is_ok());
    }

    #[test]
    fn a_restart_on_a_new_port_is_taken_within_the_window() {
        let handle = handle();
        let peer = IpAddr::from([127, 0, 0, 1]);
        let old = SocketAddr::new(peer, 4120);
        let new = SocketAddr::new(peer, 4121);
        let _session = handle.phone_connected(peer);
        assert!(handle.accept_sequence(old, 5_000, 100).is_ok());
        // Recreated streamer: new socket, sequence from 0, later timestamp.
        assert!(handle.accept_sequence(new, 0, 200).is_ok());
        assert!(handle.accept_sequence(new, 1, 210).is_ok());
        // On the same port a step back with an older timestamp is still refused.
        assert!(handle.accept_sequence(new, 0, 205).is_err());
        // The old socket's late packet looks in step, but its port is retired.
        assert!(handle.accept_sequence(old, 5_001, 150).is_err());
        // So a neutral pose stamped from the other, lower clock still follows the new stream.
        assert!(handle.accept_sequence(new, 2, 50).is_ok());
        assert!(handle.accept_sequence(new, 3, 230).is_ok());
    }

    #[test]
    fn a_replayed_stream_start_cannot_take_the_stream() {
        let handle = handle();
        let peer = IpAddr::from([127, 0, 0, 1]);
        let [phone, attacker] = [4120, 4999].map(|port| SocketAddr::new(peer, port));
        let _session = handle.phone_connected(peer);
        assert!(handle.accept_sequence(phone, 5_000, 1_000).is_ok());
        // An old signed stream start, resent from another port: while poses flow, and while
        // tracking is paused, however long.
        assert!(handle.accept_sequence(attacker, 0, 50).is_err());
        assert!(handle.accept_sequence(attacker, 1, 60).is_err());
        assert!(handle.accept_sequence(phone, 5_001, 1_016).is_ok(), "the phone's port is not retired");
        // The last pose came from the neutral clock; a restart must still beat the camera clock.
        assert!(handle.accept_sequence(phone, 5_002, 10).is_ok());
        assert!(handle.accept_sequence(attacker, 900, 500).is_err());
    }

    #[test]
    fn a_restart_led_by_the_neutral_pose_waits_for_a_camera_pose() {
        let handle = handle();
        let peer = IpAddr::from([127, 0, 0, 1]);
        let [old, new] = [4120, 4121].map(|port| SocketAddr::new(peer, port));
        let _session = handle.phone_connected(peer);
        assert!(handle.accept_sequence(old, 5_000, 1_000).is_ok());
        assert!(handle.accept_sequence(new, 0, 50).is_err(), "cannot be told from a replay");
        assert!(handle.accept_sequence(new, 1, 1_100).is_ok());
        assert!(handle.accept_sequence(new, 2, 60).is_ok(), "then neutral poses follow the sequence");
        assert!(handle.accept_sequence(old, 5_001, 1_016).is_err());
    }

    #[test]
    fn a_restart_on_the_same_port_is_taken_with_a_newer_timestamp() {
        let handle = handle();
        let peer = IpAddr::from([127, 0, 0, 1]);
        let port = SocketAddr::new(peer, 4120);
        let _session = handle.phone_connected(peer);
        assert!(handle.accept_sequence(port, 6_000, 1_000).is_ok());
        assert!(handle.accept_sequence(port, 0, 2_000).is_ok(), "recreated streamer, same port");
        // The old stream's packets still in flight come in right after the restart.
        assert!(handle.accept_sequence(port, 6_001, 1_016).is_err());
        assert!(handle.accept_sequence(port, 1, 2_016).is_ok());
        assert!(handle.accept_sequence(port, 6_002, 1_032).is_err());
        assert!(handle.accept_sequence(port, 2, 40).is_ok(), "the new stream's neutral pose");
        assert!(handle.accept_sequence(port, 0, 2_000).is_err(), "repeat");
        assert!(handle.accept_sequence(port, 20_000, 990).is_err(), "far ahead and older");
    }

    #[test]
    fn reordered_poses_at_the_start_of_a_stream_keep_their_order() {
        let handle = handle();
        let peer = IpAddr::from([127, 0, 0, 1]);
        let port = SocketAddr::new(peer, 4120);
        let _session = handle.phone_connected(peer);
        // The neutral pose 2 overtakes the camera poses 0 and 1.
        assert!(handle.accept_sequence(port, 2, 10).is_ok());
        assert!(handle.accept_sequence(port, 0, 1_000).is_err());
        assert!(handle.accept_sequence(port, 1, 1_016).is_err());
        assert!(handle.accept_sequence(port, 3, 1_032).is_ok());
    }

    #[test]
    fn a_late_camera_pose_does_not_undo_a_neutral_pose() {
        let handle = handle();
        let peer = IpAddr::from([127, 0, 0, 1]);
        let port = SocketAddr::new(peer, 4120);
        let _session = handle.phone_connected(peer);
        assert!(handle.accept_sequence(port, 100, 1_000).is_ok());
        // 101, a camera pose, is overtaken by 102, the neutral pose from the slower clock.
        assert!(handle.accept_sequence(port, 102, 10).is_ok());
        assert!(handle.accept_sequence(port, 101, 1_016).is_err());
        assert!(handle.accept_sequence(port, 103, 20).is_ok());
    }

    #[test]
    fn back_to_back_restarts_keep_every_old_port_retired() {
        let handle = handle();
        let peer = IpAddr::from([127, 0, 0, 1]);
        let [a, b, c] = [4120, 4121, 4122].map(|port| SocketAddr::new(peer, port));
        let _session = handle.phone_connected(peer);
        assert!(handle.accept_sequence(a, 5_000, 100).is_ok());
        assert!(handle.accept_sequence(b, 0, 200).is_ok());
        assert!(handle.accept_sequence(c, 0, 300).is_ok());
        assert!(handle.accept_sequence(c, 1, 310).is_ok());
        assert!(handle.accept_sequence(a, 5_001, 150).is_err(), "A is still retired");
        assert!(handle.accept_sequence(b, 2, 250).is_err(), "B is retired too");
        assert!(handle.accept_sequence(c, 2, 50).is_ok(), "C's neutral pose from the lower clock");
    }

    #[test]
    fn a_live_session_wins_over_an_ended_one() {
        let handle = handle();
        let peer = IpAddr::from([127, 0, 0, 1]);
        let addr = SocketAddr::new(peer, 4120);
        let older = handle.phone_connected(peer);
        let newer = handle.phone_connected(peer);
        assert!(handle.accept_sequence(addr, 100, 100).is_ok());
        drop(newer);
        // The older connection is still authenticated and has its own stream position.
        assert!(handle.accept_sequence(addr, 50, 50).is_ok());
        drop(older);
    }

    #[test]
    fn the_session_that_ended_last_keeps_its_grace() {
        let handle = handle();
        let peer = IpAddr::from([127, 0, 0, 1]);
        let addr = SocketAddr::new(peer, 4120);
        let older = handle.phone_connected(peer);
        let newer = handle.phone_connected(peer);
        let newer_id = newer.id;
        drop(newer);
        // The newer connection closed 31 s ago; the older one only just now.
        handle.phones.lock().unwrap().get_mut(&newer_id).unwrap().ended =
            Some(Instant::now() - Duration::from_secs(31));
        drop(older);
        assert!(handle.accept_sequence(addr, 1, 1).is_ok());
    }

    #[test]
    fn the_stream_carries_on_in_the_session_that_ended_last() {
        let handle = handle();
        let peer = IpAddr::from([127, 0, 0, 1]);
        let addr = SocketAddr::new(peer, 4120);
        let older = handle.phone_connected(peer);
        let newer = handle.phone_connected(peer);
        assert!(handle.accept_sequence(addr, 5_000, 100).is_ok());
        drop(newer);
        // Both in grace; the older connection carries on and closes after the newer one.
        assert!(handle.accept_sequence(addr, 50, 50).is_ok());
        drop(older);
        assert!(handle.accept_sequence(addr, 51, 60).is_ok());
    }

    #[test]
    fn the_newest_phone_decides_the_notice() {
        let handle = handle();
        let peer = IpAddr::from([127, 0, 0, 1]);
        handle.note_version_mismatch(3, 2);
        assert_eq!(handle.update_needed(), Some(Update::Pc));
        let old = handle.phone_connected(peer);
        assert_eq!(handle.update_needed(), None, "a connection clears the refusal");
        old.set_update(Some(Update::Phone));
        let current = handle.phone_connected(peer);
        assert_eq!(handle.update_needed(), None, "the up-to-date phone is newer");
        drop(current);
        assert_eq!(handle.update_needed(), Some(Update::Phone));
        drop(old);
        assert_eq!(handle.update_needed(), None);
    }
}
