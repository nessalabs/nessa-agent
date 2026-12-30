use super::*;
use crate::relay::infrastructure::Ed25519Proofs;
use nessa_auth_pairing::{
    adapters::pairing::NativeIdentity, application::pairing::PrivateKeyMaterial,
};
use nessa_protocol::relay::wire::read_frame;
use nessa_timer::{manual::ManualTimer, Moment};
use std::{
    sync::atomic::{AtomicU8, Ordering},
    time::Duration,
};
use tokio::io::{duplex, AsyncReadExt, AsyncWriteExt, DuplexStream};
use zeroize::Zeroizing;

#[derive(Default)]
struct Counting(AtomicU8);
impl RelayEntropy for Counting {
    fn fill(&self, bytes: &mut [u8]) {
        let next = self.0.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        bytes.fill(next);
    }
}

struct Fixture {
    relay: Arc<Relay<DuplexStream>>,
    timer: Arc<ManualTimer>,
}

fn fixture(limits: RelayLimits) -> Fixture {
    let timer = Arc::new(ManualTimer::default());
    let relay = Relay::new(
        timer.clone(),
        Arc::new(Counting::default()),
        Arc::new(Ed25519Proofs),
        limits,
    );
    Fixture { relay, timer }
}

fn small() -> RelayLimits {
    RelayLimits {
        connections: 16,
        registrations: 2,
        waiting_per_gateway: 2,
        joined: 4,
        guests_per_gateway: 2,
    }
}

fn identity(seed: u8) -> NativeIdentity {
    NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([seed; 32]))).unwrap()
}

impl Fixture {
    fn open(&self) -> DuplexStream {
        let (peer, relay_end) = duplex(64 * 1024);
        let permit = self.relay.admit().expect("under the connection limit");
        tokio::spawn(self.relay.clone().handle(relay_end, permit));
        peer
    }
    async fn register(&self, gateway: &NativeIdentity) -> DuplexStream {
        let mut serve = self.open();
        send(
            &mut serve,
            RelayFrame::Serve {
                key: gateway.public_key(),
            },
        )
        .await;
        let RelayFrame::Challenge { nonce } = receive(&mut serve).await else {
            panic!("no challenge");
        };
        let signature = gateway.sign_relay_challenge(&nonce).unwrap();
        send(&mut serve, RelayFrame::Proof { signature }).await;
        assert_eq!(receive(&mut serve).await, RelayFrame::Registered);
        serve
    }
    async fn connect(&self, key: GatewayKey) -> DuplexStream {
        let mut reader = self.open();
        send(&mut reader, RelayFrame::Connect { key }).await;
        reader
    }
    async fn accept(&self, serve: &mut DuplexStream, key: GatewayKey) -> DuplexStream {
        let RelayFrame::Incoming { token } = receive(serve).await else {
            panic!("no incoming reader");
        };
        let mut accepted = self.open();
        send(&mut accepted, RelayFrame::Accept { key, token }).await;
        accepted
    }
}

async fn send(stream: &mut DuplexStream, frame: RelayFrame) {
    stream.write_all(&frame.encode()).await.unwrap();
}

async fn receive(stream: &mut DuplexStream) -> RelayFrame {
    tokio::time::timeout(Duration::from_secs(5), read_frame(stream))
        .await
        .expect("an answer in time")
        .expect("a frame")
}

async fn closed(stream: &mut DuplexStream) {
    let mut rest = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut rest))
        .await
        .expect("closed in time")
        .expect("read to the end");
    assert!(rest.is_empty(), "nothing more was sent: {rest:?}");
}

