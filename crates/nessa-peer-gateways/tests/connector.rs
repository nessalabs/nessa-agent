use super::*;
use nessa_protocol::relay::wire::read_frame;
use nessa_protocol::relay::{RelayFrame, RelayRefusal, DIRECT_HEAD_START};
use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;

const KEY: GatewayKey = [5; 32];

fn direct_stream() -> (TcpStream, std::net::TcpListener) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    (stream, listener)
}

async fn scripted_relay(
    answer: RelayFrame,
    after: &'static [u8],
) -> (RelayAddress, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = RelayAddress::try_from(listener.local_addr().unwrap().to_string()).unwrap();
    let serving = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        assert!(matches!(
            read_frame(&mut stream).await.unwrap(),
            RelayFrame::Connect { key } if key == KEY
        ));
        let mut bytes = answer.encode();
        bytes.extend_from_slice(after);
        stream.write_all(&bytes).await.unwrap();
        let _ = tokio::io::AsyncReadExt::read(&mut stream, &mut [0; 1]).await;
    });
    (address, serving)
}

#[tokio::test]
async fn no_relay_is_the_direct_connect_alone() {
    let (stream, _listener) = direct_stream();
    let local = stream.local_addr().unwrap();
    let used = raced(
        async { Ok(stream) },
        None::<PeerConnectFuture>,
        tokio::time::sleep(DIRECT_HEAD_START),
        &Mutex::new(None),
    )
    .await
    .unwrap();
    assert_eq!(used.local_addr().unwrap(), local);
}

#[tokio::test]
async fn a_direct_connect_first_never_dials_the_relay() {
    let relay = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    relay.set_nonblocking(true).unwrap();
    let address = RelayAddress::try_from(relay.local_addr().unwrap().to_string()).unwrap();
    let (stream, _listener) = direct_stream();
    let local = stream.local_addr().unwrap();
    let used = raced(
        async { Ok(stream) },
        Some(TcpPeerConnector.relay(&address, KEY)),
        tokio::time::sleep(DIRECT_HEAD_START),
        &Mutex::new(None),
    )
    .await
    .unwrap();
    assert_eq!(used.local_addr().unwrap(), local);
    assert_eq!(
        relay.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock,
        "the relay was never dialed"
    );
}

#[tokio::test]
async fn a_refused_direct_connect_reads_through_the_relay_at_once() {
    let (address, serving) = scripted_relay(RelayFrame::Joined, b"tls").await;
    let started = Instant::now();
    let mut joined = raced(
        async { Err(io::ErrorKind::ConnectionRefused.into()) },
        Some(TcpPeerConnector.relay(&address, KEY)),
        tokio::time::sleep(DIRECT_HEAD_START),
        &Mutex::new(None),
    )
    .await
    .unwrap();
    assert!(
        started.elapsed() < DIRECT_HEAD_START,
        "no head start waited"
    );
    let mut first = [0; 3];
    joined.read_exact(&mut first).unwrap();
    assert_eq!(&first, b"tls");
    drop(joined);
    serving.await.unwrap();
}

#[tokio::test]
async fn a_direct_connect_still_waiting_after_the_head_start_is_raced_by_the_relay() {
    let (address, serving) = scripted_relay(RelayFrame::Joined, b"tls").await;
    let mut joined = raced(
        std::future::pending(),
        Some(TcpPeerConnector.relay(&address, KEY)),
        tokio::time::sleep(DIRECT_HEAD_START),
        &Mutex::new(None),
    )
    .await
    .unwrap();
    let mut first = [0; 3];
    joined.read_exact(&mut first).unwrap();
    assert_eq!(&first, b"tls");
    drop(joined);
    serving.await.unwrap();
}

#[tokio::test]
async fn a_relay_that_refuses_first_leaves_a_slow_direct_connect_to_connect() {
    let (address, serving) = scripted_relay(RelayFrame::Offline, b"").await;
    let (stream, _listener) = direct_stream();
    let local = stream.local_addr().unwrap();
    let slow = async {
        tokio::time::sleep(DIRECT_HEAD_START + Duration::from_millis(500)).await;
        Ok(stream)
    };
    let used = raced(
        slow,
        Some(TcpPeerConnector.relay(&address, KEY)),
        tokio::time::sleep(DIRECT_HEAD_START),
        &Mutex::new(None),
    )
    .await
    .unwrap();
    assert_eq!(used.local_addr().unwrap(), local);
    serving.await.unwrap();
}

#[tokio::test]
async fn both_failing_is_the_relays_refusal() {
    for answer in [RelayFrame::Offline, RelayFrame::NoAnswer] {
        let (address, serving) = scripted_relay(answer.clone(), b"").await;
        let refused = raced(
            async { Err(io::ErrorKind::TimedOut.into()) },
            Some(TcpPeerConnector.relay(&address, KEY)),
            tokio::time::sleep(DIRECT_HEAD_START),
            &Mutex::new(None),
        )
        .await
        .unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::ConnectionRefused);
        assert_eq!(
            RelayRefusal::carried(&refused),
            RelayRefusal::of(answer),
            "the poller tells away from unreachable by it"
        );
        serving.await.unwrap();
    }
}

