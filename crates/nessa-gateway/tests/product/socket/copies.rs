use super::*;

use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem};
use nessa_artifacts::application::{
    ArtifactOwner, ArtifactWrite, CommentWrite, VersionAsk, VersionDraft, WriteTarget,
};
use nessa_artifacts::domain::{
    CommentAnchor, CommentAuthorKind, CommentChange, CommentId, CommentText, WholeWriter,
};
use nessa_auth::domain::{AppNamespace, Owner};
use nessa_copies::application::CopySource;
use nessa_copies::domain::SourceProblem;
use nessa_sdk::application::agent_execution::permissions::ActionContext;
use nessa_sdk::application::agent_execution::sessions::{ArtifactId, ArtifactName, ArtifactSource};
use nessa_sdk::domain::agent_execution::leases::LeaseId;
use nessa_sdk::domain::common::value_objects::MediaType;

use crate::nessa_cloud::copies::infrastructure::{ChatFacts, CopiedComments};
use crate::product::copied_chats::written;

const CHAT: &str = "00000000-0000-4000-8000-000000000001";

struct Chats;

#[async_trait]
impl ChatFacts for Chats {
    async fn title(&self, conversation: &ConversationId) -> Option<String> {
        (conversation.to_string() == CHAT).then(|| "Trip plans".into())
    }

    async fn comments_file(&self, comments: CopiedComments) -> Result<Vec<u8>, SourceProblem> {
        written(None, &OrganizationId::new("organization").unwrap(), comments).await
    }
}

fn by(who: &str) -> ActionContext {
    ActionContext::new(who, "desktop", uuid::Uuid::new_v4().to_string()).unwrap()
}

impl Computer {
    fn opens_its_artifacts(&self) {
        self.copied.bind(
            self.artifacts.clone(),
            self.session.context().organization_id().clone(),
            Arc::new(Chats),
        );
    }

    fn me(&self) -> String {
        self.session.context().principal_id().as_str().to_owned()
    }

    async fn publishes(&self, person: &str, app: AppNamespace, name: &str, text: &str) -> ArtifactId {
        let organization = self.session.context().organization_id().clone();
        let target = WriteTarget::Named {
            conversation: ConversationId::new(CHAT).unwrap(),
            owner: ArtifactOwner {
                owner: Owner::person(organization, PrincipalId::new(person).unwrap()),
                app,
            },
            name: ArtifactName::new(name).unwrap(),
            fresh: ArtifactId::from_bytes(*uuid::Uuid::new_v4().as_bytes()),
        };
        self.stores(target, VersionAsk::Publish, person, text).await
    }

    async fn rewrites(&self, id: ArtifactId, base: u32, text: &str) {
        let target = WriteTarget::Artifact {
            id,
            conversation: None,
        };
        let ask = VersionAsk::Whole {
            base,
            by: WholeWriter::Person,
            replaced: None,
        };
        self.stores(target, ask, &self.me(), text).await;
    }

    async fn stores(
        &self,
        target: WriteTarget,
        ask: VersionAsk,
        person: &str,
        text: &str,
    ) -> ArtifactId {
        let write = ArtifactWrite {
            target,
            ask,
            request: None,
            version: VersionDraft {
                media_type: MediaType::parse("text/markdown").unwrap(),
                source: ArtifactSource::Lease {
                    lease: LeaseId::new("lease").unwrap(),
                    turn: None,
                },
                author: by(person),
                contributors: Vec::new(),
                recorded_at_ms: NOW_MS,
            },
        };
        self.artifacts.write(text.into(), write).await.unwrap().id
    }

    async fn writes(&self, name: &str, text: &str) -> ArtifactId {
        self.publishes(&self.me(), AppNamespace::Nessa, name, text).await
    }

    async fn comments(&self, artifact: ArtifactId, at_ms: u64, change: CommentChange) {
        let written = CommentWrite {
            artifact,
            by: by(&self.me()),
            written_by: CommentAuthorKind::Person,
            execution: None,
            at_ms,
            change,
        };
        self.artifacts.comment(written).await.unwrap();
    }

