//! State shared between the network tasks (tokio), the window (egui) and the tray thread.

use crate::output::OutputOwner;
use crate::pipeline::PosePipeline;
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
    pub output: Arc<Mutex<OutputOwner>>,
    pub local_ip: String,
    pub port: u16,
    pub pairing_url: String,
    commands: broadcast::Sender<PhoneCommand>,
    sessions: AtomicU32,
    connect_events: AtomicU64,
    last_phone: Mutex<Option<(IpAddr, Instant)>>,
}

impl ServerHandle {
    pub fn new(
        pipeline: Arc<PosePipeline>,
        telemetry: watch::Receiver<Option<TelemetrySharedData>>,
        output: Arc<Mutex<OutputOwner>>,
        local_ip: String,
        port: u16,
        pairing_url: String,
    ) -> Arc<Self> {
        Arc::new(Self {
            pipeline,
            telemetry,
            output,
            local_ip,
            port,
            pairing_url,
            commands: broadcast::channel(8).0,
            sessions: AtomicU32::new(0),
            connect_events: AtomicU64::new(0),
            last_phone: Mutex::new(None),
        })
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
