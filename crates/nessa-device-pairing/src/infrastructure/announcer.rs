use super::HostMachineName;
use crate::application::{
    Announced, AnnouncementUnavailable, LinkingAnnouncement, LinkingAnnouncer, MachineName,
};
use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};
use std::net::IpAddr;

pub const LINKING_SERVICE: &str = "_nessa-link._tcp.local.";
pub const GATEWAY_KEY: &str = "gw";

#[derive(Default)]
pub struct MulticastAnnouncer;

impl LinkingAnnouncer for MulticastAnnouncer {
    fn announce(
        &self,
        announcement: &LinkingAnnouncement,
    ) -> Result<Box<dyn Announced>, AnnouncementUnavailable> {
        let unavailable = |error: mdns_sd::Error| AnnouncementUnavailable(error.to_string());
        let name = HostMachineName
            .machine_name()
            .unwrap_or_else(|| "Nessa".to_owned());
        let host = format!("{}.local.", host_label(&announcement.gateway));
        let properties = [(GATEWAY_KEY, announcement.gateway.as_str())];
        let ip = announcement.address.ip();
        let port = announcement.address.port();
        let info = if ip.is_unspecified() {
            ServiceInfo::new(LINKING_SERVICE, &name, &host, (), port, &properties[..])
                .map(ServiceInfo::enable_addr_auto)
        } else {
            ServiceInfo::new(LINKING_SERVICE, &name, &host, ip, port, &properties[..])
        }
        .map_err(unavailable)?;
        let fullname = info.get_fullname().to_owned();
        let daemon = ServiceDaemon::new().map_err(unavailable)?;
        let started = served_interfaces(&daemon, ip).and_then(|()| daemon.register(info));
        if let Err(error) = started {
            let _ = daemon.shutdown();
            return Err(unavailable(error));
        }
        Ok(Box::new(Multicast {
            daemon: Some(daemon),
            fullname,
        }))
    }
}

fn served_interfaces(daemon: &ServiceDaemon, ip: IpAddr) -> Result<(), mdns_sd::Error> {
    daemon.disable_interface(vec![IfKind::LoopbackV4, IfKind::LoopbackV6])?;
    match ip {
        IpAddr::V4(any) if any.is_unspecified() => daemon.disable_interface(IfKind::IPv6),
        IpAddr::V6(any) if any.is_unspecified() => Ok(()),
        one => {
            daemon.disable_interface(IfKind::All)?;
            daemon.enable_interface(IfKind::Addr(one))
        }
    }
}

struct Multicast {
    daemon: Option<ServiceDaemon>,
    fullname: String,
}

impl Multicast {
    fn stop(&mut self) {
        if let Some(daemon) = self.daemon.take() {
            let _ = daemon.unregister(&self.fullname);
            let _ = daemon.shutdown();
        }
    }
}

impl Announced for Multicast {
    fn withdraw(mut self: Box<Self>) {
        self.stop();
    }
}

impl Drop for Multicast {
    fn drop(&mut self) {
        self.stop();
    }
}

fn host_label(gateway: &str) -> String {
    let id: String = gateway
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .take(16)
        .collect();
    if id.is_empty() {
        "nessa".to_owned()
    } else {
        format!("nessa-{id}")
    }
}

#[cfg(test)]
mod tests {
    use super::host_label;

    #[test]
    #[ignore = "needs multicast on a network interface"]
    fn an_announcement_is_found_by_a_browser_on_this_machine() {
        use super::{
            LinkingAnnouncement, LinkingAnnouncer as _, MulticastAnnouncer, GATEWAY_KEY,
            LINKING_SERVICE,
        };
        use mdns_sd::{ServiceDaemon, ServiceEvent};
        use std::time::{Duration, Instant};
        let announced = MulticastAnnouncer
            .announce(&LinkingAnnouncement {
                address: "0.0.0.0:47999".parse().unwrap(),
                gateway: "gateway-under-test".into(),
            })
            .unwrap();
        let browser = ServiceDaemon::new().unwrap();
        let events = browser.browse(LINKING_SERVICE).unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut resolved = None;
        while resolved.is_none() && Instant::now() < deadline {
            if let Ok(ServiceEvent::ServiceResolved(info)) =
                events.recv_timeout(Duration::from_millis(250))
            {
                if info.get_property_val_str(GATEWAY_KEY) == Some("gateway-under-test") {
                    resolved = Some((
                        info.get_port(),
                        info.get_property_val_str(GATEWAY_KEY).map(str::to_owned),
                    ));
                }
            }
        }
        announced.withdraw();
        let _ = browser.shutdown();
        assert_eq!(resolved, Some((47_999, Some("gateway-under-test".into()))));
    }

    #[test]
    fn the_host_label_is_the_gateways_own() {
        assert_eq!(
            host_label("GW_0123-4567:89abCDEF/xyz"),
            "nessa-gw0123456789abcd"
        );
        assert_eq!(host_label("..."), "nessa");
    }
}
