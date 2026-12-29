use super::{RelayAddress, RelayRoute, RemoteDial, TunnelAddress, TunnelSecret};
use nessa_protocol::relay::{read_frame, write_frame, RelayFrame};
use std::io::ErrorKind;
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

#[tokio::test]
async fn direct_stops_fallback() {
    let relay = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let tunnel = TcpListener::bind("127.0.0.1:0").unwrap();
    let remote = RemoteDial {
        route: RelayRoute {
            address: RelayAddress::try_from(relay.local_addr().unwrap().to_string()).unwrap(),
            key: [1; 32],
        },
        saved: Some(
            TunnelAddress::try_from(format!("http://{}", tunnel.local_addr().unwrap())).unwrap(),
        ),
        secret: Some(TunnelSecret::new([9; 32])),
        cloud_signed_in: true,
    };
    let active = Arc::new(());
    let attempt = Arc::downgrade(&active);
    let client = std::thread::spawn(move || remote.dial(Duration::from_secs(3), attempt));
    let (stream, _) = nessa_timer::clock::timeout(Duration::from_secs(3), relay.accept())
        .await
        .unwrap()
        .unwrap();
    let mut stream = stream.into_std().unwrap();
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    assert!(matches!(
        read_frame(&mut stream).unwrap(),
        RelayFrame::Connect { .. }
    ));
    drop(active);
    write_frame(&mut stream, &RelayFrame::NoAnswer).unwrap();
    assert_eq!(
        client.join().unwrap().unwrap_err().kind(),
        ErrorKind::ConnectionAborted
    );
    tunnel.set_nonblocking(true).unwrap();
    assert_eq!(tunnel.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
}