#[tokio::test]
async fn a_relay_answering_a_gateways_frame_is_invalid() {
    let (address, serving) = scripted_relay(RelayFrame::Registered, b"").await;
    let refused = raced(
        async { Err(io::ErrorKind::ConnectionRefused.into()) },
        Some(TcpPeerConnector.relay(&address, KEY)),
        tokio::time::sleep(DIRECT_HEAD_START),
        &Mutex::new(None),
    )
    .await
    .unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::InvalidData);
    serving.await.unwrap();
}

#[tokio::test]
async fn a_relay_refusal_outlives_a_direct_connect_dropped_at_the_callers_deadline() {
    let (address, serving) = scripted_relay(RelayFrame::Offline, b"").await;
    let refused = Mutex::new(None);
    let dropped = tokio::time::timeout(
        DIRECT_HEAD_START + Duration::from_millis(500),
        raced(
            std::future::pending(),
            Some(TcpPeerConnector.relay(&address, KEY)),
            tokio::time::sleep(DIRECT_HEAD_START),
            &refused,
        ),
    )
    .await;
    assert!(dropped.is_err(), "the direct connect still waits");
    let refused = refused.into_inner().unwrap().unwrap();
    assert_eq!(refused.kind(), io::ErrorKind::ConnectionRefused);
    serving.await.unwrap();
}

#[test]
fn public_only_policy_rejects_private_imds_loopback_and_mapped_addresses() {
    let policy = PeerAddressPolicy::public_only();
    for blocked in [
        "127.0.0.1",
        "169.254.169.254",
        "10.0.0.1",
        "172.16.0.1",
        "192.168.1.1",
        "100.64.0.1",
        "0.0.0.0",
        "::1",
        "fe80::1",
        "fc00::1",
        "fd12:3456::1",
        "::ffff:169.254.169.254",
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
    ] {
        let ip: IpAddr = blocked.parse().unwrap();
        assert!(!policy.allows(ip), "{blocked} must be rejected");
    }
    for allowed in [
        "93.184.216.34",
        "192.0.1.1",
        "2606:2800:220:1:248:1893:25c8:1946",
    ] {
        let ip: IpAddr = allowed.parse().unwrap();
        assert!(policy.allows(ip), "{allowed} must be allowed");
    }
    assert!(!policy.allows("192.0.0.1".parse().unwrap()));
    assert!(!policy.allows("192.0.2.1".parse().unwrap()));
}

#[test]
fn enrolled_peers_policy_allows_lan_and_tailscale_while_blocking_imds_and_special_ranges() {
    let policy = PeerAddressPolicy::enrolled_peers();
    for allowed in [
        "10.0.0.5",
        "172.16.4.2",
        "192.168.1.42",
        "100.64.0.10",
        "100.127.255.254",
        "fc00::1",
        "fd12:3456::1",
        "::ffff:10.0.0.5",
        "93.184.216.34",
        "192.0.1.1",
    ] {
        let ip: IpAddr = allowed.parse().unwrap();
        assert!(
            policy.allows(ip),
            "{allowed} must be allowed for enrolled peers"
        );
    }
    for loopback in ["127.0.0.1", "::1"] {
        let ip: IpAddr = loopback.parse().unwrap();
        assert!(
            policy.allows(ip),
            "{loopback} must be allowed for enrolled peers"
        );
    }
    for blocked in [
        "169.254.169.254",
        "::ffff:169.254.169.254",
        "fe80::1",
        "0.0.0.0",
        "::",
        "224.0.0.1",
        "255.255.255.255",
        "ff02::1",
    ] {
        let ip: IpAddr = blocked.parse().unwrap();
        assert!(!policy.allows(ip), "{blocked} must be rejected");
    }
}

#[test]
fn explicit_peer_subnet_policy_allows_only_configured_subnet() {
    let subnet = IpSubnet::new("10.20.0.0".parse().unwrap(), 16).unwrap();
    let policy = PeerAddressPolicy::with_allowed_subnets(vec![subnet]);
    assert!(policy.allows("10.20.1.5".parse().unwrap()));
    assert!(policy.allows("::ffff:10.20.1.5".parse().unwrap()));
    assert!(!policy.allows("10.21.1.5".parse().unwrap()));
    assert!(!policy.allows("169.254.169.254".parse().unwrap()));
    assert!(!policy.allows("127.0.0.1".parse().unwrap()));
}

#[test]
fn ipv4_mapped_ipv6_subnet_normalizes_prefix_and_rejects_short_prefixes() {
    assert!(IpSubnet::new("::ffff:10.0.0.0".parse().unwrap(), 95).is_none());
    let subnet = IpSubnet::new("::ffff:10.0.0.0".parse().unwrap(), 104).unwrap();
    assert!(subnet.contains("10.1.2.3".parse().unwrap()));
    assert!(subnet.contains("::ffff:10.255.255.254".parse().unwrap()));
    assert!(!subnet.contains("11.0.0.1".parse().unwrap()));
    assert!(!subnet.contains("::ffff:11.0.0.1".parse().unwrap()));
}

#[tokio::test]
async fn public_only_connector_refuses_loopback_direct_and_relay_dials() {
    let connector = PolicyTcpPeerConnector::public_only();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let direct_err = connector.connect(addr).await.unwrap_err();
    assert_eq!(direct_err.kind(), io::ErrorKind::PermissionDenied);

    let relay_addr = RelayAddress::try_from(addr.to_string()).unwrap();
    let relay_err = connector.relay(&relay_addr, KEY).await.unwrap_err();
    assert_eq!(relay_err.kind(), io::ErrorKind::PermissionDenied);
}
