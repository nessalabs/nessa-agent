use std::sync::{atomic::Ordering, Arc, Mutex as StdMutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_sign_in::application::SignIns as _;
use nessa_auth_ports::application::ports::Clock;
use nessa_cloud_client::{stand_in::Fault, DeviceToken};
use nessa_timer::OsEntropy;
use nessa_vault::{
    application::{Caller as VaultCaller, Clock as VaultClock, ObservationClock, Vault},
    domain::Passphrase,
    infrastructure::{EncryptedFileVault, FileAudit},
};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use url::Url;

use super::seat::{caller, Seat, DEVICE, GENERATION};
use crate::nessa_cloud::{
    application::{
        CloudAuditEvent, CloudCallbackListener, CloudCallbackPage, CloudCallbackQuery,
        CloudConnectionWatcher, CloudDeparture, CloudEndCause, CloudError, CloudSignInStore,
        CloudSignInView, CloudSignIns, CloudStatusView, ConnectionParts, Departing,
        DeviceIdentities, NessaCloudConnections, StoreError,
    },
    domain::{
        CloudAccount, CloudSignIn, ConnectEnd, KeptSignIns, News, MAX_ACCOUNT_BYTES,
        MAX_EMAIL_BYTES, MAX_NAME_BYTES,
    },
    infrastructure::{
        parse_callback_form, DurableNessaCloudAudit, LoopbackCloudCallbacks, NessaCloudConfig,
        NessaCloudVaultAccess, VaultDeviceIdentities, VaultSignIns,
    },
};

fn account(person: &str) -> CloudAccount {
    let name = format!("Name of {person}");
    let email = format!("{person}@example.com");
    CloudAccount::of(person, Some(name), Some(email))
}

fn failed(cause: ConnectEnd) -> CloudStatusView {
    let run = None;
    CloudStatusView::Disconnected {
        sign_in: Some(CloudSignInView::Failed { cause, run }),
    }
}

fn asked(page: &Url, name: &str) -> String {
    let mut fields = page.query_pairs();
    let found = fields.find(|(field, _)| field == name);
    found.expect("the page is told this").1.into_owned()
}

#[tokio::test]
async fn spec_ncloud_001_an_answer_counts_only_for_the_sign_in_that_asked() {
    let seat = Seat::new();
    let earlier = seat.asks("owner").await;
    let page = seat.asks("owner").await;
    assert_ne!(asked(&earlier, "state"), asked(&page, "state"));
    assert_ne!(
        asked(&earlier, "answerSealing"),
        asked(&page, "answerSealing")
    );
    let late = seat.answer("maya", &earlier);
    let heard = seat.callbacks.hears(late.clone()).await;
    assert_eq!(heard, Some(CloudCallbackPage::Failed));
    assert_eq!(
        seat.finishes("maya", &page).await,
        CloudCallbackPage::Connected,
        "an answer for another sign-in ends nothing"
    );

    let page = seat.asks("owner").await;
    let relabelled = CloudCallbackQuery {
        state: Some(asked(&page, "state")),
        ..late
    };
    let heard = seat.callbacks.hears(relabelled).await;
    assert_eq!(heard, Some(CloudCallbackPage::Failed));
    let status = seat.connections.status().await.unwrap();
    let CloudStatusView::Connected { account, sign_in } = status else {
        panic!("maya is still signed in");
    };
    assert_eq!(account.id(), "maya");
    let (cause, run) = (ConnectEnd::Rejected, None);
    assert_eq!(sign_in, Some(CloudSignInView::Failed { cause, run }));
}

#[tokio::test]
async fn spec_ncloud_001_the_page_learns_who_asks_and_nothing_secret() {
    let seat = Seat::new();
    let page = seat.asks("owner").await;
    assert_eq!(page.origin().ascii_serialization(), "https://web.example");
    assert_eq!(page.path(), "/device");
    assert_eq!(asked(&page, "device"), DEVICE);
    assert_eq!(asked(&page, "kind"), "computer");
    assert_eq!(asked(&page, "name"), "Ada’s MacBook Pro");
    let back = asked(&page, "returnTo");
    assert_eq!(back, "http://localhost:45123/nessa-cloud/callback");
    assert_eq!(page.query_pairs().count(), 8);
    assert!(seat.service.sent().is_empty());

    *seat.machine.0.lock().unwrap() = None;
    let unnamed = seat.asks("owner").await;
    assert!(!asked(&unnamed, "name").is_empty());
}

#[tokio::test]
async fn spec_ncloud_002_a_sign_in_is_saved_and_recorded() {
    let seat = Seat::new();
    let token = seat.signs_in("maya").await;
    assert_eq!((token.account(), token.device()), ("maya", DEVICE));
    let kept = seat.kept.now();
    assert_eq!(kept.current().unwrap().signed_in_by, "principal_owner");
    assert_eq!(kept.to_end(), []);
    assert_eq!(
        seat.connections.status().await.unwrap(),
        CloudStatusView::Connected {
            account: account("maya"),
            sign_in: None
        }
    );
    let account = account("maya");
    assert_eq!(
        seat.audit.events(),
        [
            CloudAuditEvent::ConnectRequested,
            CloudAuditEvent::Connected { account }
        ]
    );
}

#[tokio::test]
async fn spec_ncloud_002_a_name_that_cannot_be_read_holds_nothing_up() {
    let seat = Seat::at(axum::Router::new());
    seat.signs_in("maya").await;
    let account = CloudAccount::of("maya", None, None);
    assert_eq!(
        seat.connections.status().await.unwrap(),
        CloudStatusView::Connected {
            account,
            sign_in: None
        }
    );
}

#[tokio::test]
async fn spec_ncloud_002_each_way_not_to_sign_in_says_why() {
    let no = |error: &str| CloudCallbackQuery {
        error: Some(error.into()),
        ..CloudCallbackQuery::default()
    };
    for (answer, end) in [
        (no("access_denied"), ConnectEnd::Denied),
        (no("invalid_request"), ConnectEnd::Rejected),
        (CloudCallbackQuery::default(), ConnectEnd::Rejected),
    ] {
        let seat = Seat::new();
        let page = seat.asks("owner").await;
        let state = Some(asked(&page, "state"));
        let answer = CloudCallbackQuery { state, ..answer };
        let heard = seat.callbacks.hears(answer).await;
        assert_eq!(heard, Some(CloudCallbackPage::Failed));
        assert_eq!(seat.connections.status().await.unwrap(), failed(end));
        let cause = CloudEndCause::BrowserAnswered;
        let ended = CloudAuditEvent::ConnectEnded { end, cause };
        assert_eq!(seat.audit.events().last(), Some(&ended));
    }
    for fault in [Fault::NeverLeaves, Fault::LosesTheRequest] {
        let seat = Seat::new();
        let page = seat.asks("owner").await;
        seat.service.next([fault]);
        let heard = seat.finishes("maya", &page).await;
        assert_eq!(heard, CloudCallbackPage::Failed);
        let status = seat.connections.status().await.unwrap();
        assert_eq!(status, failed(ConnectEnd::CloudUnreachable));
    }
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_002_a_browser_that_never_comes_back_ends_the_sign_in() {
    let seat = Seat::new();
    let page = seat.asks("owner").await;
    tokio::time::sleep(Duration::from_secs(10 * 60 + 1)).await;
    let status = seat.connections.status().await.unwrap();
    assert_eq!(status, failed(ConnectEnd::Expired));
    let late = seat.answer("maya", &page);
    assert_eq!(seat.callbacks.hears(late).await, None);
    assert_eq!(seat.kept.person(), None);
}

#[tokio::test]
async fn spec_ncloud_002_a_vault_that_locked_meanwhile_keeps_nobody_signed_in() {
    let seat = Seat::new();
    let page = seat.asks("owner").await;
    seat.access.unlocks(GENERATION + 1);
    let heard = seat.finishes("maya", &page).await;
    assert_eq!(heard, CloudCallbackPage::Failed);
    let saved = seat.kept.entries.lock().unwrap().clone();
    assert!(saved.values().all(|kept| kept.current().is_none()));
    let status = seat.connections.status().await.unwrap();
    assert_eq!(status, CloudStatusView::Disconnected { sign_in: None });
    seat.access.locks();
    let status = seat.connections.status().await.unwrap();
    assert_eq!(status, CloudStatusView::Locked);
    let asked = seat.connections.start_sign_in(caller("owner")).await;
    assert_eq!(asked, Err(CloudError::VaultLocked));
    let left = seat.connections.disconnect(caller("owner")).await;
    assert_eq!(left, Err(CloudError::VaultLocked));
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_006_a_sign_in_nobody_wants_any_more_is_given_back() {
    let seat = Arc::new(Seat::new());
    let page = seat.asks("owner").await;
    seat.service.next([Fault::None, Fault::Hangs]);
    let answer = seat.answer("maya", &page);
    let finishing = tokio::spawn({
        let seat = seat.clone();
        async move { seat.callbacks.hears(answer).await }
    });
    while seat.service.devices_of("maya").is_empty() {
        tokio::task::yield_now().await;
    }
    let cancelled = seat.connections.cancel_sign_in(caller("owner")).await;
    assert_eq!(
        cancelled.unwrap(),
        CloudStatusView::Disconnected { sign_in: None }
    );
    let _ = finishing.await;
    while seat.kept.now().to_end().is_empty() && seat.people_at_the_service(&["maya"]) == [1] {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    seat.connections.ends_what_is_left().await;
    assert_eq!(seat.people_at_the_service(&["maya"]), [0]);
    assert_eq!(seat.kept.person(), None);
    assert!(seat.kept.now().is_empty());
}

#[tokio::test]
async fn spec_devrun_008_a_sign_in_that_could_not_be_kept_names_its_run() {
    for (is_full, end) in [
        (true, ConnectEnd::StoreUnavailable),
        (false, ConnectEnd::AuditUnavailable),
    ] {
        let seat = Seat::new();
        let run = nessa_telemetry::Run::here();
        let page = run.carry(seat.asks("owner")).await;
        if is_full {
            seat.kept.saves_no_more(StoreError::Unavailable);
        } else {
            seat.audit.fail_connected.store(true, Ordering::SeqCst);
        }
        let heard = seat.finishes("maya", &page).await;
        assert_eq!(heard, CloudCallbackPage::Failed);
        let (cause, named) = (end, Some(run.id()));
        assert_eq!(
            seat.connections.status().await.unwrap(),
            CloudStatusView::Disconnected {
                sign_in: Some(CloudSignInView::Failed { cause, run: named })
            }
        );
        assert!(run.has_failed());
        assert_eq!(seat.kept.person(), None);
    }
}

#[tokio::test]
async fn spec_ncloud_006_a_sign_in_that_could_not_be_recorded_changes_nobody() {
    let seat = Seat::of("maya").await;
    let mayas = seat.token().unwrap();
    let page = seat.asks("owner").await;
    seat.audit.fail_connected.store(true, Ordering::SeqCst);
    let heard = seat.finishes("ravi", &page).await;
    assert_eq!(heard, CloudCallbackPage::Failed);
    assert_eq!(seat.token(), Some(mayas));
    assert_eq!(seat.people_at_the_service(&["maya", "ravi"]), [1, 1]);
    seat.connections.ends_what_is_left().await;
    assert_eq!(seat.people_at_the_service(&["maya", "ravi"]), [1, 0]);
    assert_eq!(seat.kept.now().to_end(), []);
}

async fn is_let_to_run() {
    for _ in 0..200 {
        tokio::task::yield_now().await;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Interrupted {
    Cancelled,
    Unrecorded,
    Unsaved,
    Locked,
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_006_signing_in_again_never_leaves_nobody() {
    use Interrupted::{Cancelled, Locked, Unrecorded, Unsaved};
    for how in [Cancelled, Unrecorded, Unsaved, Locked] {
        let seat = Arc::new(Seat::of("maya").await);
        let earlier = seat.token().unwrap();
        let held = seat.held().holds().await.unwrap().unwrap();
        let page = seat.asks("owner").await;
        match how {
            Cancelled => seat.service.next([Fault::None, Fault::Hangs]),
            Locked => seat.kept.stops_at_load.store(2, Ordering::SeqCst),
            Unrecorded => seat.audit.fail_connected.store(true, Ordering::SeqCst),
            Unsaved => seat.kept.saves_no_more(StoreError::Unavailable),
        }
        let answer = seat.answer("maya", &page);
        let finishing = tokio::spawn({
            let seat = seat.clone();
            async move { seat.callbacks.hears(answer).await }
        });
        is_let_to_run().await;
        if how == Locked {
            seat.kept.reached.notified().await;
            seat.access.locks();
            seat.kept.saves_no_more(StoreError::Locked);
            seat.kept.goes_on.notify_one();
            tokio::time::sleep(Duration::from_secs(30)).await;
            seat.access.unlocks(GENERATION);
        }
        if how == Cancelled {
            let by = caller("owner");
            seat.connections.cancel_sign_in(by).await.unwrap();
        }
        let heard = finishing.await.unwrap();
        assert_ne!(heard, Some(CloudCallbackPage::Connected), "{how:?}");
        assert!(held.may_go_on().is_err(), "{how:?}");
        let works = seat.works_with().await.expect("maya can go on");
        assert_ne!(works.sign_in(), earlier.sign_in(), "{how:?}");
        *seat.kept.fails_to_save.lock().unwrap() = None;
        seat.signed_in.changes();
        seat.works_with().await.expect("maya can still go on");
        assert_eq!(
            seat.token(),
            Some(works),
            "{how:?}: saved with the next look"
        );
        tokio::time::sleep(Duration::from_secs(11 * 60)).await;
        seat.connections.ends_what_is_left().await;
        assert_eq!(seat.kept.now().to_end(), [], "{how:?}");
        let now = seat.token().expect("maya stays signed in");
        assert_ne!(now.sign_in(), earlier.sign_in());
        assert_eq!(seat.people_at_the_service(&["maya"]), [1], "{how:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_006_a_sign_in_is_written_down_before_anything_else() {
    let seat = Arc::new(Seat::of("maya").await);
    let page = seat.asks("owner").await;
    seat.service.next([Fault::None, Fault::Hangs]);
    let answer = seat.answer("ravi", &page);
    let finishing = tokio::spawn({
        let seat = seat.clone();
        async move { seat.callbacks.hears(answer).await }
    });
    is_let_to_run().await;
    let written = seat.kept.now();
    assert_eq!(seat.kept.person().as_deref(), Some("maya"));
    assert_eq!(written.to_end().len(), 1);
    seat.connections.ends_what_is_left().await;
    assert_eq!(seat.people_at_the_service(&["ravi"]), [1], "still in hands");

    let after_a_stop = Seat::new();
    after_a_stop
        .kept
        .entries
        .lock()
        .unwrap()
        .insert(GENERATION, written);
    after_a_stop.connections.ends_what_is_left().await;
    assert_eq!(after_a_stop.kept.now().to_end(), []);

    assert_eq!(finishing.await.unwrap(), Some(CloudCallbackPage::Connected));
    assert_eq!(seat.kept.person().as_deref(), Some("ravi"));
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_006_a_locked_vault_spends_no_code() {
    let seat = Seat::of("maya").await;
    let page = seat.asks("owner").await;
    seat.access.locks();
    let sent = seat.service.sent().len();
    let heard = seat.finishes("maya", &page).await;
    assert_eq!(heard, CloudCallbackPage::Failed);
    assert_eq!(seat.service.sent().len(), sent);
    seat.access.unlocks(GENERATION);
    assert_eq!(seat.works_with().await, seat.token());
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_006_a_vault_that_locks_during_the_last_look_spends_no_code() {
    let seat = Arc::new(Seat::of("maya").await);
    let page = seat.asks("owner").await;
    let sent = seat.service.sent().len();
    seat.kept.stops_at_load.store(1, Ordering::SeqCst);
    let answer = seat.answer("maya", &page);
    let finishing = tokio::spawn({
        let seat = seat.clone();
        async move { seat.callbacks.hears(answer).await }
    });
    seat.kept.reached.notified().await;
    seat.access.locks();
    seat.kept.goes_on.notify_one();
    assert_eq!(finishing.await.unwrap(), Some(CloudCallbackPage::Failed));
    assert_eq!(seat.service.sent().len(), sent);
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_006_a_save_that_says_no_is_looked_at_again() {
    let seat = Seat::of("maya").await;
    seat.kept.saves_and_says_no.store(true, Ordering::SeqCst);
    let again = seat.signs_in("maya").await;
    seat.connections.ends_what_is_left().await;
    assert_eq!(seat.works_with().await, Some(again));
    assert_eq!(seat.people_at_the_service(&["maya"]), [1]);
    seat.connections.disconnect(caller("owner")).await.unwrap();
    assert!(seat.works_with().await.is_none());
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_006_a_stopped_renewal_never_brings_a_sign_in_back() {
    let seat = Seat::of("maya").await;
    let token = seat.token().unwrap();
    let sign_ins = CloudSignIns {
        access: seat.access.clone(),
        connections: seat.connections.clone(),
    };
    seat.kept.stops_at_load.store(1, Ordering::SeqCst);
    let renews = sign_ins.keeps(GENERATION, &token);
    let stopped = tokio::time::timeout(Duration::from_secs(1), renews).await;
    assert!(stopped.is_err());
    let signs_out = seat.connections.disconnect(caller("owner"));
    let goes_on = async {
        is_let_to_run().await;
        seat.kept.goes_on.notify_one();
    };
    let (left, ()) = tokio::join!(signs_out, goes_on);
    left.unwrap();
    assert_eq!(seat.kept.person(), None);
}

#[tokio::test]
async fn spec_ncloud_006_signing_out_ends_the_sign_in_at_the_service() {
    let seat = Seat::of("maya").await;
    let left = seat.connections.disconnect(caller("ravi")).await.unwrap();
    assert_eq!(left, CloudStatusView::Disconnected { sign_in: None });
    assert_eq!(seat.kept.person(), None);
    assert_eq!(
        seat.audit.events(),
        [
            CloudAuditEvent::DisconnectRequested {
                account: account("maya")
            },
            CloudAuditEvent::Disconnected
        ]
    );
    seat.connections.ends_what_is_left().await;
    assert_eq!(seat.people_at_the_service(&["maya"]), [0]);
    assert!(seat.kept.now().is_empty());
    let sent = seat.service.sent().len();
    seat.connections.ends_what_is_left().await;
    assert_eq!(seat.service.sent().len(), sent);
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_006_a_sign_out_without_network_is_finished_later() {
    let seat = Seat::of("maya").await;
    seat.service.next([Fault::NeverLeaves, Fault::NeverLeaves]);
    let running = tokio::spawn(NessaCloudConnections::run(Arc::downgrade(
        &seat.connections,
    )));
    tokio::task::yield_now().await;
    seat.connections.disconnect(caller("owner")).await.unwrap();
    assert!(seat.held().holds().await.unwrap().is_none());
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(seat.kept.now().to_end().len(), 1);
    assert_eq!(seat.people_at_the_service(&["maya"]), [1]);
    tokio::time::sleep(Duration::from_secs(21 * 60)).await;
    assert_eq!(seat.people_at_the_service(&["maya"]), [0]);
    assert!(seat.kept.now().is_empty());
    running.abort();
}

#[tokio::test]
async fn spec_ncloud_006_signing_in_as_somebody_else_ends_the_earlier_sign_in() {
    let seat = Seat::of("maya").await;
    let mayas = seat.held().holds().await.unwrap().unwrap();
    seat.signs_in("ravi").await;
    assert!(mayas.may_go_on().is_err());
    seat.connections.ends_what_is_left().await;
    assert_eq!(seat.people_at_the_service(&["maya", "ravi"]), [0, 1]);

    let earlier = seat.token().unwrap();
    let again = seat.signs_in("ravi").await;
    assert_ne!(earlier.sign_in(), again.sign_in());
    seat.connections.ends_what_is_left().await;
    assert_eq!(seat.people_at_the_service(&["ravi"]), [1]);
    assert_eq!(seat.kept.now().to_end(), []);
}

#[tokio::test]
async fn spec_ncloud_007_a_removed_device_is_signed_out_here_and_says_so() {
    let seat = Seat::of("maya").await;
    let held = seat.held().holds().await.unwrap().unwrap();
    let sign_in = seat.token().unwrap().sign_in().to_owned();
    seat.service.remove(&sign_in);
    let me = nessa_cloud_client::Target::of(&["accounts", "me"]).unwrap();
    let calls = seat.calls.of(&held);
    assert!(calls.read::<Value>(me).await.is_err());
    while seat.kept.person().is_some() {
        tokio::task::yield_now().await;
    }
    let status = seat.connections.status().await.unwrap();
    assert_eq!(status, failed(ConnectEnd::SignedOutByCloud));
    assert!(held.may_go_on().is_err());
    assert!(seat.kept.now().is_empty());
    assert_eq!(
        seat.audit.events(),
        [CloudAuditEvent::SignedOutByCloud {
            account: account("maya")
        }]
    );
}

#[tokio::test]
async fn spec_ncloud_007_a_late_no_never_ends_the_sign_in_that_came_after() {
    let seat = Seat::of("maya").await;
    let earlier = seat.token().unwrap();
    let again = seat.signs_in("maya").await;
    let sign_ins = CloudSignIns {
        access: seat.access.clone(),
        connections: seat.connections.clone(),
    };
    sign_ins.refused(GENERATION, &earlier);
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
    assert_eq!(seat.token(), Some(again.clone()));
    assert!(sign_ins.keeps(GENERATION, &earlier).await.is_err());
    assert_eq!(seat.token(), Some(again));
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_007_a_no_heard_while_signing_in_again_removes_nobody() {
    let seat = Arc::new(Seat::of("maya").await);
    let earlier = seat.token().unwrap();
    let page = seat.asks("owner").await;
    seat.service.next([Fault::Hangs]);
    let answer = seat.answer("maya", &page);
    let finishing = tokio::spawn({
        let seat = seat.clone();
        async move { seat.callbacks.hears(answer).await }
    });
    is_let_to_run().await;
    let sign_ins = CloudSignIns {
        access: seat.access.clone(),
        connections: seat.connections.clone(),
    };
    sign_ins.refused(GENERATION, &earlier);
    is_let_to_run().await;
    assert_eq!(seat.token(), Some(earlier), "it waits for the answer");
    finishing.abort();
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_007_a_removal_that_could_not_be_saved_is_known_at_once() {
    let seat = Seat::of("maya").await;
    let held = seat.held().holds().await.unwrap().unwrap();
    seat.service.remove(seat.token().unwrap().sign_in());
    seat.kept.saves_no_more(StoreError::Unavailable);
    let me = || nessa_cloud_client::Target::of(&["accounts", "me"]).unwrap();
    assert!(seat.calls.of(&held).read::<Value>(me()).await.is_err());
    is_let_to_run().await;
    assert_eq!(seat.kept.person().as_deref(), Some("maya"), "not saved");
    let status = seat.connections.status().await.unwrap();
    assert_eq!(status, failed(ConnectEnd::SignedOutByCloud));
    let sent = seat.service.sent().len();
    for _ in 0..5 {
        assert!(seat.held().holds().await.unwrap().is_none());
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
    assert_eq!(seat.service.sent().len(), sent, "nobody asks again");
    assert_eq!(
        seat.audit.events(),
        [CloudAuditEvent::SignedOutByCloud {
            account: account("maya")
        }]
    );
    *seat.kept.fails_to_save.lock().unwrap() = None;
    seat.connections.ends_what_is_left().await;
    assert_eq!(seat.kept.person(), None);
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_007_a_lost_answer_is_not_told_as_a_removal() {
    let seat = Seat::of("maya").await;
    let held = seat.held().holds().await.unwrap().unwrap();
    let page = seat.asks("owner").await;
    seat.service.next([Fault::LosesTheAnswer]);
    let heard = seat.finishes("maya", &page).await;
    assert_eq!(heard, CloudCallbackPage::Failed);
    let me = nessa_cloud_client::Target::of(&["accounts", "me"]).unwrap();
    assert!(seat.calls.of(&held).read::<Value>(me).await.is_err());
    is_let_to_run().await;
    let status = seat.connections.status().await.unwrap();
    assert_eq!(status, failed(ConnectEnd::CloudUnreachable));
}

struct Leaves {
    told: Arc<StdMutex<Vec<&'static str>>>,
    meets: Arc<tokio::sync::Barrier>,
    locks: Option<Arc<super::seat::Access>>,
}

#[async_trait]
impl CloudDeparture for Leaves {
    async fn departing(&self, departing: &Departing) {
        assert_eq!(departing.account, "maya");
        assert_eq!(departing.device, DEVICE);
        self.meets.wait().await;
        self.told.lock().unwrap().push("left");
        if let Some(access) = &self.locks {
            access.locks();
        }
    }
}

struct Watches(Arc<StdMutex<Vec<&'static str>>>);

#[async_trait]
impl CloudConnectionWatcher for Watches {
    async fn connection_ends(&self) {
        self.0.lock().unwrap().push("ends");
    }

    fn connection_changed(&self) {
        self.0.lock().unwrap().push("changed");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SignOutEnds {
    Well,
    WithoutSaving,
    WithTheVaultLocked,
    Cancelled,
}

#[tokio::test(start_paused = true)]
async fn spec_ncloud_002_every_end_of_a_sign_out_is_told_after_all_that_leave() {
    use SignOutEnds::{Cancelled, Well, WithTheVaultLocked, WithoutSaving};
    for end in [Well, WithoutSaving, WithTheVaultLocked, Cancelled] {
        let seat = Seat::of("maya").await;
        if end == WithoutSaving {
            seat.kept.saves_no_more(StoreError::Unavailable);
        }
        let told = Arc::new(StdMutex::new(Vec::new()));
        let waited_for = if end == Cancelled { 3 } else { 2 };
        let meets = Arc::new(tokio::sync::Barrier::new(waited_for));
        let leaving = |locks| -> Arc<dyn CloudDeparture> {
            Arc::new(Leaves {
                told: told.clone(),
                meets: meets.clone(),
                locks,
            })
        };
        let locks = (end == WithTheVaultLocked).then(|| seat.access.clone());
        let both = [leaving(None), leaving(locks)];
        for one in &both {
            seat.connections.add_departure(Arc::downgrade(one));
        }
        let watcher: Arc<dyn CloudConnectionWatcher> = Arc::new(Watches(told.clone()));
        seat.connections.add_watcher(Arc::downgrade(&watcher));

        let signing_out = seat.connections.disconnect(caller("owner"));
        let signed_out = tokio::time::timeout(Duration::from_secs(60), signing_out).await;
        let error = signed_out.ok().map(Result::err);
        let all: &[&str] = &["ends", "left", "left", "changed"];
        let (expected, order) = match end {
            Well => (Some(None), all),
            WithoutSaving => (Some(Some(CloudError::StorageUnavailable)), all),
            WithTheVaultLocked => (Some(Some(CloudError::VaultLocked)), all),
            Cancelled => (None, &["ends", "changed"][..]),
        };
        assert_eq!(error, expected, "{end:?}");
        assert_eq!(*told.lock().unwrap(), order, "{end:?}");
        assert_eq!(seat.kept.person().is_none(), end == Well, "{end:?}");
    }
}

struct WhoIsSaved {
    kept: Arc<super::seat::Kept>,
    told: StdMutex<Vec<(&'static str, Option<String>)>>,
}

#[async_trait]
impl CloudConnectionWatcher for WhoIsSaved {
    async fn connection_ends(&self) {
        let saved = self.kept.person();
        self.told.lock().unwrap().push(("ends", saved));
    }

    fn connection_changed(&self) {
        let saved = self.kept.person();
        self.told.lock().unwrap().push(("changed", saved));
    }
}

#[tokio::test]
async fn spec_csign_002_signing_in_over_a_sign_in_ends_it_first() {
    let seat = Seat::new();
    let who = Arc::new(WhoIsSaved {
        kept: seat.kept.clone(),
        told: StdMutex::default(),
    });
    let watcher: Arc<dyn CloudConnectionWatcher> = who.clone();
    seat.connections.add_watcher(Arc::downgrade(&watcher));
    let (ann, bob) = (Some("ann".to_owned()), Some("bob".to_owned()));
    for (person, is_recorded, expected) in [
        ("ann", true, vec![("ends", None), ("changed", ann.clone())]),
        ("bob", false, vec![]),
        ("bob", true, vec![("ends", ann), ("changed", bob)]),
    ] {
        let fails = &seat.audit.fail_connected;
        fails.store(!is_recorded, Ordering::SeqCst);
        let page = seat.asks("owner").await;
        seat.finishes(person, &page).await;
        seat.connections.status().await.unwrap();
        let told = std::mem::take(&mut *who.told.lock().unwrap());
        assert_eq!(told, expected, "{person}");
    }
}

#[tokio::test]
async fn spec_ncloud_002_a_sign_in_that_is_replaced_or_stopped_is_recorded() {
    let seat = Seat::new();
    seat.asks("owner").await;
    seat.asks("ravi").await;
    let by = caller("ravi");
    assert_eq!(
        seat.audit.events(),
        [
            CloudAuditEvent::ConnectRequested,
            CloudAuditEvent::ConnectCancelled { by },
            CloudAuditEvent::ConnectRequested
        ]
    );
    seat.audit.fail.store(true, Ordering::SeqCst);
    let stopped = seat.connections.cancel_sign_in(caller("owner")).await;
    assert_eq!(stopped, Err(CloudError::AuditUnavailable));
    let asked = seat.connections.start_sign_in(caller("owner")).await;
    assert_eq!(asked, Err(CloudError::AuditUnavailable));
    seat.audit.fail.store(false, Ordering::SeqCst);
    seat.asks("owner").await;
    seat.access.unlocks(GENERATION + 1);
    let status = seat.connections.status().await.unwrap();
    assert_eq!(status, CloudStatusView::Disconnected { sign_in: None });
    let (end, cause) = (ConnectEnd::VaultLocked, CloudEndCause::VaultLocked);
    let ended = CloudAuditEvent::ConnectEnded { end, cause };
    assert_eq!(seat.audit.events().last(), Some(&ended));
}

struct FixedClock;

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        1_750_000_000_000
    }
}

impl VaultClock for FixedClock {
    fn seconds(&self) -> u64 {
        0
    }
}

impl ObservationClock for FixedClock {
    fn unix_millis(&self) -> Result<u64, nessa_vault::domain::Failure> {
        Ok(1_750_000_000_000)
    }
}

async fn http(port: u16, request: String) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    response
}

fn posted(form: &str) -> String {
    let length = form.len();
    format!(
        "POST /nessa-cloud/callback HTTP/1.1\r\nHost: localhost\r\nContent-Length: {length}\r\n\r\n{form}"
    )
}

#[tokio::test]
async fn spec_ncloud_004_a_sign_in_survives_the_vault_and_stays_out_of_the_records() {
    let folder = tempfile::tempdir().unwrap();
    let vault = Vault::new(
        Arc::new(EncryptedFileVault::new(
            folder.path().join("vault"),
            Arc::new(OsEntropy),
        )),
        Arc::new(FileAudit::new(
            folder.path().join("vault-audit"),
            Arc::new(FixedClock),
        )),
        Arc::new(FixedClock),
    );
    let mut session = vault.session(
        "test-session".into(),
        VaultCaller {
            principal: "owner".into(),
            credential: "panel".into(),
        },
    );
    let passphrase = Passphrase::new("correct-horse-battery-staple-nessa".into()).unwrap();
    vault.create(&session.lease(), passphrase, &[]).unwrap();

    let seat = Seat::new();
    let audit = folder.path().join("audit");
    let access = Arc::new(NessaCloudVaultAccess(vault.clone()));
    let store = Arc::new(VaultSignIns(vault.clone()));
    let identities = Arc::new(VaultDeviceIdentities::new(vault.clone()));
    let connections = Arc::new(NessaCloudConnections::new(ConnectionParts {
        access: access.clone(),
        store: store.clone(),
        identities: identities.clone(),
        cloud: seat.cloud.clone(),
        sign_in_page: "https://web.example/device".parse().unwrap(),
        machine: seat.machine.clone(),
        callbacks: Arc::new(LoopbackCloudCallbacks),
        audit: Arc::new(DurableNessaCloudAudit::new(
            audit.clone(),
            Arc::new(FixedClock),
        )),
    }));
    let started = connections.start_sign_in(caller("owner")).await.unwrap();
    let CloudStatusView::Disconnected {
        sign_in: Some(CloudSignInView::Waiting { url, .. }),
    } = started
    else {
        panic!("expected a sign-in that waits");
    };
    let page: Url = url.parse().unwrap();
    let port = asked(&page, "returnTo").parse::<Url>().unwrap().port();
    let port = port.unwrap();

    let shown = http(port, "GET /nessa-cloud/callback HTTP/1.1\r\n\r\n".into()).await;
    assert!(shown.contains("location.hash"));
    let elsewhere = http(port, "GET /elsewhere HTTP/1.1\r\n\r\n".into()).await;
    assert!(elsewhere.starts_with("HTTP/1.1 404"));
    let answer = seat.answer("maya", &page);
    let form = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("state", &answer.state.unwrap())
        .append_pair("answer", &answer.answer.unwrap())
        .finish();
    let done = http(port, posted(&form)).await;
    assert!(done.contains("Nessa is connected to Nessa Cloud"), "{done}");
    assert!(done.contains(r#"<a href="nessa://open">Open Nessa</a>"#));

    let generation = vault.unlocked_generation().unwrap();
    let kept = store.load(generation).await.unwrap();
    let token = kept.current().unwrap().token.clone();
    assert_eq!(kept.current().unwrap().account, account("maya"));
    let own = identities.own(generation).await.unwrap();
    let again = VaultDeviceIdentities::new(vault.clone());
    let again = again.own(generation).await.unwrap();
    assert_eq!(own.device, again.device);
    assert_eq!(own.keys.signing.expose(), again.keys.signing.expose());
    assert_eq!(own.keys.sealing.expose(), again.keys.sealing.expose());
    assert_eq!(token.device(), own.device);
    let half = "device_".len() + 32;
    assert_eq!(own.device.len(), half);

    let read = |names: &str| {
        let files = std::fs::read_dir(&audit).unwrap();
        let mut files = files.map(|file| file.unwrap().path());
        let found = files.find(|path| path.to_string_lossy().ends_with(names));
        std::fs::read_to_string(found.expect(names)).unwrap()
    };
    connections.disconnect(caller("owner")).await.unwrap();
    for kind in [
        "-connect-requested.json",
        "-connected.json",
        "-disconnect-requested.json",
        "-disconnected.json",
    ] {
        assert!(!read(kind).contains(token.as_str()));
    }
    let left = store.load(generation).await.unwrap();
    assert_eq!(left.to_end(), [token]);
    connections.ends_what_is_left().await;
    assert!(store.load(generation).await.unwrap().is_empty());
    session.close().unwrap();
    assert_eq!(store.load(generation).await.err(), Some(StoreError::Locked));
}

#[tokio::test]
async fn spec_ncloud_005_the_browsers_answer_is_read_whole_or_not_at_all() {
    let mut pending = LoopbackCloudCallbacks.open().await.unwrap();
    let port = pending.return_to().port().unwrap();
    for request in [
        "GET /nessa-cloud/callback HTTP/1.1 EXTRA\r\n\r\n",
        "GET /nessa-cloud/callback HTTP/2.0\r\n\r\n",
        "PUT /nessa-cloud/callback HTTP/1.1\r\nContent-Length: 0\r\n\r\n",
        "POST /nessa-cloud/callback HTTP/1.1\r\n\r\n",
        "POST /nessa-cloud/callback HTTP/1.1\r\nContent-Length: 99999\r\n\r\n",
    ] {
        let answer = http(port, request.into()).await;
        assert!(answer.starts_with("HTTP/1.1 400"), "{request}");
    }
    let arrives = tokio::spawn(async move {
        let (query, page) = pending.arrived().await.unwrap();
        page.send(CloudCallbackPage::Failed).unwrap();
        query
    });
    let shown = http(port, posted("state=mine&answer=locked&more=1")).await;
    assert!(shown.contains("Nessa could not connect to Nessa Cloud"));
    let expected = CloudCallbackQuery {
        state: Some("mine".into()),
        answer: Some("locked".into()),
        error: None,
    };
    assert_eq!(arrives.await.unwrap(), expected);

    let said = |form: &str| parse_callback_form(form.as_bytes());
    for form in [
        "state=mine&answer=a&answer=b",
        "answer=a&answer=b&state=mine",
        "answer=a&error=access_denied&state=mine",
    ] {
        let query = said(form);
        assert_eq!(query.state.as_deref(), Some("mine"));
        assert_eq!(
            (query.answer, query.error.as_deref()),
            (None, Some("invalid_request"))
        );
    }
    let two = said("state=theirs&state=mine");
    assert_eq!(two.error.as_deref(), Some("invalid_request"));
}

#[test]
fn spec_ncloud_001_the_window_is_told_no_more_than_the_wire_holds() {
    let shown = CloudAccount::of("maya", Some("\n".into()), Some("x".repeat(400)));
    assert_eq!((shown.name(), shown.email()), (None, None));

    let schema = nessa_contract_cloud::schema::SCHEMA_JSON;
    let schema: Value = serde_json::from_str(schema).unwrap();
    let fields = &schema["$defs"]["NessaCloudAccount"]["properties"];
    for (field, most) in [
        ("account", MAX_ACCOUNT_BYTES),
        ("name", MAX_NAME_BYTES),
        ("email", MAX_EMAIL_BYTES),
    ] {
        assert_eq!(fields[field]["x-utf8MaxBytes"], most, "{field}");
    }
}

#[test]
fn spec_ncloud_001_an_address_said_twice_is_no_setting() {
    let released = include_str!("../../../../protocol/defaults/nessa-cloud.json");
    assert!(NessaCloudConfig::parse(released.as_bytes()).is_ok());
    let twice = released.replacen('{', r#"{"serviceUrl": "https://elsewhere.example","#, 1);
    assert!(NessaCloudConfig::parse(twice.as_bytes()).is_err());
}

fn sign_in(token: &DeviceToken) -> CloudSignIn {
    CloudSignIn {
        account: CloudAccount::of(token.account(), None, None),
        token: token.clone(),
        signed_in_by: "owner".into(),
    }
}

fn everything_kept(kept: &KeptSignIns) -> Vec<String> {
    let current = kept.current().map(|now| &now.token);
    let all = current.into_iter().chain(kept.to_end());
    let mut all: Vec<_> = all.map(|token| token.sign_in().to_owned()).collect();
    all.sort();
    all
}

#[tokio::test]
async fn spec_ncloud_006_no_order_of_changes_forgets_a_sign_in() {
    let seat = Seat::new();
    let mut tokens = Vec::new();
    for person in ["ann", "bob", "ann"] {
        tokens.push(seat.signs_in(person).await);
    }
    let mut states = vec![KeptSignIns::default()];
    let mut at = 0;
    while at < states.len() {
        let state = states[at].clone();
        at += 1;
        let before = everything_kept(&state);
        let mut next = vec![(state.clone().signs_out(), before.clone())];
        for token in &tokens {
            let id = token.sign_in().to_owned();
            let mut with = before.clone();
            with.push(id.clone());
            with.sort();
            with.dedup();
            let without: Vec<_> = before.iter().filter(|one| **one != id).cloned().collect();
            let is_new = !before.contains(&id);
            if is_new {
                let unknown = state.clone().takes(sign_in(token));
                assert_eq!(unknown, state, "only what was written down is used");
                let arrived = state.clone().arrives(token.clone());
                if state.is_of(token.account()) {
                    assert!(arrived.uses(&id));
                    let replaced = state.current().map(|now| now.token.sign_in().to_owned());
                    with.retain(|one| Some(one) != replaced.as_ref());
                } else {
                    assert_eq!(arrived.current(), state.current());
                }
                next.push((arrived, with));
            } else {
                let taken = state.clone().takes(sign_in(token));
                assert!(taken.uses(&id));
                next.push((taken, before.clone()));
            }
            let is_ending = state.to_end().contains(token);
            if is_ending {
                next.push((state.clone().has_ended(&id), without.clone()));
            }
            let refused = state.clone().is_refused(&id);
            let kept = if state.uses(&id) {
                without
            } else {
                before.clone()
            };
            next.push((refused, kept));
            next.push((state.clone().renews(token.clone()), before.clone()));
        }
        let news = tokens.iter().flat_map(|token| {
            let is_over = News::IsOver(token.sign_in().to_owned());
            [News::Arrived(token.clone()), is_over]
        });
        for news in news {
            let once = state.clone().knows(&news);
            assert_eq!(once.clone().knows(&news), once, "news can be said twice");
        }
        for (after, expected) in next {
            let all = everything_kept(&after);
            assert_eq!(all, expected, "from {state:?}");
            let mut once = all.clone();
            once.dedup();
            assert_eq!(all, once, "nothing is both in use and to be ended");
            if !states.contains(&after) {
                states.push(after);
            }
        }
    }
    assert!(states.len() > 10, "{}", states.len());
}
