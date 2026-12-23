use std::sync::{Arc, Mutex};

use axum::{extract::State, http::HeaderMap, routing::get, Router};
use nessa_builders::{
    application::{Caller, Handed, KeyTurn, Locked, PageKeys},
    domain::{BuildersProblem, PagesProblem},
    infrastructure::stand_in::StandInKeys,
};
use nessa_cloud_contract::{KeyRef, Page};
use nessa_publish::{application::AccountProblem, domain::ServiceProblem};
use tokio::sync::Notify;

use crate::nessa_cloud::{
    builders::{BuildersGate, KeysOfOneSignIn, PageKeysNotReady},
    directory_support::{cloud, Cloud},
    publish::{Opened, PublishingAccounts, SignedInAccounts},
};

type Asked = Arc<Mutex<Vec<String>>>;

struct Seat {
    cloud: Cloud,
    accounts: PublishingAccounts,
    asked: Asked,
}

impl Seat {
    async fn of(person: &str) -> Self {
        let cloud = cloud(None);
        let asked = Asked::default();
        let routes = Router::new()
            .route("/_api/v1/pages/page_1", get(answers))
            .with_state(asked.clone());
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
        let _ = rustls::crypto::ring::default_provider().install_default();
        let connections = cloud.held();
        let accounts = SignedInAccounts::new(connections, base.parse().unwrap()).unwrap();
        let seat = Self {
            cloud,
            accounts: PublishingAccounts::new(
                Arc::new(accounts),
                Arc::new(BuildersGate::default()),
            ),
            asked,
        };
        seat.signs_in(person);
        seat
    }

    fn signs_in(&self, person: &str) {
        self.cloud.keeps(person, &format!("{person}.token"));
    }

    fn asked_with(&self) -> Vec<String> {
        std::mem::take(&mut *self.asked.lock().unwrap())
    }
}

async fn answers(State(asked): State<Asked>, headers: HeaderMap) -> &'static str {
    let shown = headers["authorization"].to_str().unwrap().to_owned();
    asked.lock().unwrap().push(shown);
    "{}"
}

async fn asks(request: &Opened) -> (Option<PagesProblem>, Option<ServiceProblem>) {
    let service = request.session.as_ref().ok().unwrap();
    (
        request.pages.page("page_1").await.err(),
        service.pages.read_page("page_1").await.err(),
    )
}

#[tokio::test]
async fn spec_pagebuild_024_one_request_never_works_for_two_sign_ins() {
    let seat = Seat::of("user_maya").await;
    let request = seat.accounts.open().await;
    let who = |request: &Opened| request.session.as_ref().ok().unwrap().account.id.clone();
    assert_eq!(request.pages.account().await.as_deref(), Some("user_maya"));
    assert_eq!(who(&request), "user_maya");
    asks(&request).await;
    assert_eq!(seat.asked_with(), ["Bearer user_maya.token"; 2]);

    seat.cloud.signed_in.ends().await;
    let not_sent = (
        Some(PagesProblem::Unavailable),
        Some(ServiceProblem::NotSent),
    );
    assert_eq!(asks(&request).await, not_sent, "while signing out");
    seat.signs_in("user_ravi");
    assert_eq!(
        asks(&request).await,
        not_sent,
        "after somebody else signed in"
    );
    assert!(seat.asked_with().is_empty());

    let next = seat.accounts.open().await;
    assert_eq!(next.pages.account().await.as_deref(), Some("user_ravi"));
    assert_eq!(who(&next), "user_ravi");
    asks(&next).await;
    assert_eq!(seat.asked_with(), ["Bearer user_ravi.token"; 2]);
}

#[tokio::test]
async fn spec_pagebuild_024_nobody_signed_in_opens_nothing() {
    let seat = Seat::of("user_maya").await;
    seat.cloud.signed_in.ends().await;
    let request = seat.accounts.open().await;
    assert_eq!(request.session.err(), Some(AccountProblem::NotConnected));
    assert_eq!(request.pages.account().await, None);
    assert_eq!(
        request.pages.page("page_1").await.err(),
        Some(PagesProblem::NotConnected)
    );
    assert!(seat.asked_with().is_empty());
}

#[tokio::test]
async fn spec_pagebuild_024_keys_work_only_for_the_sign_in_of_the_request() {
    let seat = Seat::of("user_maya").await;
    let inner = StandInKeys::new(Handed::NoKeyNeeded);
    let request = seat.accounts.open().await;
    let keys = KeysOfOneSignIn::new(inner.clone(), request.pass);
    let caller = Caller {
        organization_id: "organization".into(),
        principal_id: "principal".into(),
        credential_id: "credential".into(),
    };
    let turn = keys.turn("page_1").await;
    assert_eq!(keys.handed("page_1").await, Handed::NoKeyNeeded);
    assert_eq!(turn.take_back(&caller, "user_kai").await, Ok(()));
    assert_eq!(inner.taken_back().len(), 1);

    seat.cloud.signed_in.ends().await;
    seat.signs_in("user_ravi");
    assert_eq!(keys.handed("page_1").await, Handed::NotKnown);
    let late = turn.take_back(&caller, "user_kai").await;
    assert_eq!(late, Err("signed_out"));
    assert_eq!(inner.taken_back().len(), 1);
}

struct Waits {
    asked: Notify,
    answers: Notify,
}

#[async_trait::async_trait]
impl PageKeys for Waits {
    async fn handed(&self, _page: &str) -> Handed {
        self.asked.notify_one();
        self.answers.notified().await;
        Handed::NoKeyNeeded
    }

    async fn turn(&self, _page: &str) -> Box<dyn KeyTurn> {
        Box::new(PageKeysNotReady)
    }

    async fn people_changed(&self, _page: &str) {}

    async fn open(
        &self,
        _page: &Page,
        _key: &KeyRef,
        _part: Locked<'_>,
        _locked: Vec<u8>,
    ) -> Result<Vec<u8>, BuildersProblem> {
        Err(BuildersProblem::KeyMissing)
    }
}

#[tokio::test]
async fn spec_pagebuild_024_signing_out_waits_for_the_keys() {
    let seat = Seat::of("user_maya").await;
    let waits = Arc::new(Waits {
        asked: Notify::new(),
        answers: Notify::new(),
    });
    let request = seat.accounts.open().await;
    let keys = KeysOfOneSignIn::new(waits.clone(), request.pass);
    let working = tokio::spawn(async move { keys.handed("page_1").await });
    waits.asked.notified().await;
    let mut ends = std::pin::pin!(seat.cloud.signed_in.ends());
    assert!(futures_util::poll!(ends.as_mut()).is_pending());
    assert!(seat.cloud.signed_in.is_ending());
    waits.answers.notify_one();
    assert_eq!(working.await.unwrap(), Handed::NoKeyNeeded);
    ends.await;
}
