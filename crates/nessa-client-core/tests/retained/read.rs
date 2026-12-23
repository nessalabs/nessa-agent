//! How one read of a paired reader's cache walks the cached conversations,
//! and how it ends: a full cache still withdraws what the gateway no longer
//! grants, and a read its budget cut short counts only if it saved something.
use super::*;
use nessa_protocol::relay::RelayFrame;

#[test]
fn connection_reasons_keep_their_retained_failure_and_status_policy() {
    use nessa_product_values::shapes::SessionCloseReason;
    for (reason, expected, status) in [
        (
            SessionCloseReason::HandshakeTimeout,
            ReadFailure::Unreachable,
            false,
        ),
        (
            SessionCloseReason::TemporaryUnavailable,
            ReadFailure::Unreachable,
            false,
        ),
        (
            SessionCloseReason::GatewayRestarting,
            ReadFailure::Unreachable,
            false,
        ),
        (
            SessionCloseReason::GatewayOverloaded,
            ReadFailure::Unreachable,
            false,
        ),
        (
            SessionCloseReason::TransportInterrupted,
            ReadFailure::Unreachable,
            false,
        ),
        (
            SessionCloseReason::ServerShutdown,
            ReadFailure::Unreachable,
            false,
        ),
        (
            SessionCloseReason::ProtocolIncompatible,
            ReadFailure::Protocol,
            false,
        ),
        (
            SessionCloseReason::AuthenticationFailed,
            ReadFailure::Refused,
            true,
        ),
        (
            SessionCloseReason::CredentialRevoked,
            ReadFailure::Refused,
            true,
        ),
        (
            SessionCloseReason::CredentialExpired,
            ReadFailure::Refused,
            true,
        ),
        (
            SessionCloseReason::AuthorizationLost,
            ReadFailure::Refused,
            true,
        ),
    ] {
        for error in [
            GatewayError::Authentication(reason),
            GatewayError::Closed(Some(reason)),
        ] {
            assert_eq!(failure(error), expected, "{error:?}");
            assert_eq!(asks_status(error), status, "{error:?}");
            assert_eq!(unread(error), Err(expected), "records {error:?}");
        }
    }
    assert_eq!(
        failure(GatewayError::Closed(None)),
        ReadFailure::Unreachable
    );
    assert!(!asks_status(GatewayError::Closed(None)));
    assert_eq!(
        unread(GatewayError::Closed(None)),
        Err(ReadFailure::Unreachable)
    );
    assert_eq!(
        unread(GatewayError::Record(RecordReadErrorCode::SourcePreparing)),
        Ok(Conversation::Unread {
            connection_kept: true
        }),
    );
    assert_eq!(
        unread(GatewayError::Protocol),
        Ok(Conversation::Unread {
            connection_kept: false
        })
    );
}

#[test]
fn native_protocol_termination_during_records_ends_the_refresh() {
    use crate::read_only_sync::infrastructure::gateway::tests::session::{
        connect, peer, request, send,
    };
    use nessa_product_values::shapes::SessionCloseReason;
    use nessa_product_values::shapes::SessionTermination;
    use nessa_protocol::product::passive_read::wire_scope;
    use nessa_protocol::protocol::{EventFrame, OutgoingMessage, ResponseFrame};
    use serde_json::json;

    struct Wall;
    impl WallClock for Wall {
        fn unix_milliseconds(&self) -> u64 {
            123_000
        }
    }
    struct Time(Instant);
    impl MonotonicClock for Time {
        fn elapsed_ms(&self) -> u64 {
            self.0.elapsed().as_millis() as u64
        }
    }
    for during_page in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let private = root.path().join("cache");
        nessa_local_storage::create_directory(&private).unwrap();
        let mut cache = RetainedCache::open(
            &private.join("cache.sqlite3"),
            Arc::new(Wall),
            Arc::new(Time(Instant::now())),
        )
        .unwrap();
        let conversation = ConversationId::new("8e024fc9-0c9d-4952-8427-bcb2b3b07f8f").unwrap();
        let scope = Scope::new(
            Id::new("receiver").unwrap(),
            Id::new("gateway").unwrap(),
            Id::new(conversation.to_string()).unwrap(),
            Id::new("incarnation").unwrap(),
            nessa_session_records::physical_record_schema(),
            Id::new("epoch-3").unwrap(),
        );
        let (endpoint, peer) = peer(move |socket| loop {
            let reading = request(socket);
            if during_page
                && reading.method
                    == nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD
            {
                send(
                    socket,
                    OutgoingMessage::Response(
                        ResponseFrame::success(
                            &reading.id,
                            &json!({"scope":wire_scope(&scope),"head":"1"}),
                        )
                        .unwrap(),
                    ),
                );
                continue;
            }
            assert_eq!(
                reading.method,
                if during_page {
                    nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_PAGE
                } else {
                    nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD
                }
            );
            send(
                socket,
                OutgoingMessage::Event(
                    EventFrame::push(
                        nessa_product_values::events::SESSION_TERMINATED,
                        &SessionTermination {
                            code: SessionCloseReason::ProtocolIncompatible,
                            retryable: false,
                            retry_after_ms: None,
                        },
                        0,
                        0,
                    )
                    .unwrap(),
                ),
            );
            break;
        });
        let connection = GatewayConnection::new(connect(&endpoint));
        assert_eq!(
            cache.records(
                &connection,
                &Id::new("receiver").unwrap(),
                3,
                conversation,
                false
            ),
            Err(ReadFailure::Protocol),
            "during page: {during_page}"
        );
        drop(connection);
        drop(cache);
        peer.join().unwrap();
    }
}

