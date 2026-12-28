#![cfg(unix)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use nessa_aws_setup::application::{ProfileStore, SignIn, SignInAudit, SignInEvidence};
use nessa_aws_setup::domain::Lifetime;
use nessa_aws_setup::infrastructure::fake::{FakeCloudFormation, ACCOUNT};
use nessa_aws_setup::infrastructure::{AwsDoors, AwsFiles, Reach};
use nessa_contract_machines::methods::{
    AwsSignInAnswer, AwsSignInBegin, AwsSignInCancel, AwsSignInGet, AwsSignInRenew,
};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_frame::Caller;
use nessa_gateway_machines::{AwsBrowserReturns, AwsSignInArea};
use serde_json::{json, Value};

#[derive(Clone, Default)]
struct Kept {
    records: Arc<Mutex<Vec<SignInEvidence>>>,
    full: Arc<Mutex<bool>>,
}

impl SignInAudit for Kept {
    fn record_sign_in(&self, evidence: &SignInEvidence) -> Result<(), String> {
        if *self.full.lock().unwrap() {
            return Err("the disk is full".to_owned());
        }
        self.records.lock().unwrap().push(evidence.clone());
        Ok(())
    }
}

struct World {
    _aws: FakeCloudFormation,
    _folder: tempfile::TempDir,
    files: Arc<AwsFiles>,
    kept: Kept,
    area: AwsSignInArea,
}

impl World {
    async fn new() -> Self {
        let aws = FakeCloudFormation::serve().await.unwrap();
        let folder = tempfile::tempdir().unwrap();
        let files = Arc::new(AwsFiles::in_folder(&folder.path().join(".aws")));
        let doors = AwsDoors::new(Reach::StandIn(aws.endpoint()), Duration::from_secs(5)).unwrap();
        let kept = Kept::default();
        let sign_in = SignIn::new(
            Arc::new(doors),
            Arc::new(AwsBrowserReturns),
            files.clone(),
            Arc::new(kept.clone()),
            Duration::from_secs(60),
            Lifetime::new(3),
        );
        Self {
            _aws: aws,
            _folder: folder,
            files,
            kept,
            area: AwsSignInArea {
                sign_in: Some(Arc::new(sign_in)),
            },
        }
    }

    async fn begins(&self, start_url: Option<&str>) -> Value {
        let mut begin = json!({ "requestId": "press-1", "region": "us-west-2" });
        if let Some(start_url) = start_url {
            begin["startUrl"] = json!(start_url);
        }
        let begun = ask::<AwsSignInBegin>(&self.area, &caller(), begin).await;
        begun.unwrap()["signIn"].clone()
    }

