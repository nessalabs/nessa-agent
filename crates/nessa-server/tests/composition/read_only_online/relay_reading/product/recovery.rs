use super::super::{forward_when, transport::Stream};
use super::{check, open, pair};
use nessa_device_client::{
    NativeCallError, NativeConnectionOutcome, NativeDeviceSession, NativeProductCallError,
    NativeProductCloseReason, NativeProductSession,
};
use nessa_timer::clock::os;
use socket2::{Domain, Socket, Type};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(35);
const RECOVERY_BUDGET: Duration = Duration::from_secs(3);

struct Tap {
    outgoing: Arc<AtomicUsize>,
    incoming: Arc<AtomicUsize>,
    enabled: Arc<AtomicBool>,
    cut: mpsc::Receiver<Stream>,
    worker: JoinHandle<()>,
}

impl Tap {
    fn start(listener: &TcpListener, target: SocketAddr) -> Self {
        Self::delayed(listener, target, Duration::ZERO)
    }

    fn delayed(listener: &TcpListener, target: SocketAddr, delay: Duration) -> Self {
        let listener = listener.try_clone().unwrap();
        let (send, cut) = mpsc::sync_channel(1);
        let outgoing = Arc::new(AtomicUsize::new(0));
        let incoming = Arc::new(AtomicUsize::new(0));
        let (up, down) = (outgoing.clone(), incoming.clone());
        let enabled = Arc::new(AtomicBool::new(true));
        let (out, incoming_enabled) = (enabled.clone(), enabled.clone());
        let worker = thread::spawn(move || {
            let deadline = os::now() + LIMIT;
            let phone = Stream::accept(&listener, deadline).unwrap();
            drop(listener);
            let server = Stream::connect(target, deadline).unwrap();
            send.send(phone.try_clone().unwrap()).unwrap();
            let reader = phone.try_clone().unwrap();
            let writer = server.try_clone().unwrap();
            let upload = thread::spawn(move || {
                forward_when(reader, writer, up, || out.load(Ordering::SeqCst))
            });
            let initial = Cell::new(delay);
            forward_when(server, phone, down, || {
                let wait = initial.take();
                if !wait.is_zero() {
                    thread::sleep(wait);
                }
                incoming_enabled.load(Ordering::SeqCst)
            });
            upload.join().unwrap();
        });
        Self {
            outgoing,
            incoming,
            enabled,
            cut,
            worker,
        }
    }

    fn counts(&self) -> (usize, usize) {
        (
            self.outgoing.load(Ordering::SeqCst),
            self.incoming.load(Ordering::SeqCst),
        )
    }

    fn reads(&self, product: &NativeProductSession, expected: &BTreeSet<String>, route: &str) {
        let before = self.counts();
        check(product, expected);
        let after = self.counts();
        assert!(
            after.0 > before.0 && after.1 > before.1,
            "{route} traffic missing"
        );
        eprintln!(
            "PASS {route} catalogue reads, outgoing chunks={} incoming chunks={}",
            after.0 - before.0,
            after.1 - before.1
        );
    }
}

struct Closed {
    address: SocketAddr,
    held: Option<Socket>,
}

fn stop_listening(listener: TcpListener) -> Closed {
    let address = listener.local_addr().unwrap();
    drop(listener);
    let held = cfg!(windows).then(|| {
        let held = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
        held.bind(&address.into()).unwrap();
        held
    });
    Closed { address, held }
}

fn listen_again(closed: Closed) -> TcpListener {
    match closed.held {
        Some(held) => {
            held.listen(16).unwrap();
            held.into()
        }
        None => TcpListener::bind(closed.address).unwrap(),
    }
}

fn await_reconnect(
    native: NativeDeviceSession,
    product: Arc<NativeProductSession>,
) -> Option<NativeProductCloseReason> {
    let deadline = os::now() + LIMIT;
    let failure = loop {
        assert!(os::now() < deadline, "no reconnect signal");
        if let Err(NativeProductCallError::Product { failure }) = product.events(250) {
            break failure;
        }
    };
    assert_eq!(failure.outcome(), Some(NativeConnectionOutcome::Retryable));
    let NativeProductCallError::Product { failure: child } = product.close().unwrap_err();
    assert_eq!(child.kind(), failure.kind());
    let NativeCallError::Session { failure: parent } = native.close().unwrap_err() else {
        panic!("missing parent session failure");
    };
    assert_eq!(parent.product().unwrap().kind(), failure.kind());
    failure.close_reason()
}

#[test]
fn paired_product_route_recovery() {
    recover(Outage::Cut);
}

#[test]
fn paired_product_route_recovery_invalid_tls() {
    recover(Outage::InvalidRestoration);
}

#[test]
fn paired_product_route_recovery_silent_loss() {
    recover(Outage::Silent);
}

#[test]
fn paired_product_route_recovery_path_change() {
    recover(Outage::PathChange);
}

#[test]
fn paired_product_route_recovery_stalled_tls() {
    recover(Outage::StalledTls);
}

#[test]
fn paired_product_route_recovery_slow_probe() {
    recover(Outage::SlowProbe);
}

#[derive(Debug)]
enum Outage {
    Cut,
    Silent,
    StalledTls,
    SlowProbe,
    PathChange,
    InvalidRestoration,
}