/// A walk over conversations whose answers the test sets, keeping what the
/// walk asked of each.
struct Scripted {
    answers: Vec<(&'static str, Result<Conversation, ReadFailure>)>,
    withdraw_fails: Option<ReadFailure>,
    /// Each read asked: the conversation and whether it was withdraw-only.
    asked: Vec<(String, bool)>,
    withdrawn: Vec<String>,
    spent_after: usize,
}
impl Scripted {
    fn new(answers: Vec<(&'static str, Result<Conversation, ReadFailure>)>) -> Self {
        Self {
            answers,
            withdraw_fails: None,
            asked: Vec::new(),
            withdrawn: Vec::new(),
            spent_after: usize::MAX,
        }
    }
    fn ids(&self) -> Vec<Id> {
        self.answers
            .iter()
            .map(|(id, _)| Id::new(*id).unwrap())
            .collect()
    }
}
impl EachConversation for Scripted {
    fn spent(&self) -> bool {
        self.asked.len() >= self.spent_after
    }
    fn read(&mut self, id: &Id, withdraw_only: bool) -> Result<Conversation, ReadFailure> {
        self.asked.push((id.as_str().to_owned(), withdraw_only));
        let answer = self
            .answers
            .iter()
            .find(|(each, _)| *each == id.as_str())
            .map(|(_, answer)| answer.clone())
            .unwrap();
        match answer {
            // A withdraw-only ask never reads records.
            Ok(Conversation::Read { .. }) if withdraw_only => Ok(Conversation::Unread {
                connection_kept: true,
            }),
            answer => answer,
        }
    }
    fn withdraw(&mut self, id: &Id) -> Result<(), ReadFailure> {
        if let Some(failure) = self.withdraw_fails {
            return Err(failure);
        }
        self.withdrawn.push(id.as_str().to_owned());
        Ok(())
    }
}
fn walk(scripted: &mut Scripted, held_back: Option<ReadFailure>) -> Result<bool, ReadFailure> {
    let mut withdrawn = Vec::new();
    let ids = scripted.ids();
    let result = read_each(ids, held_back, usize::MAX, scripted, &mut withdrawn);
    assert_eq!(withdrawn, scripted.withdrawn, "reported as withdrawn");
    result
}

#[test]
fn a_full_cache_still_withdraws_what_the_gateway_no_longer_grants() {
    // A is over quota; B, after it, is no longer granted; C is still granted.
    let mut scripted = Scripted::new(vec![
        ("a", Err(ReadFailure::Quota)),
        ("b", Ok(Conversation::Withdrawn)),
        ("c", Ok(Conversation::Read { complete: true })),
    ]);
    assert_eq!(walk(&mut scripted, None), Err(ReadFailure::Quota));
    assert_eq!(scripted.withdrawn, ["b"], "B is withdrawn past A's quota");
    // Once full, the rest are only asked whether they are still granted.
    assert_eq!(
        scripted.asked,
        [
            ("a".to_owned(), false),
            ("b".to_owned(), true),
            ("c".to_owned(), true)
        ]
    );
}

#[test]
fn a_full_catalogue_still_withdraws_and_quota_outranks_a_storage_failure() {
    let mut scripted = Scripted::new(vec![
        ("a", Ok(Conversation::Withdrawn)),
        ("b", Err(ReadFailure::Cache)),
        ("c", Ok(Conversation::Withdrawn)),
    ]);
    assert_eq!(
        walk(&mut scripted, Some(ReadFailure::Quota)),
        Err(ReadFailure::Quota)
    );
    assert_eq!(scripted.withdrawn, ["a", "c"]);
    assert!(scripted.asked.iter().all(|(_, only)| *only));

    // A storage failure alone is reported as such, after the withdrawals.
    let mut scripted = Scripted::new(vec![
        ("a", Err(ReadFailure::Cache)),
        ("b", Ok(Conversation::Withdrawn)),
    ]);
    assert_eq!(walk(&mut scripted, None), Err(ReadFailure::Cache));
    assert_eq!(scripted.withdrawn, ["b"]);
}

#[test]
fn a_withdrawal_that_cannot_be_written_does_not_stop_the_others() {
    let mut scripted = Scripted::new(vec![
        ("a", Ok(Conversation::Withdrawn)),
        ("b", Ok(Conversation::Read { complete: true })),
    ]);
    scripted.withdraw_fails = Some(ReadFailure::Cache);
    assert_eq!(walk(&mut scripted, None), Err(ReadFailure::Cache));
    assert_eq!(
        scripted.asked,
        [("a".to_owned(), false), ("b".to_owned(), true)]
    );
}

#[test]
fn a_damaged_cache_or_a_lost_connection_ends_the_walk_at_once() {
    for failure in [
        ReadFailure::CacheDamaged,
        ReadFailure::CacheUncertain,
        ReadFailure::ResetRequired,
        ReadFailure::Unreachable,
        ReadFailure::Refused,
        ReadFailure::Stopped,
        ReadFailure::Protocol,
    ] {
        let mut scripted = Scripted::new(vec![
            ("a", Err(failure)),
            ("b", Ok(Conversation::Withdrawn)),
        ]);
        assert_eq!(walk(&mut scripted, None), Err(failure));
        assert_eq!(scripted.asked.len(), 1, "{failure:?}");
    }
}

#[test]
fn a_walk_reports_whether_every_conversation_was_read_to_the_end() {
    let mut scripted = Scripted::new(vec![
        ("a", Ok(Conversation::Read { complete: true })),
        ("b", Ok(Conversation::Withdrawn)),
    ]);
    assert_eq!(walk(&mut scripted, None), Ok(true));
    let mut scripted = Scripted::new(vec![
        ("a", Ok(Conversation::Read { complete: false })),
        ("b", Ok(Conversation::Read { complete: true })),
    ]);
    assert_eq!(walk(&mut scripted, None), Ok(false));
    // No conversation starts once the budget is spent.
    let mut scripted = Scripted::new(vec![
        ("a", Ok(Conversation::Read { complete: true })),
        ("b", Ok(Conversation::Read { complete: true })),
    ]);
    scripted.spent_after = 1;
    assert_eq!(walk(&mut scripted, None), Ok(false));
    assert_eq!(scripted.asked.len(), 1);
}

/// Row m3: a full cache stays listed full when the walk past it is then
/// stopped or loses its connection; a damaged cache or a refusal still wins.
#[test]
fn a_held_quota_outlasts_a_stop_or_a_lost_connection() {
    for cut in [ReadFailure::Stopped, ReadFailure::Unreachable] {
        let mut scripted = Scripted::new(vec![
            ("a", Err(ReadFailure::Quota)),
            ("b", Ok(Conversation::Withdrawn)),
            ("c", Err(cut)),
        ]);
        assert_eq!(
            walk(&mut scripted, None),
            Err(ReadFailure::Quota),
            "{cut:?}"
        );
        assert_eq!(scripted.withdrawn, ["b"]);
        // A catalogue held back the same way.
        let mut scripted = Scripted::new(vec![("a", Err(cut))]);
        assert_eq!(
            walk(&mut scripted, Some(ReadFailure::Quota)),
            Err(ReadFailure::Quota)
        );
    }
    for failure in [ReadFailure::CacheDamaged, ReadFailure::Refused] {
        let mut scripted = Scripted::new(vec![("a", Err(ReadFailure::Quota)), ("b", Err(failure))]);
        assert_eq!(walk(&mut scripted, None), Err(failure));
    }
}

#[test]
fn a_held_quota_outranks_another_storage_failure_in_either_order() {
    for (first, later) in [
        (ReadFailure::Quota, ReadFailure::Cache),
        (ReadFailure::Cache, ReadFailure::Quota),
    ] {
        assert_eq!(
            held_read_failure(Some(first), Some(later)),
            Some(ReadFailure::Quota)
        );
    }
}

#[test]
fn a_spent_budget_with_progress_keeps_a_held_storage_failure() {
    for held in [ReadFailure::Quota, ReadFailure::Cache] {
        for interrupt in [ReadFailure::Unreachable, ReadFailure::Stopped] {
            let failure = read_failure_with_held_storage(interrupt, Some(held));
            assert_eq!(
                read_end(Err(failure), false, true, true),
                ReadEnd::Failed(held)
            );
        }
    }
}

fn progress(completed: u64, generation: u64) -> CatalogueProgress {
    let id = |text: &str| Id::new(text).unwrap();
    CatalogueProgress {
        scope: Scope::new(
            id("receiver"),
            id("origin"),
            id("stream"),
            id("incarnation"),
            id("schema"),
            id("epoch"),
        ),
        completed,
        generation,
        active: None,
    }
}

/// A cache whose catalogue progress is at the head but which notes no
/// finished walk there is walked: an earlier walk was cut short after its
/// catalogue pass, and the conversations it did not reach may no longer be
/// granted. Only a walk noted at the same head and generation settles it.
#[test]
fn a_cache_without_the_walk_marker_is_walked_at_an_unchanged_head() {
    let saved = progress(7, 3);
    assert!(!settled(Some(&saved), None, 7), "no walk noted");
    assert!(
        !settled(Some(&saved), Some((6, 3)), 7),
        "walked at an older head"
    );
    assert!(
        !settled(Some(&saved), Some((7, 2)), 7),
        "walked before the catalogue was reset"
    );
    assert!(settled(Some(&saved), Some((7, 3)), 7));
    // The gateway's head moved on: walk, whatever was noted.
    assert!(!settled(Some(&saved), Some((7, 3)), 8));
    assert!(!settled(None, Some((7, 3)), 7), "no progress at all");
}

/// Only a walk that finished is noted, and one whose note cannot be written
/// fails as the cache's failure, so it is backed off, not walked again at
/// once: the note is what the next read settles on.
#[test]
fn a_marker_that_cannot_be_written_fails_the_read() {
    assert_eq!(walked(true, || Ok(())), Ok(true));
    assert_eq!(
        walked(true, || Err(CacheError::Unavailable)),
        Err(ReadFailure::Cache)
    );
    assert_eq!(
        walked(true, || Err(CacheError::Quota)),
        Err(ReadFailure::Quota)
    );
    // An incomplete walk notes nothing.
    assert_eq!(
        walked(false, || panic!("an incomplete walk is never noted")),
        Ok(false)
    );
}

/// A read withdraws at most as many conversations as its caller allows, so
/// the evidence one read leaves stays bounded; it then ends incomplete, and
/// the next read withdraws the rest.
#[test]
fn a_read_withdraws_at_most_its_cap_and_ends_incomplete() {
    let mut scripted = Scripted::new(vec![
        ("a", Ok(Conversation::Withdrawn)),
        ("b", Ok(Conversation::Read { complete: true })),
        ("c", Ok(Conversation::Withdrawn)),
        ("d", Ok(Conversation::Withdrawn)),
    ]);
    let mut withdrawn = vec!["earlier".to_owned()];
    let ids = scripted.ids();
    assert_eq!(
        read_each(ids, None, 2, &mut scripted, &mut withdrawn),
        Ok(false)
    );
    assert_eq!(withdrawn, ["earlier", "a", "c"]);
    assert_eq!(scripted.asked.len(), 3, "d is left for the next read");
}

fn report(complete: bool) -> ReadReport {
    ReadReport {
        moved: true,
        complete,
        conversations: 1,
    }
}

#[test]
fn a_kept_page_is_announced_only_for_the_failures_that_leave_it() {
    let kept = |failure| retained_page(&Err(failure), true);
    assert!(kept(ReadFailure::Quota));
    assert!(kept(ReadFailure::Cache));
    assert!(kept(ReadFailure::Unreachable));
    assert!(kept(ReadFailure::Away));
    assert!(!kept(ReadFailure::Stopped));
    assert!(!kept(ReadFailure::CacheDamaged));
    assert!(!retained_page(&Err(ReadFailure::Quota), false));
    assert!(!retained_page(&Ok(report(true)), true));
}

#[test]
fn a_read_its_budget_cut_short_counts_only_if_it_saved_something() {
    for cut in [ReadFailure::Stopped, ReadFailure::Unreachable] {
        // Saved something: incomplete, and the next read carries on.
        assert_eq!(read_end(Err(cut), false, true, true), ReadEnd::Incomplete);
        // Saved nothing: the peer did not answer in time.
        assert_eq!(
            read_end(Err(cut), false, true, false),
            ReadEnd::Failed(ReadFailure::Unreachable)
        );
    }
    // A walk the budget stopped before any conversation, having saved nothing.
    assert_eq!(
        read_end(Ok(report(false)), false, true, false),
        ReadEnd::Failed(ReadFailure::Unreachable)
    );
    assert_eq!(
        read_end(Ok(report(false)), false, true, true),
        ReadEnd::Read(report(false))
    );
    // Unreachable before the budget was spent is unreachable, not masked.
    assert_eq!(
        read_end(Err(ReadFailure::Unreachable), false, false, true),
        ReadEnd::Failed(ReadFailure::Unreachable)
    );
    // A stop is a stop, whatever the read saw first.
    assert_eq!(
        read_end(Err(ReadFailure::Unreachable), true, true, true),
        ReadEnd::Failed(ReadFailure::Stopped)
    );
    // Up to date is synced, saved or not.
    assert_eq!(
        read_end(Ok(report(true)), false, true, false),
        ReadEnd::Read(report(true))
    );
    // Other failures pass as they are.
    assert_eq!(
        read_end(Err(ReadFailure::Quota), false, true, true),
        ReadEnd::Failed(ReadFailure::Quota)
    );
}

/// A stop reaches a read blocked on a silent peer within one slice, by the
/// flag alone: as on Windows, where shutting the socket from another thread
/// does not wake a blocked receive. The wait the caller set is far longer.
#[test]
fn a_stop_ends_a_blocked_read_without_shutting_its_socket() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    // Accepted and silent.
    let (_held, _) = listener.accept().unwrap();
    let stop = ReadStop::new();
    let reading = std::thread::spawn({
        let stop = stop.clone();
        move || {
            let handle = stop.register(&Arc::new(()), &stream).unwrap();
            let mut socket = Socket::new(stream, stop, handle);
            socket.read_timeout(Duration::from_secs(30)).unwrap();
            let started = std::time::Instant::now();
            let read = socket.read(&mut [0; 16]);
            (read.map_err(|error| error.kind()), started.elapsed())
        }
    });
    std::thread::sleep(STOP_SLICE * 4);
    // The flag only: no socket is shut.
    stop.stopped.store(true, Ordering::SeqCst);
    let (read, waited) = reading.join().unwrap();
    assert_eq!(read, Err(std::io::ErrorKind::ConnectionAborted));
    assert!(waited < Duration::from_secs(5), "{waited:?}");
}

/// A wait with no stop still lasts as long as the caller set, slice by
/// slice, and ends as the operating system's timeout would.
#[test]
fn a_sliced_wait_lasts_as_long_as_the_caller_set() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (_held, _) = listener.accept().unwrap();
    let stop = ReadStop::new();
    let handle = stop.register(&Arc::new(()), &stream).unwrap();
    let mut socket = Socket::new(stream, stop, handle);
    socket.read_timeout(STOP_SLICE * 5).unwrap();
    let started = std::time::Instant::now();
    let kind = socket.read(&mut [0; 16]).unwrap_err().kind();
    assert!(matches!(
        kind,
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
    ));
    assert!(
        started.elapsed() >= STOP_SLICE * 4,
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn uncertain_cache_commit_is_distinct_from_a_pre_effect_failure() {
    assert_eq!(
        cache_failure(&CacheError::Uncertain),
        ReadFailure::CacheUncertain
    );
    assert_eq!(cache_failure(&CacheError::Unavailable), ReadFailure::Cache);
    assert!(!holds_back(ReadFailure::CacheUncertain));
}

/// A monotonic clock the test moves by hand.
struct Moved(std::sync::atomic::AtomicU64);
impl MonotonicClock for Moved {
    fn elapsed_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// A connect with a relay ends once the read's budget on the injected clock
/// is spent, though neither dial has answered and their own deadlines, on
/// the system clock, are far off.
#[test]
fn a_relayed_connect_ends_when_the_injected_budget_is_spent() {
    // A relay that takes the connection and never answers it.
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let clock = Arc::new(Moved(std::sync::atomic::AtomicU64::new(0)));
    let ending = Arc::new(Stopping::new(ReadStop::new(), clock.clone(), 1_000));
    let connector = StoppableConnector {
        ending,
        relay: Some(RelayRoute {
            address: RelayAddress::try_from(silent.local_addr().unwrap().to_string()).unwrap(),
            key: [3; 32],
        }),
        offline: Arc::default(),
    };
    let started = std::time::Instant::now();
    let ended = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(100));
            clock.0.store(1_000, Ordering::SeqCst);
        });
        // Port 0 is never a listener's, so the direct dial is refused and
        // the relay leg starts at once.
        connector.connect(
            Some(SocketAddr::from(([127, 0, 0, 1], 0))),
            Duration::from_secs(30),
        )
    });
    let Err(error) = ended else {
        panic!("a silent relay joined nothing");
    };
    assert_eq!(error.kind(), std::io::ErrorKind::ConnectionAborted);
    assert!(started.elapsed() < Duration::from_secs(15));
}