#[tokio::test]
async fn rl1_rl6_a_reader_is_joined_to_its_registered_gateway_and_their_bytes_cross_unread() {
    let fixture = fixture(small());
    let gateway = identity(1);
    let key = gateway.public_key();
    let mut serve = fixture.register(&gateway).await;
    let mut reader = fixture.connect(key).await;
    let mut accepted = fixture.accept(&mut serve, key).await;
    assert_eq!(receive(&mut reader).await, RelayFrame::Joined);
    assert_eq!(receive(&mut accepted).await, RelayFrame::Joined);

    reader.write_all(b"\x16\x03\x01client hello").await.unwrap();
    let mut got = [0; 15];
    accepted.read_exact(&mut got).await.unwrap();
    assert_eq!(&got, b"\x16\x03\x01client hello");
    accepted.write_all(b"server hello").await.unwrap();
    let mut got = [0; 12];
    reader.read_exact(&mut got).await.unwrap();
    assert_eq!(&got, b"server hello");

    drop(reader);
    closed(&mut accepted).await;
    let _next = fixture.connect(key).await;
    assert!(matches!(
        receive(&mut serve).await,
        RelayFrame::Incoming { .. }
    ));
}

#[tokio::test]
async fn rl6_a_pair_ended_from_the_gateway_side_closes_the_reader_and_gives_back_its_places() {
    let fixture = fixture(RelayLimits {
        connections: 3,
        joined: 1,
        ..small()
    });
    let gateway = identity(1);
    let key = gateway.public_key();
    let mut serve = fixture.register(&gateway).await;
    let mut reader = fixture.connect(key).await;
    let mut accepted = fixture.accept(&mut serve, key).await;
    assert_eq!(receive(&mut reader).await, RelayFrame::Joined);
    assert_eq!(receive(&mut accepted).await, RelayFrame::Joined);
    assert!(fixture.relay.admit().is_none());

    drop(accepted);
    closed(&mut reader).await;
    let mut second = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if fixture.relay.connections.available_permits() == 2
                && fixture.relay.joined.available_permits() == 1
            {
                return fixture.connect(key).await;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the pair's places came back");
    let mut accepted = fixture.accept(&mut serve, key).await;
    assert_eq!(receive(&mut second).await, RelayFrame::Joined);
    assert_eq!(receive(&mut accepted).await, RelayFrame::Joined);
}

#[tokio::test]
async fn rl4_a_reader_asking_for_a_gateway_with_no_registration_is_told_offline() {
    let fixture = fixture(small());
    let mut reader = fixture.connect(identity(1).public_key()).await;
    assert_eq!(receive(&mut reader).await, RelayFrame::Offline);
    closed(&mut reader).await;
}

#[tokio::test]
async fn rl4b_a_registered_gateway_that_does_not_accept_in_time_is_no_answer_never_offline() {
    let fixture = fixture(small());
    let gateway = identity(1);
    let key = gateway.public_key();
    let mut serve = fixture.register(&gateway).await;
    let mut reader = fixture.connect(key).await;
    assert!(matches!(
        receive(&mut serve).await,
        RelayFrame::Incoming { .. }
    ));
    let join = fixture
        .timer
        .started(|_, wait| wait.limit() == JOIN_DEADLINE)
        .await;
    fixture.timer.advance_to(join.deadline);
    assert_eq!(receive(&mut reader).await, RelayFrame::NoAnswer);
    closed(&mut reader).await;
    let _next = fixture.connect(key).await;
    assert!(matches!(
        receive(&mut serve).await,
        RelayFrame::Incoming { .. }
    ));
}

#[tokio::test]
async fn rl4b_a_reader_that_gave_up_leaves_nothing_waiting_and_its_token_takes_no_one() {
    let fixture = fixture(RelayLimits {
        waiting_per_gateway: 1,
        ..small()
    });
    let gateway = identity(1);
    let key = gateway.public_key();
    let mut serve = fixture.register(&gateway).await;
    let mut reader = fixture.connect(key).await;
    let RelayFrame::Incoming { token } = receive(&mut serve).await else {
        panic!("no incoming reader");
    };
    let join = fixture
        .timer
        .started(|_, wait| wait.limit() == JOIN_DEADLINE)
        .await;
    fixture.timer.advance_to(join.deadline);
    assert_eq!(receive(&mut reader).await, RelayFrame::NoAnswer);
    closed(&mut reader).await;
    let mut next = fixture.connect(key).await;
    let RelayFrame::Incoming { token: theirs } = receive(&mut serve).await else {
        panic!("no incoming reader");
    };
    let mut late = fixture.open();
    send(&mut late, RelayFrame::Accept { key, token }).await;
    closed(&mut late).await;
    let mut accepted = fixture.open();
    send(&mut accepted, RelayFrame::Accept { key, token: theirs }).await;
    assert_eq!(receive(&mut next).await, RelayFrame::Joined);
    assert_eq!(receive(&mut accepted).await, RelayFrame::Joined);
}

#[tokio::test]
async fn rl2_a_proof_for_another_key_or_another_challenge_registers_nothing() {
    let fixture = fixture(small());
    let gateway = identity(1);
    let key = gateway.public_key();

    let mut forged = fixture.open();
    send(&mut forged, RelayFrame::Serve { key }).await;
    let RelayFrame::Challenge { nonce } = receive(&mut forged).await else {
        panic!("no challenge");
    };
    let signature = identity(2).sign_relay_challenge(&nonce).unwrap();
    send(&mut forged, RelayFrame::Proof { signature }).await;
    closed(&mut forged).await;
    let mut reader = fixture.connect(key).await;
    assert_eq!(receive(&mut reader).await, RelayFrame::Offline);

    let mut replayed = fixture.open();
    send(&mut replayed, RelayFrame::Serve { key }).await;
    assert!(matches!(
        receive(&mut replayed).await,
        RelayFrame::Challenge { .. }
    ));
    let signature = gateway.sign_relay_challenge(&nonce).unwrap();
    send(&mut replayed, RelayFrame::Proof { signature }).await;
    closed(&mut replayed).await;

    let mut serve = fixture.register(&gateway).await;
    let mut bad = fixture.open();
    send(&mut bad, RelayFrame::Serve { key }).await;
    assert!(matches!(
        receive(&mut bad).await,
        RelayFrame::Challenge { .. }
    ));
    send(&mut bad, RelayFrame::Proof { signature: [0; 64] }).await;
    closed(&mut bad).await;
    let _reader = fixture.connect(key).await;
    assert!(matches!(
        receive(&mut serve).await,
        RelayFrame::Incoming { .. }
    ));
}

#[tokio::test]
async fn rl3_the_newest_proved_serve_connection_takes_the_key_and_the_first_is_closed() {
    let fixture = fixture(small());
    let gateway = identity(1);
    let key = gateway.public_key();
    let mut first = fixture.register(&gateway).await;
    let mut second = fixture.register(&gateway).await;
    closed(&mut first).await;
    let _reader = fixture.connect(key).await;
    assert!(matches!(
        receive(&mut second).await,
        RelayFrame::Incoming { .. }
    ));
    let _another = fixture.connect(key).await;
    assert!(matches!(
        receive(&mut second).await,
        RelayFrame::Incoming { .. }
    ));
}

#[tokio::test]
async fn a_reconnected_gateway_keeps_a_lookup_queued_for_the_new_registration() {
    let fixture = fixture(small());
    let gateway = identity(1);
    let key = gateway.public_key();
    let mut first = fixture.register(&gateway).await;
    let old = fixture
        .relay
        .lock()
        .registrations
        .get(&key)
        .expect("the first registration")
        .id;
    let mut second = fixture.register(&gateway).await;
    closed(&mut first).await;
    let mut phone = fixture.open();
    send(&mut phone, RelayFrame::Lookup { key }).await;
    assert!(
        matches!(receive(&mut phone).await, RelayFrame::Challenge { .. }),
        "the live registration took the lookup"
    );
    drop(super::Registered {
        relay: &fixture.relay,
        key,
        id: old,
    });
    send(&mut phone, RelayFrame::Seal { mac: [0; 32] }).await;
    let RelayFrame::Admit { token, .. } = receive(&mut second).await else {
        panic!("the new registration was not asked the lookup");
    };
    send(&mut second, RelayFrame::Allow { token }).await;
    assert!(
        matches!(receive(&mut phone).await, RelayFrame::Located { .. }),
        "the lookup was not dropped with the old registration"
    );
}

#[tokio::test]
async fn rl5_an_accept_naming_no_waiting_reader_is_closed_and_the_reader_still_joins() {
    let fixture = fixture(small());
    let gateway = identity(1);
    let key = gateway.public_key();
    let mut serve = fixture.register(&gateway).await;
    let mut reader = fixture.connect(key).await;
    let RelayFrame::Incoming { token } = receive(&mut serve).await else {
        panic!("no incoming reader");
    };

    let mut guessed = fixture.open();
    send(
        &mut guessed,
        RelayFrame::Accept {
            key,
            token: [0xee; 16],
        },
    )
    .await;
    closed(&mut guessed).await;
    let mut other = fixture.open();
    let other_key = identity(2).public_key();
    send(
        &mut other,
        RelayFrame::Accept {
            key: other_key,
            token,
        },
    )
    .await;
    closed(&mut other).await;

    let mut accepted = fixture.open();
    send(&mut accepted, RelayFrame::Accept { key, token }).await;
    assert_eq!(receive(&mut reader).await, RelayFrame::Joined);
    assert_eq!(receive(&mut accepted).await, RelayFrame::Joined);

    let mut again = fixture.open();
    send(&mut again, RelayFrame::Accept { key, token }).await;
    closed(&mut again).await;
}

#[tokio::test]
async fn rl7_a_serve_connection_that_stops_answering_pings_is_dropped_and_its_key_goes_offline() {
    let fixture = fixture(small());
    let gateway = identity(1);
    let key = gateway.public_key();
    let mut serve = fixture.register(&gateway).await;

    for round in 1..=4u32 {
        let due = Moment::from_origin(PING_INTERVAL * round);
        fixture.timer.started(|_, wait| wait.deadline == due).await;
        fixture.timer.advance_to(due);
        assert_eq!(receive(&mut serve).await, RelayFrame::Ping);
        send(&mut serve, RelayFrame::Pong).await;
    }
    let start = PING_INTERVAL * 4;
    for round in 1..=MISSED_PINGS {
        let due = Moment::from_origin(start + PING_INTERVAL * round);
        fixture.timer.started(|_, wait| wait.deadline == due).await;
        fixture.timer.advance_to(due);
        assert_eq!(receive(&mut serve).await, RelayFrame::Ping);
    }
    let due = Moment::from_origin(start + PING_INTERVAL * (MISSED_PINGS + 1));
    fixture.timer.started(|_, wait| wait.deadline == due).await;
    fixture.timer.advance_to(due);
    closed(&mut serve).await;
    let mut reader = fixture.connect(key).await;
    assert_eq!(receive(&mut reader).await, RelayFrame::Offline);
}

#[tokio::test]
async fn rl7_a_serve_connection_that_sends_anything_but_pong_is_dropped() {
    let fixture = fixture(small());
    let gateway = identity(1);
    let mut serve = fixture.register(&gateway).await;
    send(&mut serve, RelayFrame::Joined).await;
    closed(&mut serve).await;
    let mut reader = fixture.connect(gateway.public_key()).await;
    assert_eq!(receive(&mut reader).await, RelayFrame::Offline);
}

#[tokio::test]
async fn rl8_a_malformed_or_unexpected_first_frame_is_closed() {
    let fixture = fixture(small());
    let mut wrong_version = fixture.open();
    wrong_version.write_all(&[9, 1, 0, 32]).await.unwrap();
    closed(&mut wrong_version).await;
    let mut unknown = fixture.open();
    unknown.write_all(&[2, 99, 0, 0]).await.unwrap();
    closed(&mut unknown).await;
    let mut out_of_place = fixture.open();
    send(&mut out_of_place, RelayFrame::Pong).await;
    closed(&mut out_of_place).await;
}

#[tokio::test]
async fn rl8_a_preamble_or_a_proof_slower_than_its_deadline_is_closed() {
    let fixture = fixture(small());
    let mut silent = fixture.open();
    let wait = fixture
        .timer
        .started(|_, wait| wait.limit() == PREAMBLE_DEADLINE)
        .await;
    fixture.timer.advance_to(wait.deadline);
    closed(&mut silent).await;

    let gateway = identity(1);
    let mut slow = fixture.open();
    send(
        &mut slow,
        RelayFrame::Serve {
            key: gateway.public_key(),
        },
    )
    .await;
    assert!(matches!(
        receive(&mut slow).await,
        RelayFrame::Challenge { .. }
    ));
    let deadline = Moment::from_origin(wait.deadline.since_origin() + PREAMBLE_DEADLINE);
    fixture.timer.advance_to(deadline);
    closed(&mut slow).await;
    let mut reader = fixture.connect(gateway.public_key()).await;
    assert_eq!(receive(&mut reader).await, RelayFrame::Offline);
}

#[tokio::test]
async fn rl8_past_the_connection_limit_a_connection_is_refused_and_the_others_kept() {
    let fixture = fixture(RelayLimits {
        connections: 2,
        ..small()
    });
    let gateway = identity(1);
    let mut serve = fixture.register(&gateway).await;
    let _one = fixture.open();
    assert!(fixture.relay.admit().is_none());
    drop(_one);
    let admitted = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(permit) = fixture.relay.admit() {
                return permit;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the permit came back");
    drop(admitted);
    let _reader = fixture.connect(gateway.public_key()).await;
    assert!(matches!(
        receive(&mut serve).await,
        RelayFrame::Incoming { .. }
    ));
}

#[tokio::test]
async fn rl8_past_the_registration_limit_a_new_key_is_closed_and_a_known_one_still_replaces() {
    let fixture = fixture(RelayLimits {
        registrations: 1,
        ..small()
    });
    let first = identity(1);
    let mut serve = fixture.register(&first).await;
    let second = identity(2);
    let mut refused = fixture.open();
    send(
        &mut refused,
        RelayFrame::Serve {
            key: second.public_key(),
        },
    )
    .await;
    let RelayFrame::Challenge { nonce } = receive(&mut refused).await else {
        panic!("no challenge");
    };
    let signature = second.sign_relay_challenge(&nonce).unwrap();
    send(&mut refused, RelayFrame::Proof { signature }).await;
    closed(&mut refused).await;
    let mut replacing = fixture.register(&first).await;
    closed(&mut serve).await;
    let _reader = fixture.connect(first.public_key()).await;
    assert!(matches!(
        receive(&mut replacing).await,
        RelayFrame::Incoming { .. }
    ));
}

#[tokio::test]
async fn rl8_past_the_waiting_or_joined_limit_a_reader_is_no_answer_and_nothing_is_left_waiting() {
    let fixture = fixture(RelayLimits {
        waiting_per_gateway: 1,
        ..small()
    });
    let gateway = identity(1);
    let key = gateway.public_key();
    let mut serve = fixture.register(&gateway).await;
    let mut first = fixture.connect(key).await;
    let RelayFrame::Incoming { token } = receive(&mut serve).await else {
        panic!("no incoming reader");
    };
    let mut second = fixture.connect(key).await;
    assert_eq!(receive(&mut second).await, RelayFrame::NoAnswer);
    closed(&mut second).await;
    let mut accepted = fixture.open();
    send(&mut accepted, RelayFrame::Accept { key, token }).await;
    assert_eq!(receive(&mut first).await, RelayFrame::Joined);

    let fixture = self::fixture(RelayLimits {
        joined: 1,
        ..small()
    });
    let mut serve = fixture.register(&gateway).await;
    let mut held = fixture.connect(key).await;
    let mut accepted = fixture.accept(&mut serve, key).await;
    assert_eq!(receive(&mut held).await, RelayFrame::Joined);
    assert_eq!(receive(&mut accepted).await, RelayFrame::Joined);
    let mut over = fixture.connect(key).await;
    assert_eq!(receive(&mut over).await, RelayFrame::NoAnswer);
}

struct Statements;
impl OrgAdmission for Statements {
    fn registration(&self, _: &GatewayKey, credential: &Credential) -> bool {
        credential.as_bytes() == b"registration"
    }
    fn guest(
        &self,
        _: &GatewayKey,
        credential: &Credential,
        challenge: &[u8; 32],
        signature: &[u8; 64],
    ) -> bool {
        credential.as_bytes() == b"guest" && signature[..32] == challenge[..]
    }
}

fn org_fixture(limits: RelayLimits) -> Fixture {
    let timer = Arc::new(ManualTimer::default());
    let relay = Relay::for_org(
        timer.clone(),
        Arc::new(Counting::default()),
        Arc::new(Ed25519Proofs),
        Arc::new(Statements),
        limits,
    );
    Fixture { relay, timer }
}

fn credential(bytes: &[u8]) -> RelayFrame {
    RelayFrame::Credential {
        bytes: Credential::new(bytes.to_vec()).unwrap(),
    }
}

impl Fixture {
    async fn serve_with(&self, gateway: &NativeIdentity, bytes: Option<&[u8]>) -> DuplexStream {
        let mut serve = self.open();
        send(
            &mut serve,
            RelayFrame::Serve {
                key: gateway.public_key(),
            },
        )
        .await;
        let RelayFrame::Challenge { nonce } = receive(&mut serve).await else {
            panic!("no challenge");
        };
        if let Some(bytes) = bytes {
            send(&mut serve, credential(bytes)).await;
        }
        let signature = gateway.sign_relay_challenge(&nonce).unwrap();
        send(&mut serve, RelayFrame::Proof { signature }).await;
        serve
    }

    async fn guest(&self, key: GatewayKey, bytes: Option<&[u8]>, proves: bool) -> DuplexStream {
        let mut reader = self.connect(key).await;
        let RelayFrame::Challenge { nonce } = receive(&mut reader).await else {
            panic!("no challenge");
        };
        if let Some(bytes) = bytes {
            send(&mut reader, credential(bytes)).await;
        }
        let mut signature = [0; 64];
        if proves {
            signature[..32].copy_from_slice(&nonce);
        }
        send(&mut reader, RelayFrame::Proof { signature }).await;
        reader
    }
}

#[tokio::test]
async fn a_plain_relay_registers_a_gateway_that_also_sends_a_credential() {
    let fixture = fixture(small());
    let gateway = identity(1);
    let mut serve = fixture.serve_with(&gateway, Some(b"anything")).await;
    assert_eq!(receive(&mut serve).await, RelayFrame::Registered);
}

#[tokio::test]
async fn an_org_relay_serves_only_a_gateway_with_a_registration() {
    let fixture = org_fixture(small());
    let gateway = identity(1);
    let mut bare = fixture.serve_with(&gateway, None).await;
    closed(&mut bare).await;
    let mut wrong = fixture.serve_with(&gateway, Some(b"forged")).await;
    closed(&mut wrong).await;
    let mut serve = fixture.serve_with(&gateway, Some(b"registration")).await;
    assert_eq!(receive(&mut serve).await, RelayFrame::Registered);
}

#[tokio::test]
async fn an_org_relay_joins_only_a_guest_whose_statement_and_proof_hold() {
    let fixture = org_fixture(small());
    let gateway = identity(1);
    let key = gateway.public_key();
    let mut serve = fixture.serve_with(&gateway, Some(b"registration")).await;
    assert_eq!(receive(&mut serve).await, RelayFrame::Registered);
    for (bytes, proves) in [
        (None, true),
        (Some(&b"forged"[..]), true),
        (Some(&b"guest"[..]), false),
    ] {
        let mut refused = fixture.guest(key, bytes, proves).await;
        assert_eq!(receive(&mut refused).await, RelayFrame::NoAnswer);
    }
    let mut reader = fixture.guest(key, Some(b"guest"), true).await;
    let mut accepted = fixture.accept(&mut serve, key).await;
    assert_eq!(receive(&mut reader).await, RelayFrame::Joined);
    assert_eq!(receive(&mut accepted).await, RelayFrame::Joined);
}

#[tokio::test]
async fn an_org_relay_holds_a_bounded_number_of_guests_per_gateway() {
    let fixture = org_fixture(RelayLimits {
        guests_per_gateway: 1,
        ..small()
    });
    let gateway = identity(1);
    let key = gateway.public_key();
    let mut serve = fixture.serve_with(&gateway, Some(b"registration")).await;
    assert_eq!(receive(&mut serve).await, RelayFrame::Registered);
    let mut first = fixture.guest(key, Some(b"guest"), true).await;
    let mut accepted = fixture.accept(&mut serve, key).await;
    assert_eq!(receive(&mut first).await, RelayFrame::Joined);
    assert_eq!(receive(&mut accepted).await, RelayFrame::Joined);
    let mut second = fixture.guest(key, Some(b"guest"), true).await;
    assert_eq!(receive(&mut second).await, RelayFrame::NoAnswer);
    drop(first);
    closed(&mut accepted).await;
    let mut third = fixture.guest(key, Some(b"guest"), true).await;
    let mut again = fixture.accept(&mut serve, key).await;
    assert_eq!(receive(&mut third).await, RelayFrame::Joined);
    assert_eq!(receive(&mut again).await, RelayFrame::Joined);
}

#[tokio::test]
async fn another_gateway_cannot_answer_or_cancel_a_lookup() {
    let fixture = fixture(small());
    let owner = identity(1);
    let other = identity(2);
    let key = owner.public_key();
    let mut owner_serve = fixture.register(&owner).await;
    let mut other_serve = fixture.register(&other).await;

    let mut phone = fixture.open();
    send(&mut phone, RelayFrame::Lookup { key }).await;
    assert!(matches!(
        receive(&mut phone).await,
        RelayFrame::Challenge { .. }
    ));
    send(&mut phone, RelayFrame::Seal { mac: [0; 32] }).await;
    let RelayFrame::Admit { token, .. } = receive(&mut owner_serve).await else {
        panic!("owner did not receive Admit");
    };

    // Another gateway attempting to Allow or Deny with the stolen token must be ignored.
    send(&mut other_serve, RelayFrame::Deny { token }).await;
    send(&mut other_serve, RelayFrame::Allow { token }).await;
    // Sync by sending a Publish from other_serve so its frames are processed first.
    send(
        &mut other_serve,
        RelayFrame::Publish {
            origin: Box::new(PublishedOrigin::clear()),
        },
    )
    .await;
    tokio::task::yield_now().await;

    // A stale registration id for the same key must also be ignored.
    let current_id = fixture
        .relay
        .lock()
        .registrations
        .get(&key)
        .expect("owner registered")
        .id;
    fixture.relay.answer_lookup(key, current_id + 99, token, false);

    // Owner's legitimate Allow must still succeed.
    send(&mut owner_serve, RelayFrame::Allow { token }).await;
    assert!(matches!(
        receive(&mut phone).await,
        RelayFrame::Located { .. }
    ));
}

#[tokio::test]
async fn lookup_returns_unlisted_if_registration_changes_before_reading_origin() {
    let fixture = fixture(small());
    let gateway = identity(1);
    let key = gateway.public_key();
    let mut first = fixture.register(&gateway).await;

    let mut phone = fixture.open();
    send(&mut phone, RelayFrame::Lookup { key }).await;
    assert!(matches!(
        receive(&mut phone).await,
        RelayFrame::Challenge { .. }
    ));
    send(&mut phone, RelayFrame::Seal { mac: [0; 32] }).await;
    let RelayFrame::Admit { .. } = receive(&mut first).await else {
        panic!("first registration did not receive Admit");
    };

    // Replace the registration while the lookup is in flight.
    let _second = fixture.register(&gateway).await;
    closed(&mut first).await;

    // The lookup was dropped when the old registration ended, so phone receives Unlisted.
    assert_eq!(receive(&mut phone).await, RelayFrame::Unlisted);
}