    async fn catches_up(&self) {
        for _ in 0..60 {
            if matches!(self.copies.copies.work().await, Turn::Rest(rest) if !rest.is_zero()) {
                return;
            }
        }
        panic!("the copies did not settle");
    }

    async fn turns_copies_on(&self, request: &str) {
        let on = json!({"requestId": request, "on": true});
        self.asks("copies.set", on).await;
        self.catches_up().await;
        assert_eq!(self.copies_state().await["state"], "up_to_date");
    }

    async fn copies_state(&self) -> Value {
        self.asks("copies.status", json!({})).await
    }

    async fn listed(&self, computer: &str) -> Vec<Value> {
        let page = json!({"computerId": computer});
        let page = self.asks("copies.list", page).await;
        page["copies"].as_array().unwrap().clone()
    }

    async fn reads(&self, computer: &str, artifact: ArtifactId, version: u32) -> Vec<u8> {
        let asked = json!({
            "computerId": computer, "artifactId": artifact.to_string(), "version": version, "offset": 0,
        });
        let read = self.asks("copies.read", asked).await;
        let data = read["data"].as_str().unwrap();
        base64::engine::general_purpose::STANDARD.decode(data).unwrap()
    }

    async fn signs_out(&self) -> Result<(), String> {
        let caller = CloudCaller {
            organization_id: "organization".into(),
            principal_id: "person".into(),
            credential_id: "credential".into(),
        };
        let done = self.connections.disconnect(caller).await;
        done.map(drop).map_err(|error| format!("{error:?}"))
    }
}

async fn a_computer_with_copies() -> (Clouds, Computer, Computer, ArtifactId) {
    let (clouds, first, second, _) = computers_and_clouds().await;
    first.opens_its_artifacts();
    second.opens_its_artifacts();
    has_a_key(&first).await;
    let plan = first.writes("plan.md", "one").await;
    first.turns_copies_on("on").await;
    (clouds, first, second, plan)
}

fn text(text: &str) -> CommentText {
    CommentText::new(text).unwrap()
}

fn comment_id(n: u8) -> CommentId {
    CommentId::from_bytes([n; 16])
}

#[tokio::test]
async fn spec_copy_016_another_computer_lists_and_reads_what_this_one_copied() {
    let (clouds, first, second, plan) = a_computer_with_copies().await;
    let notes = AppNamespace::extension("notes").unwrap();
    let of_an_app = first.publishes(&first.me(), notes, "list.md", "milk").await;
    let anothers = first
        .publishes("somebody", AppNamespace::Nessa, "theirs.md", "theirs")
        .await;
    first.rewrites(plan, 1, "two").await;
    first.copies.copies.look_now();
    first.catches_up().await;
    let status = first.copies_state().await;
    assert_eq!((&status["state"], &status["copied"]), (&json!("up_to_date"), &json!(2)));
    assert!(clouds.copies.copy_at(&first.device(), &anothers.to_string()).is_none());

    let ids = [plan, of_an_app, anothers].map(|id| id.to_string());
    let found = first.asks("copies.find", json!({"artifactIds": ids})).await;
    let states: Vec<_> = found["copies"].as_array().unwrap().iter().map(|one| {
        (one["artifactId"].as_str().unwrap().to_owned(), one["state"].clone())
    }).collect();
    assert_eq!(states, [(ids[0].clone(), json!("copied")), (ids[1].clone(), json!("copied"))]);

    lets_in(&first, &second).await;
    let computers = second.asks("copies.computers", json!({})).await;
    let rows = computers["computers"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["computerId"], first.device());
    let listed = second.listed(&first.device()).await;
    let row = listed.iter().find(|one| one["name"] == "plan.md").unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!((&row["version"], &row["kind"]), (&json!(2), &json!("document")));
    assert_eq!(second.reads(&first.device(), plan, 2).await, b"two");
    assert_eq!(second.reads(&first.device(), plan, 1).await, b"one");
    for asked in [json!({"computerId": second.device()}), json!({"computerId": format!("device_{:032x}", 9)})] {
        assert_eq!(second.refuses("copies.list", asked).await, "computer_not_found");
    }
}