/// Issue #266, R3: a read that never reached its gateway is `Away` only when
/// its relay said the gateway is not registered with it; every other end,
/// a busy gateway's `NoAnswer` included, is reported as before.
#[test]
fn a_read_is_away_only_when_its_relay_said_the_gateway_is_offline() {
    let unreachable = ReadEnd::Failed(ReadFailure::Unreachable);
    assert_eq!(
        away(unreachable.clone(), true),
        ReadEnd::Failed(ReadFailure::Away)
    );
    assert_eq!(away(unreachable.clone(), false), unreachable);
    for end in [
        ReadEnd::Read(report(true)),
        ReadEnd::Incomplete,
        ReadEnd::Failed(ReadFailure::Refused),
        ReadEnd::Failed(ReadFailure::Stopped),
    ] {
        assert_eq!(away(end.clone(), true), end);
    }
}

/// A monotonic clock that never moves, so no budget runs out.
struct Still;
impl MonotonicClock for Still {
    fn elapsed_ms(&self) -> u64 {
        0
    }
}

/// A relay that takes one `Connect` and answers `answer`.
fn answering_relay(answer: RelayFrame) -> (RelayAddress, std::thread::JoinHandle<()>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = RelayAddress::try_from(listener.local_addr().unwrap().to_string()).unwrap();
    let serving = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        nessa_protocol::relay::read_frame(&mut stream).unwrap();
        stream.write_all(&answer.encode()).unwrap();
    });
    (address, serving)
}

