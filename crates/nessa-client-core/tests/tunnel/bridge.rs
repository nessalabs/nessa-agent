use super::{bridge, dial, loopback_pair, websocket_config};
use nessa_protocol::tunnel::{TunnelAddress, TunnelSecret};
use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};
use tokio::net::TcpListener;

async fn edge(serve: fn(TcpStream)) -> TunnelAddress {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            tokio::spawn(async move {
                let websocket =
                    tokio_tungstenite::accept_async_with_config(stream, Some(websocket_config()))
                        .await
                        .unwrap();
                let (ours, theirs) = loopback_pair(Duration::from_secs(5)).await.unwrap();
                std::thread::spawn(move || serve(theirs));
                bridge(websocket, ours).await;
            });
        }
    });
    TunnelAddress::try_from(format!("http://127.0.0.1:{port}")).unwrap()
}

struct HeldSecret([u8; 32]);

impl nessa_auth_pairing::application::pairing::ClientPendingStore for HeldSecret {
    fn load_pending(
        &self,
    ) -> Result<
        Option<nessa_auth_pairing::application::pairing::PendingEnrollment>,
        nessa_auth_pairing::application::pairing::PrivateStateError,
    > {
        Ok(None)
    }
    fn load_credential(
        &self,
    ) -> Result<
        Option<nessa_auth_pairing::application::pairing::DeviceCredential>,
        nessa_auth_pairing::application::pairing::PrivateStateError,
    > {
        Ok(None)
    }
    fn save_credential(
        &self,
        _: &nessa_auth_ports::domain::CredentialId,
        _: &nessa_auth_ports::domain::ResourceId,
        _: nessa_auth_pairing::domain::pairing::PublicIntent,
    ) -> Result<(), nessa_auth_pairing::application::pairing::PrivateStateError> {
        Ok(())
    }
    fn end_enrollment(
        &self,
        _: nessa_auth_pairing::domain::pairing::PublicIntent,
    ) -> Result<(), nessa_auth_pairing::application::pairing::PrivateStateError> {
        Ok(())
    }
    fn save_pending(
        &self,
        _: &nessa_auth_pairing::application::pairing::PrivateKeyMaterial,
        _: &[u8; 44],
        _: nessa_auth_pairing::domain::pairing::PublicIntent,
        _: Option<nessa_auth_pairing::domain::pairing::PublicIntent>,
    ) -> Result<(), nessa_auth_pairing::application::pairing::PrivateStateError> {
        Ok(())
    }
    fn load_tunnel_secret(
        &self,
    ) -> Result<Option<[u8; 32]>, nessa_auth_pairing::application::pairing::PrivateStateError> {
        Ok(Some(self.0))
    }
}