    async fn reaches(&self, step: &str) -> Value {
        for _ in 0..1_000 {
            let read = ask::<AwsSignInGet>(&self.area, &caller(), json!({})).await;
            let view = read.unwrap()["signIn"].clone();
            if view["step"] == step {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("the sign-in never reached {step}");
    }

    async fn browser_goes(&self) -> String {
        let waiting = self.reaches("waiting").await;
        let url = waiting["url"].as_str().unwrap().to_owned();
        tokio::task::spawn_blocking(move || {
            let page = reqwest::blocking::Client::builder()
                .no_proxy()
                .build()
                .unwrap()
                .get(url)
                .send()
                .unwrap();
            page.text().unwrap()
        })
        .await
        .unwrap()
    }
}

fn caller() -> Caller {
    owner(person("ada", "o1"))
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

fn answer(attempt: &Value, account: &str, role: Option<&str>) -> Value {
    let mut params = json!({ "requestId": "press-2", "attempt": attempt, "account": account });
    if let Some(role) = role {
        params["role"] = json!(role);
    }
    params
}

#[tokio::test]
async fn every_method_of_the_aws_sign_in_has_its_handler() {
    let routes = AwsSignInArea { sign_in: None }.routes();
    let manifest = include_str!("../../../protocol/product/manifest.json");
    let manifest: Value = serde_json::from_str(manifest).unwrap();
    for name in manifest["methods"].as_object().unwrap().keys() {
        assert_eq!(
            routes.answers(name),
            name.starts_with("awsSignIn."),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_gateway_without_the_sign_in_says_that_and_that_nothing_happened() {
    let area = AwsSignInArea { sign_in: None };
    let by = caller();
    let refused = nothing("not_supported");
    let begin = json!({ "requestId": "r", "region": "us-west-2" });
    assert_eq!(ask::<AwsSignInBegin>(&area, &by, begin).await, refused);
    let renew = json!({ "requestId": "r", "profile": "work" });
    assert_eq!(ask::<AwsSignInRenew>(&area, &by, renew).await, refused);
    assert_eq!(ask::<AwsSignInGet>(&area, &by, json!({})).await, refused);
    let chosen = answer(&json!(1), ACCOUNT, None);
    assert_eq!(ask::<AwsSignInAnswer>(&area, &by, chosen).await, refused);
    let cancel = json!({ "requestId": "r", "attempt": 1 });
    assert_eq!(ask::<AwsSignInCancel>(&area, &by, cancel).await, refused);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_001_a_browser_that_comes_back_to_this_machine_leaves_a_profile() {
    let world = World::new().await;
    let none = ask::<AwsSignInGet>(&world.area, &caller(), json!({})).await;
    assert_eq!(none.unwrap()["signIn"], Value::Null);
    let begun = world.begins(None).await;
    let page = world.browser_goes().await;
    assert!(page.contains("signed in to AWS"), "{page}");
    let profile = format!("nessa-{ACCOUNT}");
    assert_eq!(
        world.reaches("done").await,
        json!({ "attempt": begun["attempt"], "step": "done", "profile": profile })
    );
    assert_eq!(world.files.profiles().await[0].name, profile);
    let kept = world.kept.records.lock().unwrap();
    assert!(kept.iter().all(|record| record.asker.request == "press-1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awssign_005_a_company_sign_in_shows_the_accounts_then_the_roles() {
    let world = World::new().await;
    let begun = world
        .begins(Some("https://example.awsapps.com/start"))
        .await;
    world.browser_goes().await;
    let attempt = &begun["attempt"];
    assert_eq!(
        world.reaches("account").await,
        json!({
            "attempt": attempt,
            "step": "account",
            "accounts": [
                { "id": ACCOUNT, "name": "Production" },
                { "id": "000000000001", "name": "Sandbox" },
            ],
            "truncated": false,
        })
    );
    let by = caller();
    let unseen = answer(attempt, "999999999999", None);
    let unseen = ask::<AwsSignInAnswer>(&world.area, &by, unseen).await;
    assert_eq!(unseen, nothing("aws_sign_in_moved_on"));
    let chosen = answer(attempt, ACCOUNT, None);
    ask::<AwsSignInAnswer>(&world.area, &by, chosen)
        .await
        .unwrap();
    let roles = world.reaches("role").await;
    assert_eq!(
        (&roles["account"], &roles["roles"]),
        (
            &json!({ "id": ACCOUNT, "name": "Production" }),
            &json!(["AdministratorAccess", "ReadOnlyAccess"])
        )
    );
    let chosen = answer(attempt, ACCOUNT, Some("ReadOnlyAccess"));
    ask::<AwsSignInAnswer>(&world.area, &by, chosen)
        .await
        .unwrap();
    let done = world.reaches("done").await;
    assert_eq!(done["profile"], "ReadOnlyAccess-Production");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_press_that_cannot_be_taken_says_why() {
    let world = World::new().await;
    let by = caller();
    let cancel = |attempt: Value| {
        let (area, by) = (&world.area, &by);
        async move {
            let cancel = json!({ "requestId": "r", "attempt": attempt });
            ask::<AwsSignInCancel>(area, by, cancel).await
        }
    };
    assert_eq!(cancel(json!(1)).await, nothing("aws_sign_in_not_open"));
    let nowhere = json!({ "requestId": "r", "region": "moon-east-1" });
    assert_eq!(
        ask::<AwsSignInBegin>(&world.area, &by, nowhere).await,
        nothing("aws_region_unknown")
    );
    let renew = json!({ "requestId": "r", "profile": "work" });
    assert_eq!(
        ask::<AwsSignInRenew>(&world.area, &by, renew).await,
        nothing("aws_profile_unknown")
    );
    let begun = world.begins(None).await;
    let attempt = begun["attempt"].as_u64().unwrap();
    assert_eq!(
        cancel(json!(attempt + 1)).await,
        nothing("aws_sign_in_moved_on")
    );
    let left = cancel(json!(attempt)).await.unwrap();
    assert_eq!(
        left["signIn"],
        json!({ "attempt": attempt, "step": "failed", "cause": "cancelled" })
    );
    *world.kept.full.lock().unwrap() = true;
    let begin = json!({ "requestId": "r", "region": "us-west-2" });
    let unrecorded = ask::<AwsSignInBegin>(&world.area, &by, begin).await;
    assert_eq!(
        unrecorded,
        Err((Happened::Unknown, "audit_unavailable", None))
    );
}
