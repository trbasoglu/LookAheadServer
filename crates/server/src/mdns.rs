use mdns_sd::{ServiceDaemon, ServiceInfo};
use std::collections::HashMap;

pub struct MdnsBroadcaster {
    daemon: ServiceDaemon,
}

impl MdnsBroadcaster {
    pub fn new() -> anyhow::Result<Self> {
        let daemon = ServiceDaemon::new()?;
        Ok(Self { daemon })
    }

    pub fn register(&self, host_name: &str, ip: &str, port: u16) -> anyhow::Result<()> {
        let service_type = "_lookahead._tcp.local.";
        let instance_name = format!("{}-LookAhead", host_name);
        let host_ipv4 = ip;
        let mut properties = HashMap::new();
        properties.insert("version".to_string(), "1.0".to_string());
        properties.insert("app".to_string(), "LookAhead".to_string());

        let service_info = ServiceInfo::new(
            service_type,
            &instance_name,
            &format!("{}.local.", host_name),
            host_ipv4,
            port,
            properties,
        )?;

        self.daemon.register(service_info)?;
        tracing::info!("mDNS service registered as {}", instance_name);
        Ok(())
    }

    pub fn unregister(&self) {
        let _ = self.daemon.shutdown();
    }
}
