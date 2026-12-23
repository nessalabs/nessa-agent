use std::time::Duration;

use async_trait::async_trait;
use nessa_cloud_client::{
    stand_in::{refusal, Fault, StandInCloud, StandInSignIn},
    Arrival, CallProblem, CloudClient, LineEnd, Method, NotSent, Opened, Outgoing, SignedInClient,
    SignedSocket, SocketClosed, Target, Transport, Undelivered,
};
use nessa_cloud_contract::Refusal;
use nessa_timer::Timer;
use tokio::time::timeout;

use crate::support::{card, key, World, ANN, BEN, DAY};

const NOTES: &str = "/_api/v1/notes/live";
const MOST: usize = 1_024;

async fn opened(client: &SignedInClient) -> SignedSocket {
    let target = Target::of(&["notes", "live"]).unwrap();
    client.open_socket(target, MOST).await.unwrap()
}

async fn settled() {
    tokio::time::sleep(Duration::from_millis(1)).await;
}

async fn fills(world: &World, socket: &mut SignedSocket) {
    world.cloud.takes_messages(false);
    socket.send("first".to_owned()).await.unwrap();
    settled().await;
    socket.send("second".to_owned()).await.unwrap();
}

async fn is_waiting(socket: &mut SignedSocket) -> bool {
    timeout(Duration::from_millis(10), socket.next())
        .await
        .is_err()
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_socket_is_opened_with_a_signed_request() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    let asked = world.cloud.done().pop().unwrap();
    assert_eq!((asked.method, asked.target.as_str()), (Method::Get, NOTES));
    assert_eq!(asked.account, ANN);
    world.cloud.say(NOTES, "one");
    world.cloud.say(NOTES, "two");
    assert_eq!(socket.next().await.unwrap(), "one");
    assert_eq!(socket.next().await.unwrap(), "two");
    socket.send("three".to_owned()).await.unwrap();
    settled().await;
    assert_eq!(world.cloud.heard_on_sockets(), ["three"]);
    socket.close().await;
    assert_eq!(world.cloud.politely_closed_sockets(), 1);
    assert_eq!(world.cloud.open_sockets(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_an_opening_that_fails_is_told_like_any_call() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    let target = || Target::of(&["notes", "live"]).unwrap();
    world.cloud.next([
        Fault::NeverLeaves,
        Fault::LosesTheAnswer,
        Fault::Says(refusal(
            503,
            Refusal::TemporarilyUnavailable {
                message: "busy".to_owned(),
            },
        )),
    ]);
    drop(opened(&ann).await);
    settled().await;
    assert_eq!(world.cloud.open_sockets(), 0);
    let nowhere = Target::of(&["nowhere"]).unwrap();
    let error = ann.open_socket(nowhere, MOST).await.unwrap_err();
    assert!(matches!(error.refusal(), Some(Refusal::NotFound { .. })));
    world.cloud.remove(ann_sign_in(&world).as_str());
    for _ in 0..2 {
        let error = ann.open_socket(target(), MOST).await.unwrap_err();
        assert_eq!(*error.problem(), CallProblem::SignInRequired);
    }
    assert_eq!(sign_in.refusals(), 1);
}

fn ann_sign_in(world: &World) -> String {
    world.cloud.devices_of(ANN)[0].sign_in.clone()
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_socket_ends_with_its_sign_in() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    let mut listening = opened(&ann).await;
    let mut sending = opened(&ann).await;
    world.cloud.say(NOTES, "for nobody");
    let ends = async {
        tokio::task::yield_now().await;
        sign_in.end();
    };
    assert_eq!(listening.next().await.unwrap(), "for nobody");
    let (heard, ()) = tokio::join!(listening.next(), ends);
    assert_eq!(heard, Err(SocketClosed::SignInEnded));
    let sent = sending.send("too late".to_owned()).await;
    assert_eq!(sent, Err(NotSent));
    assert_eq!(sending.next().await, Err(SocketClosed::SignInEnded));
    settled().await;
    assert!(world.cloud.heard_on_sockets().is_empty());
    assert_eq!(world.cloud.open_sockets(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_another_sign_in_never_takes_it_over() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    let mut socket = opened(&ann).await;
    let again = world.cloud.devices_of(ANN)[0].clone();
    assert_eq!(again.device, card(2).device);
    sign_in.hand_over_to(world.cloud.sign_in(BEN, &card(2)));
    world.cloud.say(NOTES, "for Ann");
    assert_eq!(socket.next().await, Err(SocketClosed::SignInEnded));
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_renewed_token_keeps_it_open() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    world.clock.sleep(30 * DAY).await;
    let before = nessa_cloud_client::SignIn::token(&sign_in);
    let mut early = {
        let target = Target::of(&["notes", "live"]).unwrap();
        world.cloud.next([Fault::NeverLeaves]);
        ann.open_socket(target, MOST).await.unwrap()
    };
    world.clock.sleep(Duration::from_secs(3_600)).await;
    let mut late = opened(&ann).await;
    let after = nessa_cloud_client::SignIn::token(&sign_in);
    assert!(before.as_str() != after.as_str());
    world.cloud.say(NOTES, "still here");
    assert_eq!(late.next().await.unwrap(), "still here");
    assert_eq!(early.next().await.unwrap(), "still here");
}

struct EndsAsItOpens {
    cloud: StandInCloud,
    sign_in: StandInSignIn,
}

#[async_trait]
impl Transport for EndsAsItOpens {
    async fn send(&self, request: Outgoing) -> Result<Arrival, Undelivered> {
        self.cloud.send(request).await
    }

    async fn open(&self, request: Outgoing) -> Result<Opened, Undelivered> {
        let opened = self.cloud.open(request).await;
        assert_eq!(self.cloud.open_sockets(), 1);
        self.sign_in.end();
        opened
    }
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_socket_that_opens_too_late_is_dropped() {
    let world = World::new();
    let (sign_in, _) = world.ann();
    let transport = EndsAsItOpens {
        cloud: world.cloud.clone(),
        sign_in: sign_in.clone(),
    };
    let client = CloudClient::builder(world.client.address().clone(), transport)
        .clock(world.clock.clone())
        .build()
        .unwrap();
    let target = Target::of(&["notes", "live"]).unwrap();
    let opened = client.signed_in(sign_in).open_socket(target, MOST).await;
    assert_eq!(*opened.unwrap_err().problem(), CallProblem::SignInEnded);
    assert_eq!(world.cloud.open_sockets(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_socket_says_once_why_it_closed() {
    for (end, why) in [
        (
            LineEnd::ByService { code: Some(1_001) },
            SocketClosed::ByService { code: Some(1_001) },
        ),
        (
            LineEnd::ByService { code: None },
            SocketClosed::ByService { code: None },
        ),
        (LineEnd::Lost, SocketClosed::Lost),
        (LineEnd::NotUnderstood, SocketClosed::NotUnderstood),
    ] {
        let world = World::new();
        let (sign_in, ann) = world.ann();
        let mut socket = opened(&ann).await;
        world.cloud.say(NOTES, "last words");
        world.cloud.end_sockets(end);
        assert_eq!(socket.next().await.unwrap(), "last words");
        assert_eq!(socket.next().await, Err(why));
        sign_in.end();
        world.clock.sleep(DAY).await;
        assert_eq!(socket.next().await, Err(why));
        assert_eq!(socket.send("hello".to_owned()).await, Err(NotSent));
        socket.close().await;
        assert!(world.cloud.heard_on_sockets().is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_removed_device_loses_its_sockets() {
    let world = World::new();
    let (_, ann) = world.ann();
    let ben = {
        let token = world.cloud.sign_in(BEN, &card(3));
        world.client.signed_in(StandInSignIn::new(token, key(3)))
    };
    let mut anns = opened(&ann).await;
    let mut bens = opened(&ben).await;
    world.cloud.remove(&ann_sign_in(&world));
    let closed = anns.next().await.unwrap_err();
    assert!(matches!(closed, SocketClosed::ByService { .. }));
    assert!(is_waiting(&mut bens).await);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_quiet_socket_stays_open_while_it_is_answered() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    assert!(timeout(Duration::from_secs(3_600), socket.next())
        .await
        .is_err());
    let pings = world.cloud.heard_on_sockets();
    assert!(pings.iter().all(|text| text == "ping"));
    assert!((143..=144).contains(&pings.len()), "{}", pings.len());
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_service_that_stops_answering_closes_it() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    world.cloud.fall_silent();
    let began = world.clock.now();
    assert_eq!(socket.next().await, Err(SocketClosed::Quiet));
    let took = world.clock.now().since(began);
    assert!((75..=76).contains(&took.as_secs()), "{took:?}");
    assert_eq!(world.cloud.open_sockets(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_busy_socket_still_pings() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    for second in 0..200 {
        world.cloud.say(NOTES, "tick");
        assert_eq!(socket.next().await.unwrap(), "tick", "{second}");
        world.clock.sleep(Duration::from_secs(1)).await;
    }
    assert_eq!(world.cloud.heard_on_sockets().len(), 7);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_socket_lives_on_while_nobody_reads() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    world.clock.sleep(Duration::from_secs(3_600)).await;
    let pings = world.cloud.heard_on_sockets().len();
    assert!((143..=144).contains(&pings), "{pings}");
    world.cloud.say(NOTES, "came while nobody read");
    assert_eq!(socket.next().await.unwrap(), "came while nobody read");
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_reader_that_falls_behind_loses_nothing() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    for step in 0..600 {
        world.cloud.say(NOTES, &step.to_string());
    }
    for _ in 0..600 {
        socket.send("busy".to_owned()).await.unwrap();
        world.clock.sleep(Duration::from_secs(1)).await;
    }
    world.cloud.takes_messages(false);
    world.clock.sleep(Duration::from_secs(40)).await;
    world.cloud.takes_messages(true);
    world.clock.sleep(Duration::from_secs(600)).await;
    let heard = world.cloud.heard_on_sockets();
    let pings = heard.iter().filter(|text| *text == "ping").count();
    assert!((46..=50).contains(&pings), "{pings}");
    for step in 0..600 {
        assert_eq!(socket.next().await.unwrap(), step.to_string());
    }
    assert!(is_waiting(&mut socket).await);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_reader_can_stop_waiting_and_lose_nothing() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    for step in 0..500 {
        assert!(is_waiting(&mut socket).await);
        world.clock.sleep(Duration::from_millis(700)).await;
        let text = step.to_string();
        world.cloud.say(NOTES, &text);
        assert_eq!(socket.next().await.unwrap(), text);
    }
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_message_is_taken_whole_or_not_at_all() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    fills(&world, &mut socket).await;
    for _ in 0..100 {
        let dropped = timeout(
            Duration::from_millis(100),
            socket.send("dropped".to_owned()),
        );
        assert!(dropped.await.is_err());
    }
    world.cloud.takes_messages(true);
    socket.send("third".to_owned()).await.unwrap();
    assert!(is_waiting(&mut socket).await);
    let heard = world.cloud.heard_on_sockets();
    assert_eq!(heard, ["first", "second", "third"]);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_line_that_takes_nothing_ends_however_it_is_read() {
    for patience in [Duration::from_secs(1), DAY] {
        let world = World::new();
        let (_, ann) = world.ann();
        let mut socket = opened(&ann).await;
        world.cloud.takes_messages(false);
        let began = world.clock.now();
        let end = loop {
            if let Ok(heard) = timeout(patience, socket.next()).await {
                break heard;
            }
        };
        assert_eq!(end, Err(SocketClosed::Quiet));
        assert!((75..=77).contains(&world.clock.now().since(began).as_secs()));
    }
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    fills(&world, &mut socket).await;
    assert_eq!(socket.send("third".to_owned()).await, Err(NotSent));
    assert_eq!(socket.next().await, Err(SocketClosed::Quiet));
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_large_message_has_time_to_leave() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    world.cloud.takes_messages(false);
    let large = "a".repeat(32 * 1024 * 200);
    socket.send(large).await.unwrap();
    let began = world.clock.now();
    assert_eq!(socket.next().await, Err(SocketClosed::Quiet));
    let took = world.clock.now().since(began).as_secs();
    assert!((275..=277).contains(&took), "{took}");
    let mut socket = opened(&ann).await;
    world.cloud.takes_messages(true);
    socket.send("a".repeat(32 * 1024 * 200)).await.unwrap();
    assert!(timeout(Duration::from_secs(30), socket.next())
        .await
        .is_err());
    world.cloud.fall_silent();
    let began = world.clock.now();
    assert_eq!(socket.next().await, Err(SocketClosed::Quiet));
    assert!(world.clock.now().since(began) < Duration::from_secs(80));
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_what_arrived_is_told_although_sending_failed() {
    for sends in [true, false] {
        let world = World::new();
        let (_, ann) = world.ann();
        let mut socket = opened(&ann).await;
        world.cloud.break_sending();
        world.cloud.say(NOTES, "last words");
        world.cloud.say(NOTES, "the very last");
        world
            .cloud
            .end_sockets(LineEnd::ByService { code: Some(4_001) });
        settled().await;
        if sends {
            assert_eq!(socket.send("hello".to_owned()).await, Err(NotSent));
        }
        assert_eq!(socket.next().await.unwrap(), "last words");
        assert_eq!(socket.next().await.unwrap(), "the very last");
        let why = SocketClosed::ByService { code: Some(4_001) };
        assert_eq!(socket.next().await, Err(why));
    }
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    world.cloud.break_sending();
    let before_a_ping = timeout(Duration::from_secs(24), socket.next());
    assert!(before_a_ping.await.is_err());
    let began = world.clock.now();
    assert_eq!(socket.next().await, Err(SocketClosed::Lost));
    assert_eq!(world.clock.now().since(began).as_secs(), 6);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_closing_never_waits_for_long() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    world.cloud.takes_messages(false);
    socket.send("never leaves".to_owned()).await.unwrap();
    let began = world.clock.now();
    socket.close().await;
    assert_eq!(world.clock.now().since(began), Duration::from_secs(5));
    settled().await;
    assert_eq!(world.cloud.open_sockets(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_long_message_on_a_slow_line_is_no_silence() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    world.cloud.fall_silent();
    let arrives = async {
        for _ in 0..60 {
            world.clock.sleep(Duration::from_secs(10)).await;
            world.cloud.say_a_part(1);
        }
        world.cloud.say(NOTES, "a long one");
    };
    let (heard, ()) = tokio::join!(socket.next(), arrives);
    assert_eq!(heard.unwrap(), "a long one");
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_large_message_on_its_way_is_no_silence() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    world.cloud.takes_messages(false);
    socket.send("a".repeat(32 * 1024 * 200)).await.unwrap();
    world.cloud.say(NOTES, "tick");
    assert_eq!(socket.next().await.unwrap(), "tick");
    assert!(timeout(Duration::from_secs(250), socket.next())
        .await
        .is_err());
    world.cloud.takes_messages(true);
    assert!(timeout(DAY, socket.next()).await.is_err());
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_it_listens_while_a_message_waits_to_leave() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    fills(&world, &mut socket).await;
    let service = async {
        for _ in 0..200 {
            world.cloud.say(NOTES, "tick");
            world.clock.sleep(Duration::from_secs(1)).await;
        }
        world.cloud.takes_messages(true);
    };
    let (sent, ()) = tokio::join!(socket.send("third".to_owned()), service);
    assert_eq!(sent, Ok(()));
    for _ in 0..200 {
        assert_eq!(socket.next().await.unwrap(), "tick");
    }
    let heard = world.cloud.heard_on_sockets();
    assert_eq!(heard.iter().filter(|text| *text != "ping").count(), 3);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_what_arrived_is_told_before_silence_ends_it() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    fills(&world, &mut socket).await;
    world.cloud.say(NOTES, "arrived");
    assert_eq!(socket.send("third".to_owned()).await, Err(NotSent));
    assert_eq!(world.cloud.open_sockets(), 0);
    assert_eq!(socket.next().await.unwrap(), "arrived");
    assert_eq!(socket.next().await, Err(SocketClosed::Quiet));
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_nothing_that_arrived_is_told_after_the_sign_in_ended() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    let mut socket = opened(&ann).await;
    world.cloud.say(NOTES, "arrived");
    world.cloud.end_sockets(LineEnd::Lost);
    settled().await;
    assert_eq!(socket.send("third".to_owned()).await, Err(NotSent));
    sign_in.end();
    for _ in 0..2 {
        assert_eq!(socket.next().await, Err(SocketClosed::SignInEnded));
    }
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_closing_sends_nothing_after_the_sign_in_ended() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    let mut socket = opened(&ann).await;
    world.cloud.takes_messages(false);
    socket.send("first".to_owned()).await.unwrap();
    sign_in.end();
    world.cloud.takes_messages(true);
    socket.close().await;
    settled().await;
    assert!(world.cloud.heard_on_sockets().is_empty());
    assert_eq!(world.cloud.politely_closed_sockets(), 0);
    assert_eq!(world.cloud.open_sockets(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_sending_never_waits_forever() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    fills(&world, &mut socket).await;
    for _ in 0..1_000 {
        world.cloud.say(NOTES, "tick");
    }
    let sent = timeout(DAY, socket.send("third".to_owned())).await;
    assert_eq!(sent, Ok(Err(NotSent)));
    assert_eq!(socket.next().await.unwrap(), "tick");
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_009_a_socket_that_ended_keeps_no_connection() {
    let world = World::new();
    let (_, ann) = world.ann();
    let mut socket = opened(&ann).await;
    for _ in 0..1_000 {
        world.cloud.say(NOTES, "tick");
    }
    fills(&world, &mut socket).await;
    world.clock.sleep(Duration::from_secs(200)).await;
    assert_eq!(world.cloud.open_sockets(), 0);
    assert_eq!(socket.send("third".to_owned()).await, Err(NotSent));
    for _ in 0..257 {
        assert_eq!(socket.next().await.unwrap(), "tick");
    }
    assert_eq!(socket.next().await, Err(SocketClosed::Quiet));
}