fn echo(mut socket: TcpStream) {
    let mut buffer = [0u8; 4096];
    loop {
        match socket.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(count) => {
                if socket.write_all(&buffer[..count]).is_err() {
                    return;
                }
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn bytes_cross_a_tunnel_both_ways_unchanged() {
    let address = edge(echo).await;
    let secret = TunnelSecret::new([1; 32]);
    let mut socket =
        tokio::task::spawn_blocking(move || dial(&address, &secret, Duration::from_secs(5)))
            .await
            .unwrap()
            .unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let sent: Vec<u8> = (0..100_000u32).map(|index| (index % 251) as u8).collect();
    let mut received = vec![0u8; sent.len()];
    let writer = {
        let mut socket = socket.try_clone().unwrap();
        let sent = sent.clone();
        std::thread::spawn(move || socket.write_all(&sent).unwrap())
    };
    tokio::task::spawn_blocking(move || {
        socket.read_exact(&mut received).unwrap();
        received
    })
    .await
    .map(|received| assert_eq!(received, sent))
    .unwrap();
    writer.join().unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_far_end_closing_closes_the_reader() {
    let address = edge(drop).await;
    let read = tokio::task::spawn_blocking(move || {
        let secret = TunnelSecret::new([1; 32]);
        let mut socket = dial(&address, &secret, Duration::from_secs(5))?;
        socket.set_read_timeout(Some(Duration::from_secs(5)))?;
        socket.read(&mut [0u8; 16])
    })
    .await
    .unwrap();
    assert_eq!(
        read.unwrap(),
        0,
        "the gateway's close reaches the reader as end of stream"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tunnel_that_does_not_answer_is_refused_within_its_budget() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let address = TunnelAddress::try_from(format!("http://127.0.0.1:{port}")).unwrap();
    let started = std::time::Instant::now();
    let secret = TunnelSecret::new([1; 32]);
    let dialed =
        tokio::task::spawn_blocking(move || dial(&address, &secret, Duration::from_millis(300)))
            .await;
    assert!(dialed.unwrap().is_err());
    assert!(started.elapsed() < Duration::from_secs(3));
    drop(listener);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_product_connection_falls_back_on_the_gateways_tunnel() {
    use crate::product::{LocalProductConnector, ProductConnector};
    let tunnel = edge(echo).await;
    let direct = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let alone = tokio::task::spawn_blocking(move || {
        LocalProductConnector::default()
            .connect(Some(direct), Duration::from_secs(5))
            .err()
            .map(|error| error.kind())
    })
    .await
    .unwrap();
    assert_eq!(alone, Some(std::io::ErrorKind::ConnectionRefused));
    let echoed = tokio::task::spawn_blocking(move || {
        let mut connected = LocalProductConnector::reaching(
            Some(tunnel),
            Some(std::sync::Arc::new(HeldSecret([3; 32]))),
            std::sync::Arc::new(std::sync::Mutex::new(None)),
        )
        .connect(Some(direct), Duration::from_secs(5))
        .unwrap();
        connected
            .stream
            .write_timeout(Duration::from_secs(5))
            .unwrap();
        connected
            .stream
            .read_timeout(Duration::from_secs(5))
            .unwrap();
        connected.stream.write_all(b"native hello").unwrap();
        let mut received = [0u8; 12];
        connected.stream.read_exact(&mut received).unwrap();
        connected.interrupt.interrupt();
        received
    })
    .await
    .unwrap();
    assert_eq!(&echoed, b"native hello");
}

struct Paired {
    pin: [u8; 44],
    secret: [u8; 32],
}

impl nessa_auth_pairing::application::pairing::ClientPendingStore for Paired {
    fn load_pending(
        &self,
    ) -> Result<
        Option<nessa_auth_pairing::application::pairing::PendingEnrollment>,
        nessa_auth_pairing::application::pairing::PrivateStateError,
    > {
        Ok(None)
    }
    fn load_credential(
        &self,
    ) -> Result<
        Option<nessa_auth_pairing::application::pairing::DeviceCredential>,
        nessa_auth_pairing::application::pairing::PrivateStateError,
    > {
        use nessa_auth_pairing::{
            application::pairing::{DeviceCredential, PendingEnrollment, PrivateKeyMaterial},
            domain::pairing::{
                AttemptId, ConsentClass, ConsentIntentId, InvitationId, PublicIntent,
            },
        };
        use nessa_auth_ports::domain::{CredentialId, ResourceId};
        let intent = PublicIntent::new(
            InvitationId::new([1; InvitationId::LENGTH]),
            AttemptId::new([2; AttemptId::LENGTH]),
            ConsentIntentId::new([3; ConsentIntentId::LENGTH]),
            1,
            9,
            ConsentClass::DeviceRead,
        )
        .unwrap();
        let pending = PendingEnrollment::new(
            PrivateKeyMaterial::new(zeroize::Zeroizing::new([5; 32])),
            self.pin,
            intent,
        );
        Ok(Some(DeviceCredential::new(
            pending,
            CredentialId::new("device-1").unwrap(),
            ResourceId::new("receiver-1").unwrap(),
        )))
    }
    fn save_credential(
        &self,
        _: &nessa_auth_ports::domain::CredentialId,
        _: &nessa_auth_ports::domain::ResourceId,
        _: nessa_auth_pairing::domain::pairing::PublicIntent,
    ) -> Result<(), nessa_auth_pairing::application::pairing::PrivateStateError> {
        Ok(())
    }
    fn end_enrollment(
        &self,
        _: nessa_auth_pairing::domain::pairing::PublicIntent,
    ) -> Result<(), nessa_auth_pairing::application::pairing::PrivateStateError> {
        Ok(())
    }
    fn save_pending(
        &self,
        _: &nessa_auth_pairing::application::pairing::PrivateKeyMaterial,
        _: &[u8; 44],
        _: nessa_auth_pairing::domain::pairing::PublicIntent,
        _: Option<nessa_auth_pairing::domain::pairing::PublicIntent>,
    ) -> Result<(), nessa_auth_pairing::application::pairing::PrivateStateError> {
        Ok(())
    }
    fn load_tunnel_secret(
        &self,
    ) -> Result<Option<[u8; 32]>, nessa_auth_pairing::application::pairing::PrivateStateError> {
        Ok(Some(self.secret))
    }
}

fn scripted_relay(
    origin: nessa_protocol::relay::PublishedOrigin,
) -> nessa_protocol::relay::RelayAddress {
    scripted_relay_seen(origin).0
}

fn scripted_relay_seen(
    origin: nessa_protocol::relay::PublishedOrigin,
) -> (
    nessa_protocol::relay::RelayAddress,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
) {
    use nessa_protocol::relay::{read_frame, write_frame, RelayFrame};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let connects = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = connects.clone();
    std::thread::spawn(move || {
        for _ in 0..4 {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            match read_frame(&mut stream) {
                Ok(RelayFrame::Connect { .. }) => {
                    counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    continue;
                }
                Ok(_) => {}
                Err(_) => continue,
            }
            if write_frame(&mut stream, &RelayFrame::Challenge { nonce: [3; 32] }).is_err() {
                continue;
            }
            if read_frame(&mut stream).is_err() {
                continue;
            }
            let _ = write_frame(
                &mut stream,
                &RelayFrame::Located {
                    origin: Box::new(origin),
                },
            );
        }
    });
    (
        nessa_protocol::relay::RelayAddress::try_from(format!("127.0.0.1:{port}")).unwrap(),
        connects,
    )
}

fn gateway() -> nessa_auth_pairing::adapters::pairing::NativeIdentity {
    use nessa_auth_pairing::{
        adapters::pairing::NativeIdentity, application::pairing::PrivateKeyMaterial,
    };
    NativeIdentity::restore(PrivateKeyMaterial::new(zeroize::Zeroizing::new([4; 32]))).unwrap()
}

fn hung_lan() -> (socket2::Socket, std::net::SocketAddr, Vec<TcpStream>) {
    let socket = socket2::Socket::new(
        socket2::Domain::IPV4,
        socket2::Type::STREAM,
        Some(socket2::Protocol::TCP),
    )
    .unwrap();
    socket
        .bind(&std::net::SocketAddr::from(([127, 0, 0, 1], 0)).into())
        .unwrap();
    socket.listen(1).unwrap();
    let address = socket.local_addr().unwrap().as_socket().unwrap();
    let mut held = Vec::new();
    for _ in 0..8 {
        match TcpStream::connect_timeout(&address, Duration::from_millis(50)) {
            Ok(stream) => held.push(stream),
            Err(_) => break,
        }
    }
    let started = std::time::Instant::now();
    let extra = TcpStream::connect_timeout(&address, Duration::from_millis(200));
    assert!(
        extra.is_err(),
        "the lan dial did not hang; {} connections were held",
        held.len()
    );
    assert!(started.elapsed() >= Duration::from_millis(150));
    (socket, address, held)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_relay_that_names_an_attackers_origin_is_never_sent_the_secret() {
    use crate::product::{LocalProductConnector, ProductConnector};
    use nessa_protocol::relay::PublishedOrigin;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    let hits = Arc::new(AtomicUsize::new(0));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let counted = hits.clone();
    std::thread::spawn(move || {
        listener.set_nonblocking(true).unwrap();
        let until = std::time::Instant::now() + Duration::from_secs(2);
        while std::time::Instant::now() < until {
            match listener.accept() {
                Ok(_) => {
                    counted.fetch_add(1, Ordering::SeqCst);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => return,
            }
        }
    });
    let origin = format!("http://127.0.0.1:{port}");
    let forged = PublishedOrigin::signed(&[0; 64], &origin).unwrap();
    let (relay, connects) = scripted_relay_seen(forged);
    let identity = gateway();
    let store = Arc::new(Paired {
        pin: identity.public_spki(),
        secret: [9; 32],
    });
    let direct = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let connected = tokio::task::spawn_blocking(move || {
        LocalProductConnector::reaching(None, Some(store), Arc::new(Mutex::new(Some(relay))))
            .connect(Some(direct), Duration::from_secs(2))
    })
    .await
    .unwrap();
    assert!(connected.is_err(), "a forged origin was dialed");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        hits.load(Ordering::SeqCst),
        0,
        "the attacker's origin was dialed"
    );
    assert_eq!(
        connects.load(Ordering::SeqCst),
        0,
        "a forged origin fell back to joining over the relay"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hung_lan_dial_and_a_stale_address_still_connect_in_time() {
    use crate::product::{LocalProductConnector, ProductConnector};
    use nessa_protocol::relay::PublishedOrigin;
    use std::sync::{Arc, Mutex};

    let live = edge(echo).await;
    let identity = gateway();
    let signature = identity
        .sign_tunnel_origin(live.as_str().as_bytes())
        .unwrap();
    let signed = PublishedOrigin::signed(&signature, live.as_str()).unwrap();
    let relay = scripted_relay(signed);
    let stale_port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let stale = TunnelAddress::try_from(format!("http://127.0.0.1:{stale_port}")).unwrap();
    let (hung, lan, held) = tokio::task::spawn_blocking(hung_lan).await.unwrap();
    let store = Arc::new(Paired {
        pin: identity.public_spki(),
        secret: [7; 32],
    });
    let started = std::time::Instant::now();
    let connected = tokio::task::spawn_blocking(move || {
        LocalProductConnector::reaching(Some(stale), Some(store), Arc::new(Mutex::new(Some(relay))))
            .connect(Some(lan), Duration::from_secs(5))
    })
    .await
    .unwrap();
    let elapsed = started.elapsed();
    let mut connected = connected.expect("the published origin was not reached in time");
    assert!(
        elapsed < Duration::from_secs(3),
        "recovery waited out the hung dial: {elapsed:?}"
    );
    connected
        .stream
        .write_timeout(Duration::from_secs(2))
        .unwrap();
    connected
        .stream
        .read_timeout(Duration::from_secs(2))
        .unwrap();
    connected.stream.write_all(b"ping").unwrap();
    let mut received = [0; 4];
    connected.stream.read_exact(&mut received).unwrap();
    assert_eq!(&received, b"ping");
    drop(connected);
    drop(hung);
    drop(held);
}

struct PairedOptionalSecret {
    pin: [u8; 44],
    secret: Option<[u8; 32]>,
}

impl nessa_auth_pairing::application::pairing::ClientPendingStore for PairedOptionalSecret {
    fn load_pending(
        &self,
    ) -> Result<
        Option<nessa_auth_pairing::application::pairing::PendingEnrollment>,
        nessa_auth_pairing::application::pairing::PrivateStateError,
    > {
        Ok(None)
    }
    fn load_credential(
        &self,
    ) -> Result<
        Option<nessa_auth_pairing::application::pairing::DeviceCredential>,
        nessa_auth_pairing::application::pairing::PrivateStateError,
    > {
        Paired {
            pin: self.pin,
            secret: [0; 32],
        }
        .load_credential()
    }
    fn save_credential(
        &self,
        _: &nessa_auth_ports::domain::CredentialId,
        _: &nessa_auth_ports::domain::ResourceId,
        _: nessa_auth_pairing::domain::pairing::PublicIntent,
    ) -> Result<(), nessa_auth_pairing::application::pairing::PrivateStateError> {
        Ok(())
    }
    fn end_enrollment(
        &self,
        _: nessa_auth_pairing::domain::pairing::PublicIntent,
    ) -> Result<(), nessa_auth_pairing::application::pairing::PrivateStateError> {
        Ok(())
    }
    fn save_pending(
        &self,
        _: &nessa_auth_pairing::application::pairing::PrivateKeyMaterial,
        _: &[u8; 44],
        _: nessa_auth_pairing::domain::pairing::PublicIntent,
        _: Option<nessa_auth_pairing::domain::pairing::PublicIntent>,
    ) -> Result<(), nessa_auth_pairing::application::pairing::PrivateStateError> {
        Ok(())
    }
    fn load_tunnel_secret(
        &self,
    ) -> Result<Option<[u8; 32]>, nessa_auth_pairing::application::pairing::PrivateStateError> {
        Ok(self.secret)
    }
}

fn relay_without_tunnel(
    expected_key: nessa_protocol::relay::GatewayKey,
    serve: fn(TcpStream),
) -> nessa_protocol::relay::RelayAddress {
    relay_answering(
        expected_key,
        || nessa_protocol::relay::RelayFrame::Located {
            origin: Box::new(nessa_protocol::relay::PublishedOrigin::clear()),
        },
        Lookup::AfterSeal,
        Some(serve),
    )
}

#[derive(Clone, Copy, Debug)]
enum Lookup {
    BeforeChallenge,
    AfterSeal,
}

fn relay_answering(
    expected_key: nessa_protocol::relay::GatewayKey,
    lookup: fn() -> nessa_protocol::relay::RelayFrame,
    when: Lookup,
    serve: Option<fn(TcpStream)>,
) -> nessa_protocol::relay::RelayAddress {
    use nessa_protocol::relay::{read_frame, write_frame, RelayFrame};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for _ in 0..8 {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            std::thread::spawn(move || match read_frame(&mut stream) {
                Ok(RelayFrame::Lookup { key }) if key == expected_key => {
                    if matches!(when, Lookup::BeforeChallenge) {
                        let _ = write_frame(&mut stream, &lookup());
                        return;
                    }
                    if write_frame(&mut stream, &RelayFrame::Challenge { nonce: [3; 32] }).is_err()
                    {
                        return;
                    }
                    if !matches!(read_frame(&mut stream), Ok(RelayFrame::Seal { .. })) {
                        return;
                    }
                    let _ = write_frame(&mut stream, &lookup());
                }
                Ok(RelayFrame::Connect { key }) if key == expected_key => match serve {
                    Some(serve) => {
                        if write_frame(&mut stream, &RelayFrame::Joined).is_ok() {
                            serve(stream);
                        }
                    }
                    None => {
                        let _ = write_frame(&mut stream, &RelayFrame::Offline);
                    }
                },
                _ => {
                    let _ = write_frame(&mut stream, &RelayFrame::Offline);
                }
            });
        }
    });
    nessa_protocol::relay::RelayAddress::try_from(format!("127.0.0.1:{port}")).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_product_connection_falls_back_to_connect_over_the_relay_without_a_tunnel() {
    use crate::product::{LocalProductConnector, ProductConnector};
    use std::sync::{Arc, Mutex};

    let identity = gateway();
    let relay = relay_without_tunnel(identity.public_key(), echo);
    let direct = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();

    for secret in [Some([9; 32]), None] {
        let store = Arc::new(PairedOptionalSecret {
            pin: identity.public_spki(),
            secret,
        });
        let relay = relay.clone();
        let echoed = tokio::task::spawn_blocking(move || {
            let mut connected = LocalProductConnector::reaching(
                None,
                Some(store),
                Arc::new(Mutex::new(Some(relay))),
            )
            .connect(Some(direct), Duration::from_secs(5))
            .expect("relay Connect{K} fallback did not join");
            connected
                .stream
                .write_timeout(Duration::from_secs(2))
                .unwrap();
            connected
                .stream
                .read_timeout(Duration::from_secs(2))
                .unwrap();
            connected.stream.write_all(b"relay direct").unwrap();
            let mut received = [0u8; 12];
            connected.stream.read_exact(&mut received).unwrap();
            connected.interrupt.interrupt();
            received
        })
        .await
        .unwrap();
        assert_eq!(&echoed, b"relay direct");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_unsigned_lookup_answer_falls_back_to_connect_over_the_relay() {
    use crate::product::{LocalProductConnector, ProductConnector};
    use nessa_protocol::relay::{RelayFrame, RelayRefusal};
    use std::sync::{Arc, Mutex};

    type Row = (
        fn() -> RelayFrame,
        Lookup,
        Option<fn(TcpStream)>,
        Option<[u8; 32]>,
        Option<RelayRefusal>,
    );
    let rows: [Row; 7] = [
        (
            || RelayFrame::Unlisted,
            Lookup::AfterSeal,
            Some(echo),
            Some([9; 32]),
            None,
        ),
        (
            || RelayFrame::Unlisted,
            Lookup::BeforeChallenge,
            Some(echo),
            Some([9; 32]),
            None,
        ),
        (
            || RelayFrame::Offline,
            Lookup::AfterSeal,
            None,
            Some([9; 32]),
            Some(RelayRefusal::Offline),
        ),
        (
            || RelayFrame::Offline,
            Lookup::BeforeChallenge,
            None,
            Some([9; 32]),
            Some(RelayRefusal::Offline),
        ),
        (
            || RelayFrame::Unlisted,
            Lookup::AfterSeal,
            None,
            Some([9; 32]),
            Some(RelayRefusal::Offline),
        ),
        (
            || RelayFrame::Unlisted,
            Lookup::BeforeChallenge,
            None,
            Some([9; 32]),
            Some(RelayRefusal::Offline),
        ),
        (
            || RelayFrame::Offline,
            Lookup::AfterSeal,
            None,
            None,
            Some(RelayRefusal::Offline),
        ),
    ];
    let identity = gateway();
    let direct = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    for (lookup, when, serve, secret, refused) in rows {
        let relay = relay_answering(identity.public_key(), lookup, when, serve);
        let store = Arc::new(PairedOptionalSecret {
            pin: identity.public_spki(),
            secret,
        });
        let answer = tokio::task::spawn_blocking(move || {
            LocalProductConnector::reaching(None, Some(store), Arc::new(Mutex::new(Some(relay))))
                .connect(Some(direct), Duration::from_secs(5))
                .map(|mut connected| {
                    connected
                        .stream
                        .write_timeout(Duration::from_secs(2))
                        .unwrap();
                    connected
                        .stream
                        .read_timeout(Duration::from_secs(2))
                        .unwrap();
                    connected.stream.write_all(b"unlisted").unwrap();
                    let mut received = [0u8; 8];
                    connected.stream.read_exact(&mut received).unwrap();
                    connected.interrupt.interrupt();
                    received
                })
        })
        .await
        .unwrap();
        match refused {
            None => assert_eq!(&answer.unwrap(), b"unlisted"),
            Some(reason) => assert_eq!(RelayRefusal::carried(&answer.err().unwrap()), Some(reason)),
        }
    }
}

mod product_routes {
    use super::{echo, edge, gateway, Paired};
    use crate::product::{LocalProductConnector, ProductConnector};
    use nessa_protocol::relay::{
        read_frame, write_frame, PublishedOrigin, RelayAddress, RelayFrame,
    };
    use nessa_protocol::tunnel::TunnelAddress;
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    fn listener() -> TcpListener {
        TcpListener::bind("127.0.0.1:0").unwrap()
    }

    fn connect(
        relay: &TcpListener,
        saved: Option<TunnelAddress>,
        signed_in: bool,
        direct: Option<SocketAddr>,
    ) -> std::thread::JoinHandle<u8> {
        let address = RelayAddress::try_from(relay.local_addr().unwrap().to_string()).unwrap();
        let store = Arc::new(Paired {
            pin: gateway().public_spki(),
            secret: [9; 32],
        });
        std::thread::spawn(move || {
            let mut product = LocalProductConnector::reaching(
                saved,
                Some(store),
                Arc::new(Mutex::new(Some(address))),
            )
            .with_cloud_sign_in(signed_in)
            .connect(direct, Duration::from_secs(3))
            .unwrap();
            product.stream.read_timeout(Duration::from_secs(2)).unwrap();
            product.stream.write_all(b"T").unwrap();
            let mut byte = [0];
            product.stream.read_exact(&mut byte).unwrap();
            byte[0]
        })
    }

    fn accept(listener: &TcpListener) -> TcpStream {
        listener.set_nonblocking(true).unwrap();
        let start = std::time::Instant::now();
        loop {
            if let Ok((stream, _)) = listener.accept() {
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                return stream;
            }
            assert!(start.elapsed() < Duration::from_secs(4));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn untouched(listener: &TcpListener) {
        listener.set_nonblocking(true).unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }

    fn origin(listener: &TcpListener) -> TunnelAddress {
        TunnelAddress::try_from(format!("http://{}", listener.local_addr().unwrap())).unwrap()
    }

    fn join(relay: &TcpListener, reply: RelayFrame) {
        let mut stream = accept(relay);
        assert!(
            matches!(read_frame(&mut stream).unwrap(), RelayFrame::Connect { key } if key == gateway().public_key())
        );
        write_frame(&mut stream, &reply).unwrap();
        if matches!(reply, RelayFrame::Joined) {
            stream.write_all(b"R").unwrap();
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
        }
    }

    #[test]
    fn direct_wins() {
        for signed_in in [false, true] {
            let (direct, relay, tunnel) = (listener(), listener(), listener());
            let client = connect(
                &relay,
                Some(origin(&tunnel)),
                signed_in,
                Some(direct.local_addr().unwrap()),
            );
            let mut stream = accept(&direct);
            stream.write_all(b"D").unwrap();
            assert_eq!(client.join().unwrap(), b'D');
            untouched(&relay);
            untouched(&tunnel);
        }
    }

    #[test]
    fn signed_in_relay() {
        let (relay, tunnel) = (listener(), listener());
        let client = connect(&relay, Some(origin(&tunnel)), true, None);
        join(&relay, RelayFrame::Joined);
        assert_eq!(client.join().unwrap(), b'R');
        untouched(&tunnel);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn signed_out_tunnel() {
        let relay = listener();
        let client = connect(&relay, Some(edge(echo).await), false, None);
        assert_eq!(client.join().unwrap(), b'T');
        untouched(&relay);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn relay_unavailable() {
        let relay = listener();
        let client = connect(&relay, Some(edge(echo).await), true, None);
        join(&relay, RelayFrame::NoAnswer);
        assert_eq!(client.join().unwrap(), b'T');
        untouched(&relay);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn slow_relay() {
        let relay = listener();
        let client = connect(&relay, Some(edge(echo).await), true, None);
        let mut stream = accept(&relay);
        assert!(matches!(
            read_frame(&mut stream).unwrap(),
            RelayFrame::Connect { .. }
        ));
        let header = RelayFrame::Joined.encode();
        for byte in &header[..3] {
            if stream.write_all(&[*byte]).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(850));
        }
        assert_eq!(client.join().unwrap(), b'T');
    }

    fn published_failure(silent: bool) {
        let (relay, tunnel) = (listener(), listener());
        let published = origin(&tunnel);
        let client = connect(&relay, None, false, None);
        let mut lookup = accept(&relay);
        assert!(matches!(
            read_frame(&mut lookup).unwrap(),
            RelayFrame::Lookup { .. }
        ));
        write_frame(&mut lookup, &RelayFrame::Challenge { nonce: [3; 32] }).unwrap();
        assert!(matches!(
            read_frame(&mut lookup).unwrap(),
            RelayFrame::Seal { .. }
        ));
        let signature = gateway()
            .sign_tunnel_origin(published.as_str().as_bytes())
            .unwrap();
        let origin = Box::new(PublishedOrigin::signed(&signature, published.as_str()).unwrap());
        write_frame(&mut lookup, &RelayFrame::Located { origin }).unwrap();
        let held = accept(&tunnel);
        let _held = silent.then_some(held);
        join(&relay, RelayFrame::Joined);
        assert_eq!(client.join().unwrap(), b'R');
    }

    #[test]
    fn unreachable_origin() {
        published_failure(false);
    }

    #[test]
    fn silent_origin() {
        published_failure(true);
    }
}

#[path = "two_process.rs"]
mod two_process;
