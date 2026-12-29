use super::{gateway, PairedOptionalSecret};
use crate::product::{LocalProductConnector, ProductConnector};
use nessa_protocol::relay::{
    read_frame, tunnel_lookup_mac, write_frame, PublishedOrigin, RelayAddress, RelayFrame,
    RelayRefusal,
};
use nessa_protocol::tunnel::{TunnelAddress, TunnelSecret, TUNNEL_PATH, TUNNEL_SECRET_HEADER};
use nessa_timer::clock::os;
use socket2::{Domain, Socket, Type};
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::{self, Child, Command};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tungstenite::handshake::server::{Callback, ErrorResponse, Request, Response};
use tungstenite::Message;

const CLIENT: &str = "NESSA_ROUTE_TEST_PORTS";
const SECRET: [u8; 32] = [9; 32];
const BUDGET: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Step {
    Direct,
    Join,
    RefuseJoin,
    StallJoin,
    Tunnel,
    DropTunnel,
    StallTunnel,
    Lookup,
    Forged,
    FreshTunnel,
}

#[derive(Clone, Copy)]
enum Setup {
    Both,
    NoRelay,
    NoSecret,
    Discover,
}

use Setup::*;
use Step::*;

struct Case {
    name: &'static str,
    signed_in: bool,
    setup: Setup,
    steps: &'static [Step],
}

fn case(name: &'static str, signed_in: bool, setup: Setup, steps: &'static [Step]) -> Case {
    Case {
        name,
        signed_in,
        setup,
        steps,
    }
}

fn cases() -> Vec<Case> {
    vec![
        case("signed in at home", true, Both, &[Direct]),
        case("signed out at home", false, Both, &[Direct]),
        case("signed in away", true, Both, &[Join]),
        case("signed out away", false, Both, &[Tunnel]),
        case("relay unavailable", true, Both, &[RefuseJoin, Tunnel]),
        case("relay silent", true, Both, &[StallJoin, Tunnel]),
        case("tunnel closed", false, Both, &[DropTunnel, Lookup, Join]),
        case("tunnel silent", false, Both, &[StallTunnel, Lookup, Join]),
        case(
            "address changed",
            false,
            Both,
            &[DropTunnel, Lookup, FreshTunnel],
        ),
        case(
            "published tunnel closed",
            false,
            Discover,
            &[Lookup, DropTunnel, Join],
        ),
        case("forged address", false, Discover, &[Forged]),
        case("no relay", true, NoRelay, &[Tunnel]),
        case("no tunnel secret", false, NoSecret, &[Join]),
        case(
            "both unavailable",
            false,
            Both,
            &[DropTunnel, Lookup, RefuseJoin],
        ),
    ]
}

fn local(port: u16) -> SocketAddr {
    ([127, 0, 0, 1], port).into()
}

fn origin(port: u16) -> TunnelAddress {
    TunnelAddress::try_from(format!("http://{}", local(port))).unwrap()
}

