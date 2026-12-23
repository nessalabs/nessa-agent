use std::sync::{atomic::Ordering, Arc, Mutex};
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

use crate::nessa_cloud::directory_support::{cloud, Cloud};
use crate::nessa_cloud::domain::AccountToken;
use crate::nessa_cloud::usage::{
    infrastructure::HttpUsageService, CloudUsageReader, UsageRefusal, UsageService,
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

#[derive(Clone, Copy, Debug)]
enum Meanwhile {
    Nothing,
    Leaves,
    LeavesAndComesBack,
    SomebodyElse,
    Locks,
}

struct Answers {
    answer: Result<Value, UsageRefusal>,
    meanwhile: Meanwhile,
    cloud: Arc<Cloud>,
}

impl Answers {
    async fn happens(&self) {
        match self.meanwhile {
            Meanwhile::Nothing => {}
            Meanwhile::Leaves => {
                let signed_in = self.cloud.signed_in.clone();
                tokio::spawn(async move { signed_in.ends().await });
                while !self.cloud.signed_in.is_ending() {
                    tokio::task::yield_now().await;
                }
            }
            Meanwhile::LeavesAndComesBack => self.cloud.keeps(ACCOUNT, "newer.token"),
            Meanwhile::SomebodyElse => self.cloud.keeps("user_other", "other.token"),
            Meanwhile::Locks => self.cloud.access.0.store(0, Ordering::SeqCst),
        }
    }
}

#[async_trait]
impl UsageService for Answers {
    async fn usage(&self, asked: &AccountToken) -> Result<AccountUsage, UsageRefusal> {
        assert_eq!(asked.as_str(), TOKEN);
        self.happens().await;
        let answer = self.answer.clone();
        answer.map(|body| serde_json::from_value(body).unwrap())
    }
}

fn reads(
    cloud: Cloud,
    answer: Result<Value, UsageRefusal>,
    meanwhile: Meanwhile,
) -> Arc<CloudUsageReader> {
    let connections = cloud.held();
    let service = Answers {
        answer,
        meanwhile,
        cloud: Arc::new(cloud),
    };
    Arc::new(CloudUsageReader::new(connections, Arc::new(service)))
}

fn connected(account: &str) -> Cloud {
    cloud(Some(account))
}

pub fn reader(answer: Result<Value, UsageRefusal>) -> Arc<CloudUsageReader> {
    reads(connected(ACCOUNT), answer, Meanwhile::Nothing)
}

#[tokio::test]
async fn usage_is_answered_only_for_the_sign_in_it_was_asked_for() {
    use Meanwhile::{Leaves, LeavesAndComesBack, Locks, Nothing, SomebodyElse};
    use UsageRefusal::{NotConnected, Unavailable, VaultLocked};
    let read = reader(Ok(example())).read().await;
    assert_eq!(read.unwrap().account, ACCOUNT);
    for (meanwhile, refusal) in [
        (Leaves, NotConnected),
        (LeavesAndComesBack, NotConnected),
        (SomebodyElse, NotConnected),
        (Locks, VaultLocked),
    ] {
        for answer in [Ok(example()), Err(Unavailable)] {
            let read = reads(connected(ACCOUNT), answer, meanwhile).read().await;
            assert_eq!(read.unwrap_err(), refusal, "{meanwhile:?}");
        }
    }
    let read = reader(Err(Unavailable)).read().await;
    assert_eq!(read.unwrap_err(), Unavailable);
    let read = reads(connected("user_other"), Ok(example()), Nothing);
    assert_eq!(read.read().await.unwrap_err(), Unavailable);
}

#[tokio::test]
async fn usage_is_not_asked_without_a_sign_in() {
    let refused = |cloud: Cloud| async move {
        let read = reads(cloud, Ok(example()), Meanwhile::Nothing).read().await;
        read.unwrap_err()
    };
    assert_eq!(refused(cloud(None)).await, UsageRefusal::NotConnected);
    let locked = connected(ACCOUNT);
    locked.access.0.store(0, Ordering::SeqCst);
    assert_eq!(refused(locked).await, UsageRefusal::VaultLocked);
}

#[derive(Clone)]
enum Weather {
    Says(u16, String),
    Slow,
    Elsewhere,
}

#[derive(Clone)]
struct Service {
    weather: Weather,
    asked: Arc<Mutex<Vec<(String, String)>>>,
}

async fn answer(State(cloud): State<Service>, uri: Uri, headers: HeaderMap) -> Response {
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
    let cloud = Service {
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