/// The connector notes the relay's `Offline` whichever way the race ends,
/// does not take a busy gateway's `NoAnswer` for it, and clears it once a
/// connect succeeds.
#[test]
fn the_connector_notes_a_relay_offline_and_a_connect_clears_it() {
    let refused = SocketAddr::from(([127, 0, 0, 1], 0));
    let connector = |address: RelayAddress, offline: &Arc<AtomicBool>| StoppableConnector {
        ending: Arc::new(Stopping::new(ReadStop::new(), Arc::new(Still), u64::MAX)),
        relay: Some(RelayRoute {
            address,
            key: [9; 32],
        }),
        offline: offline.clone(),
    };
    for (answer, noted) in [(RelayFrame::Offline, true), (RelayFrame::NoAnswer, false)] {
        let offline = Arc::new(AtomicBool::new(false));
        let (address, serving) = answering_relay(answer.clone());
        assert!(connector(address, &offline)
            .connect(Some(refused), Duration::from_secs(5))
            .is_err());
        serving.join().unwrap();
        assert_eq!(offline.load(Ordering::SeqCst), noted, "{answer:?}");
    }

    let offline = Arc::new(AtomicBool::new(true));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let unused = RelayAddress::try_from("127.0.0.1:9".to_owned()).unwrap();
    connector(unused, &offline)
        .connect(Some(listener.local_addr().unwrap()), Duration::from_secs(5))
        .unwrap();
    assert!(!offline.load(Ordering::SeqCst));
}