fn client(case: &Case, [direct, relay, tunnel, _]: [u16; 4]) {
    let store = Arc::new(PairedOptionalSecret {
        pin: gateway().public_spki(),
        secret: (!matches!(case.setup, NoSecret)).then_some(SECRET),
    });
    let relay = (!matches!(case.setup, NoRelay))
        .then(|| RelayAddress::try_from(local(relay).to_string()).unwrap());
    let saved = (!matches!(case.setup, Discover)).then(|| origin(tunnel));
    let started = os::now();
    let result = LocalProductConnector::reaching(saved, Some(store), Arc::new(Mutex::new(relay)))
        .with_cloud_sign_in(case.signed_in)
        .connect(Some(local(direct)), BUDGET);
    let elapsed = os::now().duration_since(started);
    eprintln!(
        "{} dial finished after {} ms",
        case.name,
        elapsed.as_millis()
    );
    assert!(
        elapsed < BUDGET + Duration::from_millis(500),
        "{}",
        case.name
    );
    if matches!(case.steps.first(), Some(StallJoin | StallTunnel)) {
        assert!(
            elapsed + Duration::from_millis(20) >= BUDGET / 2,
            "{} skipped the preferred route's wait",
            case.name
        );
    }
    let expected = match case.steps.last().unwrap() {
        Direct => b"direct".as_slice(),
        Join => b"relay",
        Tunnel | FreshTunnel => b"tunnel",
        Forged => {
            assert_eq!(result.err().unwrap().kind(), ErrorKind::InvalidData);
            return;
        }
        RefuseJoin => {
            assert_eq!(
                RelayRefusal::carried(&result.err().unwrap()),
                Some(RelayRefusal::NoAnswer)
            );
            return;
        }
        _ => unreachable!(),
    };
    let mut stream = result.expect(case.name).stream;
    stream.read_timeout(BUDGET).unwrap();
    stream.write_timeout(BUDGET).unwrap();
    stream.write_all(b"ping").unwrap();
    let mut reply = vec![0; expected.len()];
    stream.read_exact(&mut reply).unwrap();
    assert_eq!(reply, expected, "{}", case.name);
}

fn answer(mut stream: TcpStream, route: &[u8]) {
    let mut request = [0; 4];
    stream.read_exact(&mut request).unwrap();
    assert_eq!(&request, b"ping");
    stream.write_all(route).unwrap();
}

struct CheckUpgrade;

impl Callback for CheckUpgrade {
    fn on_request(self, request: &Request, response: Response) -> Result<Response, ErrorResponse> {
        assert_eq!(request.uri().path(), TUNNEL_PATH);
        assert_eq!(
            request.headers()[TUNNEL_SECRET_HEADER],
            TunnelSecret::new(SECRET).encode()
        );
        Ok(response)
    }
}

fn websocket(stream: TcpStream) {
    let mut ws = tungstenite::accept_hdr(stream, CheckUpgrade).unwrap();
    let mut request = Vec::new();
    while request.len() < 4 {
        let Message::Binary(bytes) = ws.read().unwrap() else {
            panic!("expected binary message")
        };
        request.extend_from_slice(&bytes);
    }
    assert_eq!(request, b"ping");
    ws.send(Message::binary(b"tunnel".to_vec())).unwrap();
}

fn relay(mut stream: TcpStream, step: Step, published: TunnelAddress) {
    let identity = gateway();
    let key = identity.public_key();
    if matches!(step, Join | RefuseJoin) {
        assert_eq!(
            read_frame(&mut stream).unwrap(),
            RelayFrame::Connect { key }
        );
        if step == Join {
            write_frame(&mut stream, &RelayFrame::Joined).unwrap();
            answer(stream, b"relay");
        } else {
            write_frame(&mut stream, &RelayFrame::NoAnswer).unwrap();
        }
        return;
    }
    assert_eq!(read_frame(&mut stream).unwrap(), RelayFrame::Lookup { key });
    let nonce = [3; 32];
    write_frame(&mut stream, &RelayFrame::Challenge { nonce }).unwrap();
    let mac = tunnel_lookup_mac(&SECRET, &key, &nonce);
    assert_eq!(read_frame(&mut stream).unwrap(), RelayFrame::Seal { mac });
    let mut signature = identity
        .sign_tunnel_origin(published.as_str().as_bytes())
        .unwrap();
    if step == Forged {
        signature[0] ^= 1;
    }
    let origin = Box::new(PublishedOrigin::signed(&signature, published.as_str()).unwrap());
    write_frame(&mut stream, &RelayFrame::Located { origin }).unwrap();
}

struct Host {
    listeners: [TcpListener; 4],
    unavailable: Socket,
}

impl Host {
    fn new() -> Self {
        let unavailable = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
        unavailable.bind(&local(0).into()).unwrap();
        let listeners = std::array::from_fn(|_| {
            let listener = TcpListener::bind(local(0)).unwrap();
            listener.set_nonblocking(true).unwrap();
            listener
        });
        Self {
            listeners,
            unavailable,
        }
    }