fn recover(outage: Outage) {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("gateway");
    let client = directory.path().join("client");
    let (_gateway, setup, pin, relay) = pair(&root, &client);
    let gateway = std::fs::read_to_string(root.join("native-address"))
        .unwrap()
        .parse()
        .unwrap();
    let expected = BTreeSet::from([setup.conversation, setup.empty]);
    let local = TcpListener::bind("127.0.0.1:0").unwrap();
    let direct = local.local_addr().unwrap();
    let remote = TcpListener::bind("127.0.0.1:0").unwrap();
    let remote_address = remote.local_addr().unwrap().to_string();
    let dial = || {
        let native = open(&client, Some(direct.to_string()), None, true);
        native.remember_relay(remote_address.clone()).unwrap();
        assert_eq!(
            native.local_enrollment().unwrap().unwrap().gateway_pin(),
            pin
        );
        let product = native.open_product("mobile".into()).unwrap();
        assert_eq!(
            product.wait_ready().unwrap().credential_id(),
            setup.credential
        );
        (native, product)
    };

    let first = Tap::start(&local, gateway);
    let through_relay = Tap::start(&remote, relay.as_str().parse().unwrap());
    let (native, product) = dial();
    first.reads(&product, &expected, "direct");
    assert_eq!(through_relay.counts(), (0, 0));
    if matches!(outage, Outage::PathChange) {
        let before = first.counts();
        product.network_changed();
        let until = os::now() + Duration::from_millis(550);
        while first.counts().0 <= before.0 || first.counts().1 <= before.1 {
            assert!(
                os::now() < until,
                "path hint did not prompt a live heartbeat"
            );
            thread::sleep(Duration::from_millis(5));
        }
        first.reads(&product, &expected, "healthy direct after path hint");
    }
    let closed = stop_listening(local);
    let lost = os::now();
    if matches!(
        outage,
        Outage::Silent | Outage::PathChange | Outage::StalledTls
    ) {
        let before = first.counts();
        first.enabled.store(false, Ordering::SeqCst);
        if matches!(outage, Outage::PathChange) {
            product.network_changed();
        }
        assert_eq!(
            await_reconnect(native, product),
            Some(NativeProductCloseReason::TransportInterrupted)
        );
        assert!(
            first.counts().0 > before.0,
            "client never tested the silent path"
        );
    } else {
        first
            .cut
            .recv_timeout(LIMIT)
            .unwrap()
            .shutdown(Shutdown::Both)
            .unwrap();
        assert_eq!(await_reconnect(native, product), None);
    }
    let detected = os::now();
    first.worker.join().unwrap();
    let (stalled, closed) = match outage {
        Outage::StalledTls => (Some(listen_again(closed)), None),
        _ => (None, Some(closed)),
    };

    let (native, product) = dial();
    through_relay.reads(&product, &expected, "relay after direct loss");
    let relay_read = os::now();
    assert!(
        relay_read.duration_since(lost) < RECOVERY_BUDGET,
        "{outage:?} took {:?} through both relay reads",
        relay_read.duration_since(lost)
    );
    let restored = if let Some(listener) = stalled {
        let mut socket = Stream::accept(&listener, os::now() + LIMIT).unwrap();
        let mut hello = [0; 5];
        socket.read_exact(&mut hello).unwrap();
        assert_eq!(hello[0], 22);
        listener
    } else {
        listen_again(closed.unwrap())
    };
    if matches!(outage, Outage::InvalidRestoration) {
        let mut invalid = Stream::accept(&restored, os::now() + LIMIT).unwrap();
        invalid.read_exact(&mut [0; 5]).unwrap();
        invalid.write_all(b"invalid TLS").unwrap();
        drop(invalid);
        through_relay.reads(&product, &expected, "relay after failed TLS probe");
    }
    if matches!(outage, Outage::SlowProbe) {
        for _ in 0..2 {
            let slow = Tap::delayed(&restored, gateway, Duration::from_millis(650));
            product.network_changed();
            slow.worker.join().unwrap();
            let (up, down) = (
                slow.outgoing.load(Ordering::SeqCst),
                slow.incoming.load(Ordering::SeqCst),
            );
            assert!(up > 0 && down > 0, "slow probe sent {up}, received {down}");
            through_relay.reads(&product, &expected, "relay after slow direct check");
        }
    }
    let available = os::now();
    let probe = Tap::start(&restored, gateway);
    if matches!(outage, Outage::PathChange | Outage::SlowProbe) {
        product.network_changed();
    }
    probe.worker.join().unwrap();
    assert!(probe.incoming.load(Ordering::SeqCst) > 0 && probe.outgoing.load(Ordering::SeqCst) > 0);
    assert_eq!(
        await_reconnect(native, product),
        Some(NativeProductCloseReason::TransportInterrupted)
    );
    let promoted = os::now();
    through_relay.worker.join().unwrap();

    let last = Tap::start(&restored, gateway);
    let (native, product) = dial();
    last.reads(&product, &expected, "direct after pinned probe");
    let direct_read = os::now();
    if matches!(outage, Outage::PathChange) {
        assert!(
            direct_read.duration_since(available) < RECOVERY_BUDGET,
            "path hint did not bypass direct backoff"
        );
    }
    eprintln!("recovery_ms {outage:?} loss_to_close={} loss_to_reads={} restored_to_reads={} close_to_direct_reads={}",
        detected.duration_since(lost).as_millis(), relay_read.duration_since(lost).as_millis(),
        direct_read.duration_since(available).as_millis(), direct_read.duration_since(promoted).as_millis());
    remote.set_nonblocking(true).unwrap();
    assert_eq!(remote.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
    product.close().unwrap();
    native.close().unwrap();
    last.worker.join().unwrap();
}