/// `dial_gateway`: an address that is not `host:port`, or a pin beside a
/// relay that is not a key, is said as such before any route is tried, rather than hidden behind the relay's answer;
/// a refused direct dial goes on to the relay, whose `Offline` it carries;
/// and without a relay it is the direct dial alone.
#[test]
fn dial_gateway_says_a_bad_address_and_carries_the_relays_answer() {
    let pin = NativeIdentity::generate(&mut nessa_auth::adapters::pairing::OsEntropy)
        .unwrap()
        .public_spki();
    let unused = RelayAddress::try_from("127.0.0.1:9".to_owned()).unwrap();
    for address in ["no-port", ":7443", "gw:port", "::1"] {
        let refused = dial_gateway(address, Some((&unused, &pin)), None, Duration::from_secs(5))
            .expect_err("not an address");
        assert_eq!(
            refused.kind(),
            std::io::ErrorKind::InvalidInput,
            "{address}"
        );
    }

    let not_a_key = dial_gateway(
        "127.0.0.1:0",
        Some((&unused, &[0; 44])),
        None,
        Duration::from_secs(5),
    )
    .expect_err("a pin that is not a key");
    assert_eq!(not_a_key.kind(), std::io::ErrorKind::InvalidInput);

    let (relay, serving) = answering_relay(RelayFrame::Offline);
    let offline = dial_gateway(
        "127.0.0.1:0",
        Some((&relay, &pin)),
        None,
        Duration::from_secs(5),
    )
    .expect_err("nothing listens at the gateway's address");
    serving.join().unwrap();
    assert_eq!(RelayRefusal::carried(&offline), Some(RelayRefusal::Offline));

    let direct = dial_gateway("127.0.0.1:0", None, None, Duration::from_secs(5))
        .expect_err("nothing listens at the gateway's address");
    // Refused on Unix, an unusable address on Windows: either way not this
    // side's own setup, so a caller dials again.
    assert_ne!(direct.kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(RelayRefusal::carried(&direct), None);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let connected = dial_gateway(&address.to_string(), None, None, Duration::from_secs(5)).unwrap();
    assert_eq!(connected.peer_addr().unwrap(), address);
}

#[test]
fn one_shot_exits_release_only_their_own_shared_stop_sockets() {
    use crate::read_only_sync::infrastructure::gateway::tests::session::{peer, send};
    use nessa_product_values::shapes::SessionCloseReason;
    use nessa_product_values::shapes::SessionTermination;
    use nessa_protocol::product::passive_read::wire_scope;
    use nessa_protocol::protocol::{EventFrame, OutgoingMessage, RequestFrame, ResponseFrame};
    use serde_json::json;
    struct Wall;
    impl WallClock for Wall {
        fn unix_milliseconds(&self) -> u64 {
            123_000
        }
    }
    struct Time(Instant);
    impl MonotonicClock for Time {
        fn elapsed_ms(&self) -> u64 {
            self.0.elapsed().as_millis() as u64
        }
    }
    let clocks = (
        Arc::new(Wall) as Arc<dyn WallClock>,
        Arc::new(Time(Instant::now())) as Arc<dyn MonotonicClock>,
    );
    let stop = ReadStop::new();
    // A separate live operation shares cancellation with each one-shot below.
    // No background thread or timing race is needed to hold its socket open.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut sibling_socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (mut sibling_peer, _) = listener.accept().unwrap();
    sibling_peer
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let sibling = Stopping::new(stop.clone(), clocks.1.clone(), u64::MAX);
    sibling.register(&sibling_socket).unwrap();

    for success in [true, false, true] {
        let conversation = ConversationId::new("8e024fc9-0c9d-4952-8427-bcb2b3b07f8f").unwrap();
        let scope = Scope::new(
            Id::new("receiver").unwrap(),
            Id::new("gateway").unwrap(),
            Id::new(conversation.to_string()).unwrap(),
            Id::new("incarnation").unwrap(),
            nessa_session_records::physical_record_schema(),
            Id::new("epoch-3").unwrap(),
        );
        let (endpoint, server) = peer(move |socket| {
            while let Some(text) = socket.read_text() {
                let reading = RequestFrame::decode(&text).unwrap();
                assert_eq!(
                    reading.method,
                    nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD
                );
                if success {
                    send(
                        socket,
                        OutgoingMessage::Response(
                            ResponseFrame::success(
                                &reading.id,
                                &json!({"scope":wire_scope(&scope),"head":"0"}),
                            )
                            .unwrap(),
                        ),
                    );
                } else {
                    send(
                        socket,
                        OutgoingMessage::Event(
                            EventFrame::push(
                                nessa_product_values::events::SESSION_TERMINATED,
                                &SessionTermination {
                                    code: SessionCloseReason::ProtocolIncompatible,
                                    retryable: false,
                                    retry_after_ms: None,
                                },
                                0,
                                0,
                            )
                            .unwrap(),
                        ),
                    );
                    break;
                }
            }
        });

        let mut invalid = endpoint.reader_access();
        invalid.receiver = "";
        assert_eq!(
            RetainedCache::open_without_replicating(
                invalid,
                &conversation,
                &stop,
                Duration::from_secs(10),
                FOLLOW_KEEP_MIN,
                &clocks,
            ),
            Err(ReadFailure::Protocol),
        );
        assert_eq!(stop.lock().len(), 1, "early refusal preserves the sibling");
        let result = RetainedCache::open_without_replicating(
            endpoint.reader_access(),
            &conversation,
            &stop,
            Duration::from_secs(10),
            FOLLOW_KEEP_MIN,
            &clocks,
        );
        assert_eq!(
            result,
            if success {
                Ok(())
            } else {
                Err(ReadFailure::Protocol)
            }
        );
        assert_eq!(
            stop.lock().len(),
            1,
            "one-shot exit releases its own registrations, not its sibling's",
        );
        sibling_socket.write_all(b"a").unwrap();
        let mut byte = [0];
        sibling_peer.read_exact(&mut byte).unwrap();
        assert_eq!(byte, *b"a");
        server.join().unwrap();
    }
    stop.stop();
    assert!(stop.lock().is_empty());
    assert_eq!(
        sibling_peer.read(&mut [0]).unwrap(),
        0,
        "shared stop still physically shuts down the surviving sibling"
    );
    drop(sibling);
}

#[test]
fn scoped_stop_registration_drop_and_late_registration_keep_their_owners() {
    struct Time;
    impl MonotonicClock for Time {
        fn elapsed_ms(&self) -> u64 {
            0
        }
    }
    let stop = ReadStop::new();
    let clock: Arc<dyn MonotonicClock> = Arc::new(Time);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let first_socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (_first_peer, _) = listener.accept().unwrap();
    let second_socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (mut second_peer, _) = listener.accept().unwrap();
    second_peer
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let first = Stopping::new(stop.clone(), clock.clone(), u64::MAX);
    let second = Stopping::new(stop.clone(), clock.clone(), u64::MAX);
    first.register(&first_socket).unwrap();
    second.register(&second_socket).unwrap();
    assert_eq!(stop.lock().len(), 2);
    first.release(); // Explicit close and later drop are idempotent and scoped.
    assert_eq!(stop.lock().len(), 1);
    drop(first);
    assert_eq!(stop.lock().len(), 1);
    stop.stop();
    assert_eq!(second_peer.read(&mut [0]).unwrap(), 0);
    drop(second);
    assert!(stop.lock().is_empty());
    let late_socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (mut late_peer, _) = listener.accept().unwrap();
    late_peer
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let late = Stopping::new(stop.clone(), clock, u64::MAX);
    late.register(&late_socket).unwrap();
    assert_eq!(late_peer.read(&mut [0]).unwrap(), 0);
    assert!(stop.lock().is_empty());
}

struct FixedWall;
impl WallClock for FixedWall {
    fn unix_milliseconds(&self) -> u64 {
        1_000
    }
}

fn open_cache(clock: Arc<dyn MonotonicClock>) -> (tempfile::TempDir, RetainedCache) {
    let root = tempfile::tempdir().unwrap();
    let private = root.path().join("cache");
    nessa_local_storage::create_directory(&private).unwrap();
    let cache =
        RetainedCache::open(&private.join("cache.sqlite3"), Arc::new(FixedWall), clock).unwrap();
    (root, cache)
}

#[cfg(feature = "joined-record-pilot")]
#[tokio::test]
async fn a_warm_focused_read_asks_for_records_before_refreshing_catalogue_pages() {
    warm_focused_read(FocusedReadCase::Complete).await;
}

#[cfg(feature = "joined-record-pilot")]
#[tokio::test]
async fn a_catalogue_refresh_continues_only_when_the_record_refusal_keeps_its_connection() {
    for method in [
        nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD,
        nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_PAGE,
    ] {
        for refusal in [
            RecordReadErrorCode::SourcePreparing,
            RecordReadErrorCode::WrongOwner,
            RecordReadErrorCode::Forbidden,
        ] {
            warm_focused_read(FocusedReadCase::Refused(method, refusal)).await;
        }
    }
}

#[cfg(feature = "joined-record-pilot")]
#[tokio::test]
async fn a_focused_cache_error_outlasts_a_catalogue_disconnect() {
    warm_focused_read(FocusedReadCase::CatalogueInterrupted {
        budget_expired: false,
    })
    .await;
}

#[cfg(feature = "joined-record-pilot")]
#[tokio::test]
async fn a_focused_cache_error_outlasts_the_catalogue_budget_after_a_page_commits() {
    warm_focused_read(FocusedReadCase::CatalogueInterrupted {
        budget_expired: true,
    })
    .await;
}

#[cfg(feature = "joined-record-pilot")]
#[derive(Clone, Copy)]
enum FocusedReadCase {
    Complete,
    Refused(&'static str, RecordReadErrorCode),
    CatalogueInterrupted { budget_expired: bool },
}

#[cfg(feature = "joined-record-pilot")]
async fn warm_focused_read(case: FocusedReadCase) {
    use crate::read_only_sync::infrastructure::{
        cache::fixtures::{plan, source_long_pending_records, source_records},
        gateway::tests::session::{connect, peer, request, send, PeerSocket},
    };
    use nessa_auth::domain::{OrganizationId, Owner, PrincipalId};
    use nessa_product_codecs::record_read::{decode_page_request, encode_page};
    use nessa_protocol::product::passive_read::wire_scope;
    use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, ResponseFrame};
    use nessa_session_view::domain::{
        conversation_catalogue_schema, conversation_catalogue_stream,
    };
    use nessa_sync::replication::{
        application::ReplicaStore,
        catalogue::CatalogueStore,
        domain::{Page, Record},
    };
    use serde_json::{json, Value};
    use std::sync::mpsc;

    fn respond(socket: &mut PeerSocket, ask: &RequestFrame, body: Value) {
        send(
            socket,
            OutgoingMessage::Response(ResponseFrame::success(&ask.id, &body).unwrap()),
        );
    }

    fn answer_record_head(socket: &mut PeerSocket, scope: &Scope, head: u64) {
        let ask = request(socket);
        assert_eq!(
            ask.method,
            nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD
        );
        respond(
            socket,
            &ask,
            json!({"scope": wire_scope(scope), "head": head.to_string()}),
        );
    }

    fn answer_page(socket: &mut PeerSocket, after: u64, record: Record) {
        let ask = request(socket);
        assert_eq!(
            ask.method,
            nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_PAGE
        );
        let requested =
            decode_page_request(&serde_json::from_value(ask.params["request"].clone()).unwrap())
                .unwrap();
        assert_eq!(requested.after, after);
        let text = encode_page(
            &ask.id,
            &requested,
            Page {
                request: requested.clone(),
                records: vec![record],
            },
        )
        .unwrap();
        let reply: Value = serde_json::from_str(&text).unwrap();
        respond(socket, &ask, reply["payload"].clone());
    }

    let clock = Arc::new(Moved(std::sync::atomic::AtomicU64::new(0)));
    let (root, mut cache) = open_cache(clock.clone());
    let (source, mut records) = if matches!(case, FocusedReadCase::Refused(..)) {
        source_records(root.path()).await
    } else {
        source_long_pending_records(root.path()).await
    };
    let receiver = Id::new("receiver").unwrap();
    let origin = Id::new("gateway").unwrap();
    let epoch = Id::new("epoch-3").unwrap();
    let scope = Scope::new(
        receiver.clone(),
        origin.clone(),
        source.stream().clone(),
        source.incarnation().clone(),
        source.schema().clone(),
        epoch.clone(),
    );
    for record in &mut records {
        record.scope = scope.clone();
    }
    let head = records.last().unwrap().position;
    if !matches!(case, FocusedReadCase::Refused(..)) {
        assert!(head > 6);
    }
    cache
        .cache
        .apply(plan(&scope, 0, vec![records.remove(0)]))
        .unwrap();
    cache
        .cache
        .commit_grant_entries(
            receiver.as_str(),
            "grant-log:1",
            &[(
                scope.stream().as_str().to_owned(),
                false,
                Some("read".to_owned()),
                1,
            )],
        )
        .unwrap();
    let owner = Owner::person(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("owner").unwrap(),
    );
    let catalogue = Scope::new(
        receiver.clone(),
        origin,
        conversation_catalogue_stream(&owner),
        Id::new("catalogue-incarnation").unwrap(),
        conversation_catalogue_schema(),
        epoch,
    );
    CatalogueStore::begin(&mut cache.cache, &catalogue, None, 1).unwrap();
    let rule = FollowRule::new(vec![scope.stream().as_str().to_owned()], FOLLOW_KEEP_MAX).unwrap();
    let selection = GrantLiveSelection {
        scope: scope.clone(),
        lifetime: ReadStop::new(),
    };
    cache.select_live_grants(move || Some(selection.clone()));

    if matches!(case, FocusedReadCase::CatalogueInterrupted { .. }) {
        nessa_local_database::rusqlite::Connection::open(root.path().join("cache/cache.sqlite3"))
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER refuse_third_record BEFORE INSERT ON transcript_records
                 WHEN NEW.position = X'0000000000000003'
                 BEGIN SELECT RAISE(ABORT, 'injected write failure'); END;",
            )
            .unwrap();
    }

    let next_record = records.get(4).cloned();
    let first_scope = scope.clone();
    let catalogue_scope = catalogue.clone();
    let (endpoint, gateway) = peer(move |socket| {
        let first = request(socket);
        assert_eq!(
            first.method,
            nessa_contract_sessions::methods::names::CONVERSATION_CATALOGUE_HEAD
        );
        respond(
            socket,
            &first,
            json!({"scope": wire_scope(&catalogue), "head":"2"}),
        );
        match case {
            FocusedReadCase::Refused(method, error) => {
                if method == nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_PAGE {
                    answer_record_head(socket, &first_scope, head);
                }
                let failed = request(socket);
                assert_eq!(failed.method, method);
                send(
                    socket,
                    OutgoingMessage::Response(ResponseFrame::failure(
                        &failed.id,
                        error.as_str(),
                        "one conversation",
                    )),
                );
                if error == RecordReadErrorCode::Forbidden {
                    assert!(socket.read_text().is_none());
                    return;
                }
            }
            FocusedReadCase::CatalogueInterrupted { budget_expired } => {
                for (after, record) in (1..=2).zip(records) {
                    answer_record_head(socket, &first_scope, head);
                    answer_page(socket, after, record);
                }
                let metadata = request(socket);
                assert_eq!(
                    metadata.method,
                    nessa_contract_sessions::methods::names::CONVERSATION_CATALOGUE_HEAD
                );
                if budget_expired {
                    clock.0.store(5_000, Ordering::SeqCst);
                }
                return;
            }
            FocusedReadCase::Complete => {
                for (after, record) in (1..=4).zip(records) {
                    answer_record_head(socket, &first_scope, head);
                    answer_page(socket, after, record);
                }
            }
        }
        for _ in 0..2 {
            let metadata = request(socket);
            assert_eq!(
                metadata.method,
                nessa_contract_sessions::methods::names::CONVERSATION_CATALOGUE_HEAD
            );
            respond(
                socket,
                &metadata,
                json!({"scope": wire_scope(&catalogue), "head":"2"}),
            );
        }
        let manifest = request(socket);
        assert_eq!(
            manifest.method,
            nessa_contract_sessions::methods::names::CONVERSATION_CATALOGUE_MANIFEST
        );
        respond(
            socket,
            &manifest,
            json!({"request": manifest.params["request"], "entries": [], "hasMore": false}),
        );
        let metadata = request(socket);
        assert_eq!(
            metadata.method,
            nessa_contract_sessions::methods::names::CONVERSATION_CATALOGUE_HEAD
        );
        respond(
            socket,
            &metadata,
            json!({"scope": wire_scope(&catalogue), "head":"2"}),
        );
    });
    let (outcome, retained) = cache.read_followed(
        endpoint.reader_access(),
        FollowedRead {
            rule: &rule,
            recovering: true,
        },
        &ReadStop::new(),
        Duration::from_secs(5),
        16,
        &mut Vec::new(),
    );
    gateway.join().unwrap();
    let progress = CatalogueStore::progress(&mut cache.cache, &catalogue_scope)
        .unwrap()
        .unwrap();
    match case {
        FocusedReadCase::Refused(_, RecordReadErrorCode::Forbidden) => {
            assert_eq!(outcome, Err(ReadFailure::Refused));
            assert_eq!(progress.completed, 0);
        }
        FocusedReadCase::CatalogueInterrupted { .. } => {
            assert_eq!(outcome, Err(ReadFailure::Cache));
            assert!(retained);
            assert_eq!(progress.completed, 0);
        }
        _ => {
            assert!(outcome.unwrap().complete);
            assert_eq!(progress.completed, 1);
        }
    }
    assert_eq!(
        cache.cache.grant_place(receiver.as_str()).unwrap(),
        Some("grant-log:1".to_owned())
    );
    let advanced = cache.transcript_progress(&scope).unwrap().downloaded;
    match case {
        FocusedReadCase::Refused(..) => {
            assert_eq!(advanced, 1);
            return;
        }
        FocusedReadCase::CatalogueInterrupted { .. } => {
            assert_eq!(advanced, 2);
            return;
        }
        FocusedReadCase::Complete => assert_eq!(advanced, 5),
    }

    let conversation = ConversationId::new(scope.stream().as_str()).unwrap();
    let next_scope = scope.clone();
    let (release, wait) = mpsc::channel();
    let (endpoint, gateway) = peer(move |socket| {
        for _ in 0..4 {
            answer_record_head(socket, &next_scope, head);
        }
        answer_page(socket, 5, next_record.unwrap());
        wait.recv_timeout(Duration::from_secs(3)).unwrap();
    });
    let connection = GatewayConnection::new(connect(&endpoint));
    assert_eq!(
        cache.records_bounded(&connection, &receiver, 3, conversation, false, 1),
        Ok(Conversation::Read { complete: false }),
    );
    assert_eq!(cache.transcript_progress(&scope).unwrap().downloaded, 6);
    release.send(()).unwrap();
    gateway.join().unwrap();
}

