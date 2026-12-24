use crate::remote_gateways::application::RemotePorts;
use std::net::{Ipv4Addr, TcpListener};

pub struct LoopbackPorts;

impl RemotePorts for LoopbackPorts {
    fn free(&self, taken: &[u16]) -> Option<u16> {
        (0..8).find_map(|_| {
            let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
                .ok()?
                .local_addr()
                .ok()?
                .port();
            (!taken.contains(&port)).then_some(port)
        })
    }
}