#[tokio::test]
async fn spec_copy_017_every_comment_and_reply_is_in_the_copy() {
    let (clouds, first, _, plan) = a_computer_with_copies().await;
    let minute = |n: u64| NOW_MS + n * 60_000;
    for n in 0..40 {
        let thread = CommentChange::Thread {
            id: comment_id(n),
            version: 1,
            anchor: (n == 0).then(|| CommentAnchor::new("one", "", "").unwrap()),
            text: text(&format!("thread {n}")),
        };
        first.comments(plan, minute(u64::from(n)), thread).await;
    }
    for n in 0..45 {
        let reply = CommentChange::Reply {
            thread: comment_id(0),
            id: comment_id(100 + n),
            text: text(&format!("reply {n}")),
        };
        first.comments(plan, minute(40 + u64::from(n)), reply).await;
    }
    first.rewrites(plan, 1, "two").await;
    let (me, id) = (first.me(), plan.to_string());
    let read = first.copied.artifact(&me, &id).await.unwrap();
    assert_eq!(read.chat_title.as_deref(), Some("Trip plans"));
    let file: Value = serde_json::from_slice(&read.comments.unwrap()).unwrap();
    let threads = file["comments"].as_array().unwrap();
    assert_eq!(threads.len(), 40);
    assert!(file.get("next").is_none());
    let says = |rows: &Value| -> Vec<String> {
        let rows = rows.as_array().unwrap().iter();
        rows.map(|one| one["text"].as_str().unwrap().to_owned()).collect()
    };
    let named = |what: &str, count| (0..count).map(|n| format!("{what} {n}")).collect::<Vec<_>>();
    assert_eq!(says(&file["comments"]), named("thread", 40));
    assert_eq!(says(&threads[0]["replies"]), named("reply", 45));
    assert_eq!(threads[0]["outdated"], true);
    assert_eq!(threads[1]["outdated"], false);

    first.copies.copies.look_now();
    first.catches_up().await;
    let copy = clouds.copies.copy_at(&first.device(), &plan.to_string());
    assert_eq!(copy.unwrap().parts.len(), 3);
}

#[tokio::test]
async fn spec_copy_018_signing_out_leaves_no_copy_of_this_computer() {
    let (clouds, first, _, plan) = a_computer_with_copies().await;
    let device = first.device();
    assert!(clouds.copies.copy_at(&device, &plan.to_string()).is_some());
    first.signs_out().await.unwrap();
    assert_eq!(clouds.copies.copies_held(), 0);
    assert!(!clouds.copies.is_open(&device));
    first.rewrites(plan, 1, "after").await;
    first.copies.copies.look_now();
    first.catches_up().await;
    clouds.copies.late_requests_arrive();
    assert_eq!(clouds.copies.copies_held(), 0);
    assert_eq!(first.copies_state().await["state"], "off");
    let list = json!({"computerId": device});
    has_code(&first, "copies.list", list, "nessa_cloud_not_connected").await;

    first.signs_in().await;
    first.turns_copies_on("again").await;
    assert_eq!(first.reads(&device, plan, 2).await, b"after");
}

#[tokio::test]
async fn spec_copy_018_copies_can_start_again_after_a_sign_out_whose_history_failed() {
    let (_, first, _, _) = a_computer_with_copies().await;
    first.cloud_audit.refuses_the_end.store(true, Ordering::SeqCst);
    assert!(first.signs_out().await.is_err());
    first.cloud_audit.refuses_the_end.store(false, Ordering::SeqCst);
    first.signs_in().await;
    first.turns_copies_on("again").await;
}

#[tokio::test]
async fn spec_copy_019_a_new_account_key_seals_every_copy_again() {
    let (clouds, first, second, plan) = a_computer_with_copies().await;
    first.writes("more.md", "more").await;
    first.copies.copies.look_now();
    first.catches_up().await;
    lets_in(&first, &second).await;
    let copy = || clouds.copies.copy_at(&first.device(), &plan.to_string()).unwrap();
    let before = copy();
    let away = json!({"requestId": "away", "deviceId": second.device()});
    first.asks("accountKey.removeDevice", away).await;
    let keys = first.keeper.keys().await.unwrap();
    for _ in 0..60 {
        clouds.keys.use_versions(vec![copy().key]);
        match keys.keep_up().await {
            Ok(Upkept::Resting) => break,
            Ok(_) | Err(AccountKeyProblem::Service(KeyServiceProblem::KeyInUse)) => {}
            Err(problem) => panic!("{problem:?}"),
        }
    }
    assert_eq!(first.state().await["state"], "ready");
    let after = copy();
    assert_eq!(after.key.version, before.key.version + 1);
    assert_eq!(after.account_key_version, before.account_key_version + 1);
    assert_eq!(first.reads(&first.device(), plan, 1).await, b"one");
    first.catches_up().await;
    assert_eq!(first.copies_state().await["state"], "up_to_date");
}

