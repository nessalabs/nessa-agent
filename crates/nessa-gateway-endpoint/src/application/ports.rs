use crate::domain::{GatewayEndpoint, GatewayEndpointAdvertisement};
use std::io;

pub trait EndpointPublication: Send + Sync {
    fn publish(&self, advertisement: &GatewayEndpointAdvertisement) -> io::Result<()>;
}

pub trait EndpointDiscovery: Send + Sync {
    fn discover(&self) -> io::Result<Option<GatewayEndpoint>>;
}
