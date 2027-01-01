use crate::domain::{GatewayEndpoint, GatewayEndpointAdvertisement};
use std::{error::Error, fmt, io};

pub trait EndpointPublication: Send + Sync {
    fn publish(&self, advertisement: &GatewayEndpointAdvertisement) -> io::Result<()>;
}

pub trait EndpointDiscovery: Send + Sync {
    fn discover(&self) -> io::Result<Option<GatewayEndpoint>>;
}

#[derive(Debug)]
struct EndpointUnanswered(io::Error);

impl fmt::Display for EndpointUnanswered {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(out)
    }
}

impl Error for EndpointUnanswered {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.0)
    }
}

pub fn unanswered(error: io::Error) -> io::Error {
    io::Error::new(error.kind(), EndpointUnanswered(error))
}

pub fn is_unanswered(error: &io::Error) -> bool {
    error
        .get_ref()
        .is_some_and(|cause| cause.is::<EndpointUnanswered>())
}