#[tokio::test]
async fn spec_copy_020_each_refusal_has_its_own_code() {
    let (_, mut first, second, _) = {
        let (clouds, first, second, code) = computers_and_clouds().await;
        first.opens_its_artifacts();
        (clouds, first, second, code)
    };
    let on = json!({"requestId": "on", "on": true});
    has_code(&first, "copies.set", on.clone(), "account_key_missing").await;
    has_a_key(&first).await;
    let gone = format!("{:032x}", 7);
    let one = json!({"requestId": "one", "artifactId": gone, "copy": false});
    has_code(&first, "copies.setArtifact", one, "artifact_not_found").await;
    first.turns_copies_on("on").await;
    let reused = json!({"requestId": "on", "on": false});
    has_code(&first, "copies.set", reused, "request_conflict").await;
    let read = json!({"computerId": first.device(), "artifactId": gone, "version": 1, "offset": 0});
    has_code(&first, "copies.read", read, "copy_not_found").await;
    has_code(&second, "copies.set", on, "account_key_missing").await;
    first.vault.lock(&first.window.lease()).unwrap();
    has_code(&first, "copies.computers", json!({}), "vault_locked").await;
    first.state.accounts.copies = None;
    has_code(&first, "copies.status", json!({}), "nessa_cloud_not_configured").await;
    first.state.accounts.nessa_cloud = Some(first.connections.clone());
    has_code(&first, "copies.status", json!({}), "copies_storage_unavailable").await;
}

#[tokio::test]
async fn spec_copy_020_params_outside_the_contract_are_refused() {
    let (first, _, _) = two_computers().await;
    first.opens_its_artifacts();
    let artifact = format!("{:032x}", 1);
    let device = first.device();
    let many = |count: usize| json!({"artifactIds": vec![artifact.clone(); count]});
    let long = "x".repeat(257);
    for (method, params) in [
        ("copies.status", json!({"extra": 1})),
        ("copies.set", json!({"requestId": "", "on": true})),
        ("copies.set", json!({"requestId": long, "on": true})),
        ("copies.setArtifact", json!({"requestId": "a", "artifactId": "x", "copy": true})),
        ("copies.setArtifact", json!({"requestId": "a", "artifactId": artifact.replace('0', "A"), "copy": true})),
        ("copies.computers", json!({"cursor": ""})),
        ("copies.list", json!({"computerId": "device_1"})),
        ("copies.list", json!({"computerId": device, "cursor": "x".repeat(513)})),
        ("copies.find", many(0)),
        ("copies.find", many(101)),
        ("copies.read", json!({"computerId": device, "artifactId": "x", "version": 1, "offset": 0})),
        ("copies.read", json!({"computerId": device, "artifactId": artifact, "version": 0, "offset": 0})),
    ] {
        has_code(&first, method, params, "invalid_request").await;
    }
    first.asks("copies.find", many(100)).await;
}

#[tokio::test]
async fn spec_copy_021_a_key_made_later_starts_the_copies_that_wait_for_it() {
    let (clouds, first, _, _) = computers_and_clouds().await;
    first.opens_its_artifacts();
    let plan = first.writes("plan.md", "one").await;
    let keys = first.keeper.keys().await.unwrap();
    let running = tokio::spawn(first.copies.clone().run(keys.ready(), keys.keys_replaced()));
    has_a_key(&first).await;
    first.asks("copies.set", json!({"requestId": "on", "on": true})).await;
    let there = async {
        while clouds.copies.copy_at(&first.device(), &plan.to_string()).is_none() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), there).await.unwrap();
    running.abort();
}
