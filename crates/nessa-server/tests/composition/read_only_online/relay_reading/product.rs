#[path = "product/recovery.rs"]
mod recovery;
use super::super::{
    fixtures::{Gateway, Setup},
    native_catalogue::check,
};
use super::{tampering_relay, transport::Stream, wait_registered, Tamper};
use nessa_device_client::{
    NativeCallError, NativeDeviceSession, NativeEnrollmentPhase, NativeProductCallError,
    NativeProductFailureKind,
};
use nessa_protocol::relay::RelayAddress;
use nessa_protocol::tunnel::TUNNEL_PATH;
use nessa_timer::clock::os;
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::time::Duration;

fn verify(native: NativeDeviceSession, setup: &Setup, pin: &[u8], instance: &str) {
    let saved = native.local_enrollment().unwrap().unwrap();
    assert_eq!(saved.gateway_pin(), pin);
    assert_eq!(saved.device_key(), setup.claimed_device_key);
    assert_eq!(saved.issued().unwrap().credential(), setup.credential);
    let product = native.open_product(instance.into()).unwrap();
    let ready = product.wait_ready().unwrap();
    assert_eq!(ready.credential_id(), setup.credential);
    check(
        &product,
        &BTreeSet::from([setup.conversation.clone(), setup.empty.clone()]),
    );
    product.close().unwrap();
    native.close().unwrap();
    eprintln!("PASS {instance} pinned TLS, issued credential, sessions.list and sessions.listAll");
}

fn open(
    client: &Path,
    address: Option<String>,
    tunnel: Option<String>,
    signed_in: bool,
) -> NativeDeviceSession {
    NativeDeviceSession::open(
        client.to_str().unwrap().into(),
        "phone".into(),
        address,
        tunnel,
        signed_in,
    )
    .unwrap()
}

fn pair(root: &Path, client: &Path) -> (Gateway, Setup, [u8; 44], RelayAddress) {
    nessa_local_storage::create_directory(client).unwrap();
    nessa_local_storage::create_directory_beneath(client, Path::new("phone")).unwrap();
    let mut gateway = Gateway::start_pairing(root);
    eprintln!(
        "gateway + relay pid={} client pid={}",
        gateway.pid(),
        std::process::id()
    );
    let address = std::fs::read_to_string(root.join("native-address")).unwrap();
    let direct = open(client, Some(address), None, false);
    let invitation = root.join("invitation");
    let code = std::fs::read_to_string(&invitation).unwrap();
    std::fs::remove_file(invitation).unwrap();
    let claim = direct.enroll(code).unwrap();
    assert_eq!(claim.phase(), NativeEnrollmentPhase::Claimed);
    let pending = direct.local_enrollment().unwrap().unwrap();
    assert!(pending.issued().is_none());
    let pin: [u8; 44] = pending.gateway_pin().try_into().unwrap();
    gateway.approve_claim();
    let active = direct.status().unwrap().receipt().unwrap();
    assert!(active.same_intent(claim));
    assert_eq!(active.phase(), NativeEnrollmentPhase::Active);
    let setup: Setup =
        serde_json::from_slice(&std::fs::read(root.join("setup.json")).unwrap()).unwrap();
    assert_eq!(active.receiver().as_ref(), Some(&setup.receiver));
    assert_eq!(active.credential().as_ref(), Some(&setup.credential));
    eprintln!("PASS direct pairing claimed, approved and active");
    verify(direct, &setup, &pin, "direct");

    let relay =
        RelayAddress::try_from(std::fs::read_to_string(root.join("relay-address")).unwrap())
            .unwrap();
    wait_registered(&relay, &pin);
    (gateway, setup, pin, relay)
}

#[test]
fn paired_product_over_real_relay() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("gateway");
    let client = directory.path().join("client");
    let (_gateway, setup, pin, relay) = pair(&root, &client);
    let tunnel = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", tunnel.local_addr().unwrap());
    let signed_in = open(&client, None, Some(origin.clone()), true);
    signed_in.remember_relay(relay.as_str().into()).unwrap();
    verify(signed_in, &setup, &pin, "relay-first");
    tunnel.set_nonblocking(true).unwrap();
    assert_eq!(tunnel.accept().unwrap_err().kind(), ErrorKind::WouldBlock);

    let unavailable = std::thread::spawn(move || {
        let mut socket = Stream::accept(&tunnel, os::now() + Duration::from_secs(10)).unwrap();
        let mut lines = BufReader::new((&mut socket).take(8192)).lines();
        assert_eq!(
            lines.next().unwrap().unwrap(),
            format!("GET {TUNNEL_PATH} HTTP/1.1")
        );
        let mut upgrade = false;
        loop {
            let line = lines.next().unwrap().unwrap();
            if line.is_empty() {
                break;
            }
            upgrade |= line.eq_ignore_ascii_case("Upgrade: websocket");
        }
        assert!(upgrade);
        socket
            .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n")
            .unwrap();
    });
    let signed_out = open(&client, None, Some(origin), false);
    signed_out.remember_relay(relay.as_str().into()).unwrap();
    verify(signed_out, &setup, &pin, "tunnel-to-relay");
    unavailable.join().unwrap();

    let (altered, proxy) = tampering_relay(relay, Tamper::Alter);
    let refused = open(&client, None, None, true);
    refused.remember_relay(altered.as_str().into()).unwrap();
    let product = refused.open_product("corrupted-handshake".into()).unwrap();
    let expected = NativeProductFailureKind::NativeHandshake;
    let NativeProductCallError::Product { failure } =
        product.wait_ready().err().expect("TLS must fail");
    assert_eq!(failure.kind(), expected);
    assert!(proxy.join().unwrap());
    assert_eq!(product.failure().unwrap().kind(), expected);
    assert!(product.ready().is_none());
    let NativeProductCallError::Product { failure } = product.close().unwrap_err();
    assert_eq!(failure.kind(), expected);
    let NativeCallError::Session { failure } = refused.close().unwrap_err() else {
        panic!("expected the session to retain the handshake failure");
    };
    assert_eq!(failure.product().unwrap().kind(), expected);
    eprintln!("PASS corrupted TLS handshake refused before product ready");
}
