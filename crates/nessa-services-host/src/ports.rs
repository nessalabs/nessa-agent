use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    time::Duration,
};

use async_trait::async_trait;
use nessa_services::{application::Ports, domain::Port};
use nessa_timer::clock;
use tokio::net::TcpStream;

const ANSWERS_WITHIN: Duration = Duration::from_millis(500);

pub struct LoopbackPorts;

async fn connects(ip: IpAddr, port: Port) -> bool {
    let connected = clock::timeout(ANSWERS_WITHIN, TcpStream::connect((ip, port.number()))).await;
    matches!(connected, Ok(Ok(_)))
}

#[async_trait]
impl Ports for LoopbackPorts {
    async fn answers(&self, port: Port) -> bool {
        let (four, six) = tokio::join!(
            connects(Ipv4Addr::LOCALHOST.into(), port),
            connects(Ipv6Addr::LOCALHOST.into(), port)
        );
        four || six
    }
}