#[test]
fn a_grant_follow_its_budget_cut_short_is_unreachable_and_a_stop_stays_stopped() {
    use crate::read_only_sync::infrastructure::gateway::tests::session::{
        answer_grant_follow, peer, tell_grants,
    };
    use nessa_auth::adapters::pairing::{NativeIdentity, OsEntropy};
    use std::sync::mpsc;

    let stop = ReadStop::new();
    stop.stop();
    let device = NativeIdentity::generate(&mut OsEntropy).unwrap();
    let (_root, mut cache) = open_cache(Arc::new(Still));
    let stopped = cache.follow_grants(
        ReaderAccess {
            role: ReaderRole::GrantedPeer,
            address: Some(SocketAddr::from(([127, 0, 0, 1], 1))),
            relay: None,
            identity: &device,
            pin: [7; 44],
            credential: "credential",
            receiver: "receiver",
            access_epoch: 3,
            client_id: "example",
        },
        &FollowRule::none(),
        &stop,
        Duration::from_secs(60),
        8,
        &mut Vec::new(),
        |_| {},
        |_| {},
    );
    assert_eq!(stopped.0, Err(ReadFailure::Stopped));

    let clock = Arc::new(Moved(std::sync::atomic::AtomicU64::new(0)));
    let (ready, heard) = mpsc::channel();
    let (endpoint, gateway) = peer(move |socket| {
        answer_grant_follow(socket).unwrap();
        let _ = ready.send(());
        while socket.read_text().is_some() {}
    });
    let ticking = clock.clone();
    let advancing = std::thread::spawn(move || {
        let _ = heard.recv_timeout(Duration::from_secs(15));
        ticking.0.store(60_000, Ordering::SeqCst);
    });
    let (_root, mut cache) = open_cache(clock);
    let unread = cache.follow_grants(
        endpoint.reader_access(),
        &FollowRule::none(),
        &ReadStop::new(),
        Duration::from_secs(10),
        8,
        &mut Vec::new(),
        |_| {},
        |_| {},
    );
    assert_eq!(unread.0, Err(ReadFailure::Unreachable));
    assert_eq!(cache.cache.grant_place("receiver").unwrap(), None);
    drop(cache);
    advancing.join().unwrap();
    gateway.join().unwrap();

    let conversation = "8e024fc9-0c9d-4952-8427-bcb2b3b07f8f";
    let clock = Arc::new(Moved(std::sync::atomic::AtomicU64::new(0)));
    let (ready, heard) = mpsc::channel();
    let (endpoint, gateway) = peer(move |socket| {
        answer_grant_follow(socket).unwrap();
        tell_grants(socket, "a:log:1", true, &[(conversation, Some("1"))]);
        let _ = ready.send(());
        while socket.read_text().is_some() {}
    });
    let ticking = clock.clone();
    let advancing = std::thread::spawn(move || {
        let _ = heard.recv_timeout(Duration::from_secs(15));
        ticking.0.store(60_000, Ordering::SeqCst);
    });
    let rule = FollowRule::new(vec![conversation.to_owned()], FOLLOW_KEEP_MAX).unwrap();
    let (_root, mut cache) = open_cache(clock);
    let copied = cache.follow_grants(
        endpoint.reader_access(),
        &rule,
        &ReadStop::new(),
        Duration::from_secs(10),
        8,
        &mut Vec::new(),
        |_| {},
        |_| {},
    );
    assert_eq!(copied.0, Err(ReadFailure::Unreachable));
    assert_eq!(cache.cache.grant_place("receiver").unwrap(), None);
    drop(cache);
    advancing.join().unwrap();
    gateway.join().unwrap();
}