    fn ports(&self, case: &Case) -> [u16; 4] {
        let mut ports = self
            .listeners
            .each_ref()
            .map(|l| l.local_addr().unwrap().port());
        if case.steps[0] != Direct {
            ports[0] = self
                .unavailable
                .local_addr()
                .unwrap()
                .as_socket()
                .unwrap()
                .port();
        }
        ports
    }

    fn next(&self) -> Option<(usize, TcpStream)> {
        let mut ready = self
            .listeners
            .iter()
            .enumerate()
            .filter_map(|(index, listener)| match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false).unwrap();
                    stream.set_read_timeout(Some(BUDGET)).unwrap();
                    stream.set_write_timeout(Some(BUDGET)).unwrap();
                    Some((index, stream))
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => None,
                Err(error) => panic!("{error}"),
            });
        let first = ready.next();
        assert!(
            ready.next().is_none(),
            "multiple endpoints contacted before the first answered"
        );
        first
    }

    fn serve(&self, case: &Case) {
        let deadline = os::now() + BUDGET + Duration::from_secs(2);
        let [_, _, saved, fresh] = self.ports(case);
        let published = if case.steps.contains(&FreshTunnel) {
            fresh
        } else {
            saved
        };
        let mut held = None;
        for &step in case.steps {
            let (port, stream) = loop {
                if let Some(next) = self.next() {
                    break next;
                }
                assert!(os::now() < deadline, "{} timed out at {step:?}", case.name);
                os::sleep(Duration::from_millis(2));
            };
            match (port, step) {
                (0, Direct) => answer(stream, b"direct"),
                (1, Join | RefuseJoin | Lookup | Forged) => relay(stream, step, origin(published)),
                (2, Tunnel) | (3, FreshTunnel) => websocket(stream),
                (2, DropTunnel) => drop(stream),
                (1, StallJoin) => {
                    let mut stream = stream;
                    assert_eq!(
                        read_frame(&mut stream).unwrap(),
                        RelayFrame::Connect {
                            key: gateway().public_key()
                        }
                    );
                    held = Some(stream);
                }
                (2, StallTunnel) => held = Some(stream),
                _ => panic!("{} expected {step:?}, got listener {port}", case.name),
            }
        }
        drop(held);
    }
}

struct ClientProcess(Child);

impl Drop for ClientProcess {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn two_process_routes() {
    let cases = cases();
    if let Ok(value) = std::env::var(CLIENT) {
        let ports: Vec<[u16; 4]> = serde_json::from_str(&value).unwrap();
        assert_eq!(ports.len(), cases.len());
        for (case, ports) in cases.iter().zip(ports) {
            client(case, ports);
        }
        return;
    }
    let hosts: Vec<_> = cases.iter().map(|_| Host::new()).collect();
    let ports: Vec<_> = hosts
        .iter()
        .zip(&cases)
        .map(|(host, case)| host.ports(case))
        .collect();
    let name = format!(
        "{}::two_process_routes",
        module_path!().split_once("::").unwrap().1
    );
    let mut child = ClientProcess(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name, "--nocapture"])
            .env(CLIENT, serde_json::to_string(&ports).unwrap())
            .spawn()
            .unwrap(),
    );
    eprintln!("host pid={} client pid={}", process::id(), child.0.id());
    for (host, case) in hosts.iter().zip(&cases) {
        host.serve(case);
    }
    let deadline = os::now() + BUDGET;
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success(), "client exited with {status}");
            break;
        }
        assert!(os::now() < deadline, "client did not finish");
        os::sleep(Duration::from_millis(5));
    }
    for (host, case) in hosts.iter().zip(&cases) {
        assert!(
            host.next().is_none(),
            "{} made an extra connection",
            case.name
        );
        eprintln!("PASS {} {:?}", case.name, case.steps);
    }
}
