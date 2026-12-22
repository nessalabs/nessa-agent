use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    Router,
};
use nessa_cloud_contract::AccountUsage;
use serde_json::{json, Value};
use url::Url;

use crate::nessa_cloud::directory_support::{cloud, connection};
use crate::nessa_cloud::domain::{AccountAccess, AccountToken, CloudTier};
use crate::nessa_cloud::usage::{
    infrastructure::{ConnectedUsageAccounts, HttpUsageService},
    CloudUsageReader, UsageAccounts, UsageRefusal, UsageService,
};

pub const ACCOUNT: &str = "user_2abc";
const TOKEN: &str = "account.token";

pub fn example() -> Value {
    let examples: Value = serde_json::from_str(include_str!(
        "../../../nessa-cloud-contract/generated/examples.json"
    ))
    .unwrap();
    examples["limits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|each| &each["answer"]["body"])
        .find(|body| body["account"] == ACCOUNT && body["readAtMs"].is_u64())
        .unwrap()
        .clone()
}

fn token() -> AccountToken {
    AccountToken::new(TOKEN.into()).unwrap()
}

const SIGNED_IN_AGAIN: &str = "user_2abc again";

fn access(signed_in: &str) -> AccountAccess {
    let (account, token) = match signed_in {
        SIGNED_IN_AGAIN => (ACCOUNT, AccountToken::new("newer.token".into()).unwrap()),
        account => (account, token()),
    };
    AccountAccess {
        account: account.into(),
        person: "person".into(),
        username: None,
        tier: CloudTier::Free,
        device: "device".into(),
        token,
    }
}

pub struct Accounts(Mutex<Vec<Result<&'static str, UsageRefusal>>>);

#[async_trait]
impl UsageAccounts for Accounts {
    async fn connected(&self) -> Result<AccountAccess, UsageRefusal> {
        let mut turns = self.0.lock().unwrap();
        let now = if turns.len() > 1 {
            turns.remove(0)
        } else {
            turns[0]
        };
        now.map(access)
    }
}

pub struct Answers(pub Result<Value, UsageRefusal>);

#[async_trait]
impl UsageService for Answers {
    async fn usage(&self, asked: &AccountToken) -> Result<AccountUsage, UsageRefusal> {
        assert_eq!(asked.as_str(), TOKEN);
        self.0
            .clone()
            .map(|body| serde_json::from_value(body).unwrap())
    }
}

pub fn reader(
    connected: Vec<Result<&'static str, UsageRefusal>>,
    answer: Result<Value, UsageRefusal>,
) -> Arc<CloudUsageReader> {
    Arc::new(CloudUsageReader::new(
        Arc::new(Accounts(Mutex::new(connected))),
        Arc::new(Answers(answer)),
    ))
}

#[tokio::test]
async fn usage_is_answered_only_for_the_account_connected_before_and_after() {
    use UsageRefusal::{NotConnected, Unavailable, VaultLocked};
    let read = |connected, answer| async move { reader(connected, answer).read().await };
    assert_eq!(
        read(vec![Ok(ACCOUNT)], Ok(example()))
            .await
            .unwrap()
            .account,
        ACCOUNT
    );
    for (connected, refusal) in [
        (vec![Ok("user_other")], Unavailable),
        (vec![Ok(ACCOUNT), Ok("user_other")], NotConnected),
        (vec![Ok(ACCOUNT), Ok(SIGNED_IN_AGAIN)], NotConnected),
        (vec![Ok(ACCOUNT), Err(NotConnected)], NotConnected),
        (vec![Ok(ACCOUNT), Err(VaultLocked)], VaultLocked),
        (vec![Err(NotConnected)], NotConnected),
        (vec![Err(VaultLocked)], VaultLocked),
    ] {
        assert_eq!(
            read(connected.clone(), Ok(example())).await.unwrap_err(),
            refusal,
            "{connected:?}"
        );
    }
    for (connected, refusal) in [
        (vec![Ok(ACCOUNT)], Unavailable),
        (vec![Ok(ACCOUNT), Ok(SIGNED_IN_AGAIN)], NotConnected),
        (vec![Ok(ACCOUNT), Ok("user_other")], NotConnected),
        (vec![Ok(ACCOUNT), Err(VaultLocked)], VaultLocked),
    ] {
        assert_eq!(
            read(connected, Err(Unavailable)).await.unwrap_err(),
            refusal
        );
    }
}

#[tokio::test]
async fn usage_is_asked_with_the_signed_in_accounts_own_token() {
    use std::sync::atomic::Ordering;
    let signed_in = cloud(Some(ACCOUNT));
    let accounts = ConnectedUsageAccounts(signed_in.connections.clone());
    let refused = |answer: Result<AccountAccess, UsageRefusal>| answer.err();
    assert_eq!(
        refused(accounts.connected().await),
        Some(UsageRefusal::NotConnected),
        "a sign-in from before account tokens"
    );
    signed_in
        .store
        .entries
        .lock()
        .unwrap()
        .insert(7, connection(ACCOUNT).with_account_token(Some(token())));
    let account = accounts.connected().await.ok().unwrap();
    assert_eq!(
        (account.account.as_str(), account.token.as_str()),
        (ACCOUNT, TOKEN)
    );
    signed_in.access.0.store(0, Ordering::SeqCst);
    assert_eq!(
        refused(accounts.connected().await),
        Some(UsageRefusal::VaultLocked)
    );
    let signed_out = ConnectedUsageAccounts(cloud(None).connections);
    assert_eq!(
        refused(signed_out.connected().await),
        Some(UsageRefusal::NotConnected)
    );
}

#[derive(Clone)]
enum Weather {
    Says(u16, String),
    Slow,
    Elsewhere,
}

#[derive(Clone)]
struct Cloud {
    weather: Weather,
    asked: Arc<Mutex<Vec<(String, String)>>>,
}

async fn answer(State(cloud): State<Cloud>, uri: Uri, headers: HeaderMap) -> Response {
    cloud.asked.lock().unwrap().push((
        uri.to_string(),
        headers[header::AUTHORIZATION].to_str().unwrap().into(),
    ));
    match cloud.weather {
        Weather::Says(status, body) => {
            (StatusCode::from_u16(status).unwrap(), body).into_response()
        }
        Weather::Slow => std::future::pending().await,
        Weather::Elsewhere => (
            StatusCode::TEMPORARY_REDIRECT,
            [(header::LOCATION, "/elsewhere")],
        )
            .into_response(),
    }
}

async fn asks(weather: Weather) -> (Result<AccountUsage, UsageRefusal>, Vec<(String, String)>) {
    let cloud = Cloud {
        weather,
        asked: Arc::default(),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let web = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let router = Router::new().fallback(answer).with_state(cloud.clone());
    let serving = tokio::spawn(async move { axum::serve(listener, router).await });
    let service = HttpUsageService::answering_within(&web, Duration::from_millis(500)).unwrap();
    let answer = service.usage(&token()).await;
    serving.abort();
    let asked = cloud.asked.lock().unwrap().clone();
    (answer, asked)
}

#[tokio::test]
async fn usage_is_asked_once_with_the_account_token_and_every_other_answer_is_refused() {
    let (usage, asked) = asks(Weather::Says(200, example().to_string())).await;
    assert_eq!(usage.unwrap().account, ACCOUNT);
    assert_eq!(
        asked,
        [(
            "/_api/v1/limits/usage".to_owned(),
            format!("Bearer {TOKEN}")
        )]
    );

    let refusal = |code: &str| json!({"error": {"code": code, "message": "No."}}).to_string();
    let mut unknown_plan = example();
    unknown_plan["plan"] = json!("platinum");
    for (weather, expected) in [
        (
            Weather::Says(401, refusal("sign_in_required")),
            UsageRefusal::NotConnected,
        ),
        (
            Weather::Says(
                401,
                json!({"code": "sign_in_required", "message": "No."}).to_string(),
            ),
            UsageRefusal::Unavailable,
        ),
        (
            Weather::Says(401, "<html>".into()),
            UsageRefusal::Unavailable,
        ),
        (
            Weather::Says(503, refusal("temporarily_unavailable")),
            UsageRefusal::Unavailable,
        ),
        (
            Weather::Says(400, refusal("a_code_from_later")),
            UsageRefusal::Unavailable,
        ),
        (Weather::Says(200, "{}".into()), UsageRefusal::Unavailable),
        (
            Weather::Says(200, unknown_plan.to_string()),
            UsageRefusal::Unavailable,
        ),
        (
            Weather::Says(200, format!("{}{}", example(), " ".repeat(16 * 1024))),
            UsageRefusal::Unavailable,
        ),
        (Weather::Slow, UsageRefusal::Unavailable),
        (Weather::Elsewhere, UsageRefusal::Unavailable),
    ] {
        let (answer, asked) = asks(weather).await;
        assert_eq!(answer.unwrap_err(), expected);
        assert_eq!(asked.len(), 1);
    }
}

#[tokio::test]
async fn usage_with_no_cloud_to_reach_is_unavailable() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let web = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    drop(listener);
    let service = HttpUsageService::new(&web).unwrap();
    assert_eq!(
        service.usage(&token()).await.unwrap_err(),
        UsageRefusal::Unavailable
    );
}