#[test]
fn spec_follow_028_a_start_past_what_may_wait_keeps_no_place() {
    use crate::read_only_sync::infrastructure::gateway::tests::session::{
        answer_grant_follow, peer, send_follow,
    };

    use serde_json::json;

    let (endpoint, gateway) = peer(move |socket| {
        answer_grant_follow(socket).unwrap();
        for index in 0..6 {
            let mut frame = json!({
                "followId": "grants",
                "more": true,
                "change": {
                    "conversationId": format!("conversation-{index}"),
                    "grant": {"capabilities": "x".repeat(100_000), "policyRevision": "1"},
                },
            });
            if index == 0 {
                frame["whole"] = json!(true);
            }
            send_follow(socket, nessa_contract_desk::events::FOLLOWS_CHANGED, &frame);
        }
        while socket.read_text().is_some() {}
    });
    let (_root, mut cache) = open_cache(Arc::new(Still));
    let failed = cache.follow_grants(
        endpoint.reader_access(),
        &FollowRule::none(),
        &ReadStop::new(),
        Duration::from_secs(30),
        8,
        &mut Vec::new(),
        |_| {},
        |_| {},
    );
    assert_eq!(failed.0, Err(ReadFailure::Protocol));
    assert_eq!(cache.cache.grant_place("receiver").unwrap(), None);
    drop(cache);
    gateway.join().unwrap();
}

#[test]
fn focusing_live_with_backfill_trims_two_views_and_counts_the_pending_open() {
    use crate::read_only_sync::infrastructure::gateway::tests::session::{connect, peer, request};

    let mut peers = Vec::new();
    let mut chats = FollowedChats::default();
    let focused = "8e024fc9-0c9d-4952-8427-bcb2b3b07f8f";
    for conversation in [
        focused, "quiet-1", "quiet-2", "quiet-3", "quiet-4", "quiet-5",
    ] {
        let (endpoint, gateway) = peer(|socket| while socket.read_text().is_some() {});
        chats.adopt_view(conversation, connect(&endpoint));
        chats.views.last_mut().unwrap().pending = false;
        peers.push(gateway);
    }
    let (started, subscribed) = std::sync::mpsc::channel();
    let (opening, opening_peer) = peer(move |socket| {
        let asked = request(socket);
        assert_eq!(asked.method, "conversation.subscribe");
        started.send(()).unwrap();
        while socket.read_text().is_some() {}
    });
    std::thread::scope(|workers| {
        let stop = ReadStop::new();
        let ending = Arc::new(Stopping::new(stop.clone(), Arc::new(Still), u64::MAX));
        let mut chats = chats;
        chats.opening = Some(
            chat_open::PendingOpen::start(
                workers,
                opening.reader_access(),
                &ending,
                Arc::new(AtomicBool::new(false)),
                (focused.to_owned(), "read".to_owned(), 1),
                ConversationId::new(focused).unwrap(),
            )
            .unwrap(),
        );
        assert_eq!(
            chats.views.len() + 1,
            native_follow_chat_slots(false, false)
        );
        subscribed.recv_timeout(Duration::from_secs(3)).unwrap();
        let slots = native_follow_chat_slots(true, true);
        chats.trim_to_slots(slots, Some(focused));
        assert_eq!(chats.views.len() + 1, slots);
        assert!(chats.opening.is_some());
        assert!(chats.views.iter().any(|view| view.conversation == focused));
        assert!(!chats
            .views
            .iter()
            .any(|view| ["quiet-4", "quiet-5"].contains(&view.conversation.as_str())));
        stop.stop();
    });
    for gateway in peers {
        gateway.join().unwrap();
    }
    opening_peer.join().unwrap();
}

