use std::sync::{Arc, Mutex};

use axum::{extract::State, http::HeaderMap, routing::get, Router};
use nessa_account_key::application::{SignIns, SignedIn};
use nessa_builders::infrastructure::{PagesWire, WireProblem, WireRequest};

use crate::nessa_cloud::{
    account_key::infrastructure::CloudSignIns,
    application::HeldConnections,
    builders::SignedInWire,
    directory_support::{cloud, connection, Cloud},
    domain::AccountToken,
    publish::SignedInAccounts,
};

type Asked = Arc<Mutex<Vec<String>>>;

struct Seat {
    cloud: Cloud,
    signed_in: Arc<SignedIn>,
    wire: SignedInWire,
    asked: Asked,
}

impl Seat {
    async fn of(person: &str) -> Self {
        let cloud = cloud(None);
        let sign_ins: Arc<dyn SignIns> = Arc::new(CloudSignIns {
            access: cloud.access.clone(),
            connections: cloud.connections.clone(),
        });
        let signed_in = Arc::new(SignedIn::new(sign_ins));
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
        let connections = HeldConnections {
            signed_in: signed_in.clone(),
            store: cloud.store.clone(),
        };
        let accounts = SignedInAccounts::new(connections, base.parse().unwrap()).unwrap();
        let seat = Self {
            cloud,
            signed_in,
            wire: SignedInWire::new(Arc::new(accounts)),
            asked,
        };
        seat.signs_in(person);
        seat
    }

    fn signs_in(&self, person: &str) {
        let token = AccountToken::new(format!("{person}.token")).unwrap();
        let connection = connection(person).with_account_token(Some(token));
        let mut entries = self.cloud.store.entries.lock().unwrap();
        entries.insert(7, connection);
        drop(entries);
        self.signed_in.changes();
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

fn page() -> WireRequest {
    WireRequest {
        method: "GET",
        path: "/_api/v1/pages/page_1".into(),
        query: Vec::new(),
        json: None,
        most_bytes: 1024,
    }
}

#[tokio::test]
async fn spec_pagebuild_024_one_request_never_works_for_two_sign_ins() {
    let seat = Seat::of("user_maya").await;
    let request = seat.wire.for_one_sign_in().await.unwrap();
    assert_eq!(request.account().await.as_deref(), Some("user_maya"));
    assert_eq!(request.send(page()).await.ok().unwrap().status, 200);
    assert_eq!(seat.asked_with(), ["Bearer user_maya.token"]);

    seat.signed_in.ends().await;
    assert_eq!(
        request.send(page()).await.err(),
        Some(WireProblem::NotSent),
        "while signing out"
    );
    seat.signs_in("user_ravi");
    assert_eq!(
        request.send(page()).await.err(),
        Some(WireProblem::NotSent),
        "after somebody else signed in"
    );
    assert!(seat.asked_with().is_empty());

    let next = seat.wire.for_one_sign_in().await.unwrap();
    assert_eq!(next.account().await.as_deref(), Some("user_ravi"));
    assert_eq!(next.send(page()).await.ok().unwrap().status, 200);
    assert_eq!(seat.asked_with(), ["Bearer user_ravi.token"]);
}
