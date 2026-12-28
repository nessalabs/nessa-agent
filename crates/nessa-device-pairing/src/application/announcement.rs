use std::fmt;
use std::net::SocketAddr;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkingAnnouncement {
    pub address: SocketAddr,
    pub gateway: String,
}

#[derive(Debug)]
pub struct AnnouncementUnavailable(pub String);

impl fmt::Display for AnnouncementUnavailable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

pub trait LinkingAnnouncer: Send + Sync {
    fn announce(
        &self,
        announcement: &LinkingAnnouncement,
    ) -> Result<Box<dyn Announced>, AnnouncementUnavailable>;
}

pub trait Announced: Send + Sync {
    fn withdraw(self: Box<Self>);
}

pub trait MachineName: Send + Sync {
    fn machine_name(&self) -> Option<String>;
}