#[test]
fn spec_ndev_155_the_connector_without_a_direct_address_goes_through_the_relay_or_not_at_all() {
    let connector = |relay: Option<RelayAddress>| StoppableConnector {
        ending: Arc::new(Stopping::new(ReadStop::new(), Arc::new(Still), u64::MAX)),
        relay: relay.map(|address| RelayRoute {
            address,
            key: [9; 32],
        }),
        offline: Arc::new(AtomicBool::new(false)),
    };
    let (relay, serving) = answering_relay(RelayFrame::Joined);
    connector(Some(relay))
        .connect(None, Duration::from_secs(5))
        .unwrap();
    serving.join().unwrap();

    let (relay, serving) = answering_relay(RelayFrame::Offline);
    let offline = Arc::new(AtomicBool::new(false));
    let away = StoppableConnector {
        offline: offline.clone(),
        ..connector(Some(relay))
    };
    assert!(away.connect(None, Duration::from_secs(5)).is_err());
    serving.join().unwrap();
    assert!(offline.load(Ordering::SeqCst));

    let refused = connector(None).connect(None, Duration::from_secs(5));
    assert!(matches!(refused, Err(error) if error.kind() == std::io::ErrorKind::AddrNotAvailable));
}

#[test]
fn spec_follow_029_any_order_of_grants_and_copies_ends_with_what_is_held_now() {
    use crate::read_only_sync::infrastructure::cache::ReadOnlyCache;

    type Told = (String, bool, Option<String>, i64);
    const RECEIVER: &str = "receiver";
    const CHATS: [&str; 2] = ["a", "b"];

    #[derive(Clone, Copy)]
    enum Step {
        Toggle(usize),
        Change(usize),
        StartOver,
        CopyOne,
        CopyFindsNothing,
        Cut,
    }
    const STEPS: [Step; 8] = [
        Step::Toggle(0),
        Step::Toggle(1),
        Step::Change(0),
        Step::Change(1),
        Step::StartOver,
        Step::CopyOne,
        Step::CopyFindsNothing,
        Step::Cut,
    ];
    const LENGTH: u32 = 4;

    struct Run<'a> {
        store: &'a mut ReadOnlyCache,
        log: Vec<(usize, Option<i64>)>,
        told: usize,
        pending: Option<PendingGrant>,
        uncopied: [bool; 2],
    }

    impl Run<'_> {
        fn held(&self, chat: usize) -> Option<i64> {
            self.log
                .iter()
                .rev()
                .find(|(told, _)| *told == chat)
                .and_then(|(_, held)| *held)
        }

        fn change(&mut self, chat: usize, held: bool) {
            let place = i64::try_from(self.log.len()).unwrap() + 1;
            self.log.push((chat, held.then_some(place)));
        }

        fn row(&self, chat: usize) -> Told {
            let held = self.held(chat);
            let capabilities = held.map(|_| "read".to_owned());
            (
                CHATS[chat].to_owned(),
                held.is_none(),
                capabilities,
                held.unwrap_or(0),
            )
        }

        fn tell(&mut self, start: bool) {
            let changed = |chat: &usize| self.log[self.told..].iter().any(|(told, _)| told == chat);
            let chats: Vec<usize> = (0..CHATS.len())
                .filter(|chat| match start {
                    true => self.held(*chat).is_some(),
                    false => changed(chat),
                })
                .collect();
            let entries: Vec<Told> = chats.iter().map(|chat| self.row(*chat)).collect();
            self.told = self.log.len();
            for chat in 0..CHATS.len() {
                self.uncopied[chat] =
                    self.held(chat).is_some() && (self.uncopied[chat] || chats.contains(&chat));
            }
            self.store
                .withdraw_grant_entries(RECEIVER, start, &entries)
                .unwrap();
            let current = self.store.grant_present(RECEIVER).unwrap();
            for (chat, ..) in &current {
                let chat = CHATS.iter().position(|id| id == chat).unwrap();
                assert!(self.held(chat).is_some(), "a revoked chat stays");
            }
            let place = format!("log:{}", self.told);
            let earlier = self.pending.take();
            let frame = PendingGrant::stage(place, start, entries, &current, earlier);
            assert!(frame.entries.iter().all(|(_, removed, ..)| !removed));
            for (chat, id) in CHATS.iter().enumerate() {
                let copying =
                    |copy: &PendingGrantCopy| copy.grant.0 == *id && copy.status == CopyStop::More;
                assert!(
                    !self.uncopied[chat] || frame.copies.iter().any(copying),
                    "{id} is told and never copied"
                );
            }
            self.pending = Some(frame);
            self.finish();
        }

        fn copy(&mut self, found: bool) {
            let Some(frame) = &mut self.pending else {
                return;
            };
            let (index, copy) = frame.next_copy().unwrap();
            let chat = CHATS.iter().position(|id| *id == copy.grant.0).unwrap();
            frame.copied(
                index,
                if found {
                    CopyStop::Held
                } else {
                    CopyStop::Gone
                },
            );
            self.uncopied[chat] = false;
            if !found {
                self.change(chat, false);
                let row = self.row(chat);
                self.store
                    .withdraw_grant_entries(RECEIVER, false, &[row])
                    .unwrap();
            }
            self.finish();
        }

        fn finish(&mut self) {
            if let Some(frame) = self.pending.take_if(|frame| frame.next_copy().is_none()) {
                assert_eq!(self.uncopied, [false; 2], "a place kept before its copies");
                self.store
                    .commit_grant_entries(RECEIVER, &frame.place, &frame.entries)
                    .unwrap();
            }
        }
    }

    let (_root, mut cache) = open_cache(Arc::new(Still));
    for order in 0..STEPS.len().pow(LENGTH) {
        cache
            .cache
            .withdraw_grant_entries(RECEIVER, true, &[])
            .unwrap();
        cache
            .cache
            .commit_grant_entries(RECEIVER, "log:0", &[])
            .unwrap();
        let mut run = Run {
            store: &mut cache.cache,
            log: Vec::new(),
            told: 0,
            pending: None,
            uncopied: [false; 2],
        };
        run.change(0, true);
        run.tell(false);
        run.copy(true);
        let mut left = order;
        for _ in 0..LENGTH {
            let step = STEPS[left % STEPS.len()];
            left /= STEPS.len();
            match step {
                Step::Toggle(chat) => {
                    run.change(chat, run.held(chat).is_none());
                    run.tell(false);
                }
                Step::Change(chat) => {
                    if run.held(chat).is_some() {
                        run.change(chat, true);
                        run.tell(false);
                    }
                }
                Step::StartOver => run.tell(true),
                Step::CopyOne => run.copy(true),
                Step::CopyFindsNothing => run.copy(false),
                Step::Cut => {
                    run.pending = None;
                    run.uncopied = [false; 2];
                    let kept = run.store.grant_place(RECEIVER).unwrap().unwrap();
                    run.told = kept.strip_prefix("log:").unwrap().parse().unwrap();
                    run.tell(false);
                }
            }
        }
        while run.pending.is_some() {
            run.copy(true);
        }
        run.tell(false);
        let now: Vec<_> = (0..CHATS.len())
            .filter_map(|chat| Some((CHATS[chat].to_owned(), "read".to_owned(), run.held(chat)?)))
            .collect();
        let present = run.store.grant_present(RECEIVER).unwrap();
        assert_eq!(present, now, "order {order}");
        let kept = run.store.grant_place(RECEIVER).unwrap();
        assert_eq!(
            kept,
            Some(format!("log:{}", run.log.len())),
            "order {order}"
        );
    }
}
