use mdns_sd::{ServiceDaemon, ServiceInfo};
use std::collections::HashMap;
use std::sync::Mutex;

const SERVICE_TYPE: &str = "_lookahead._tcp.local.";

pub struct MdnsBroadcaster {
    daemon: ServiceDaemon,
    /// The service last registered, so a new address replaces it instead of adding a second one.
    registered: Mutex<Option<String>>,
}

impl MdnsBroadcaster {
    pub fn new() -> anyhow::Result<Self> {
        let daemon = ServiceDaemon::new()?;
        Ok(Self { daemon, registered: Mutex::new(None) })
    }

    /// Announces this PC at `ip`, replacing an earlier announcement. `id` is the pairing key's
    /// fingerprint, by which a paired phone recognises this PC at a new address.
    pub fn register(&self, host_name: &str, ip: &str, port: u16, id: &str) -> anyhow::Result<()> {
        let instance_name = format!("{}-LookAhead", host_name);
        let mut properties = HashMap::new();
        properties.insert("version".to_string(), "1.0".to_string());
        properties.insert("app".to_string(), "LookAhead".to_string());
        properties.insert("id".to_string(), id.to_string());

        let service_info = ServiceInfo::new(
            SERVICE_TYPE,
            &instance_name,
            &format!("{}.local.", host_name),
            ip,
            port,
            properties,
        )?;

        let mut registered = self.registered.lock().unwrap();
        if let Some(previous) = registered.take() {
            let _ = self.daemon.unregister(&previous);
        }
        let fullname = service_info.get_fullname().to_string();
        self.daemon.register(service_info)?;
        *registered = Some(fullname);
        tracing::info!("mDNS service registered as {} at {}", instance_name, ip);
        Ok(())
    }

    pub fn unregister(&self) {
        let _ = self.daemon.shutdown();
    }
}
