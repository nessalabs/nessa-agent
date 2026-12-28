mod support;

use nessa_github::application::GithubApp;
use nessa_github_https::GithubHttps;
use nessa_github_provider::application::ports::IntentRecords;
use nessa_github_provider::application::provider::GithubProvider;
use nessa_github_provider::application::sign_in::SignInStore;
use nessa_github_provider::domain::intent::IntentRecord;
use nessa_github_provider::infrastructure::contract::Contract;
use nessa_github_provider::infrastructure::github::GraphGithub;
use nessa_github_provider::infrastructure::intent_files::IntentFiles;
use nessa_github_provider::infrastructure::lineage_files::LineageFiles;
use nessa_github_provider::infrastructure::mcp;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Arc, Mutex};
use support::fake_github::{self, Shared, World, REFRESH, TOKEN};
use support::sign_ins::{account, SignIns};

fn signed_in_with(token: &str, refresh: Option<&str>) -> Arc<SignIns> {
    SignIns::signed_in_as(&account(7, token, refresh))
}

fn signed_in(token: &str) -> Arc<SignIns> {
    signed_in_with(token, None)
}

struct Session {
    provider: GithubProvider,
    contract: Contract,
}

impl Session {
    fn new(app: &str, data: &Path, sign_ins: Arc<SignIns>) -> Self {
        let api = Arc::new(GithubHttps::new(GithubApp::parse(app.as_bytes()).unwrap()).unwrap());
        Self {
            provider: GithubProvider::new(
                Arc::new(GraphGithub::new(api, sign_ins)),
                Arc::new(IntentFiles::new(data.to_path_buf()).unwrap()),
                Arc::new(LineageFiles::new(data).unwrap()),
            ),
            contract: Contract::load().unwrap(),
        }
    }

    async fn rpc(&self, method: &str, params: Value) -> Value {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let reply = mcp::answer(&self.provider, &self.contract, &request.to_string())
            .await
            .unwrap();
        assert!(reply.get("error").is_none(), "{reply}");
        reply["result"].clone()
    }

    async fn call(&self, name: &str, arguments: Value) -> Result<Value, String> {
        let result = self
            .rpc("tools/call", json!({"name": name, "arguments": arguments}))
            .await;
        let value = result["structuredContent"].clone();
        if result["isError"] == true {
            Err(value["code"].as_str().unwrap().to_owned())
        } else {
            Ok(value)
        }
    }

    async fn open(&self, scope: &str) -> Result<Value, String> {
        self.call("provider_open", json!({"scope": scope})).await
    }

    async fn drain(&self, scope: &str, mut cursor: Value) -> (Vec<Value>, Value) {
        let mut changes = Vec::new();
        for _ in 0..64 {
            let page = self
                .call(
                    "provider_changed",
                    json!({"scope": scope, "cursor": cursor}),
                )
                .await
                .unwrap()["page"]
                .clone();
            changes.extend(page["changes"].as_array().unwrap().iter().cloned());
            cursor = page["cursor"].clone();
            if page["more"] == false {
                return (changes, cursor);
            }
        }
        panic!("the listing never ended");
    }

    async fn read(&self, scope: &str, handle: &str, version: &str) -> Result<Value, String> {
        self.call(
            "provider_read",
            json!({"scope": scope, "handle": handle, "version": version}),
        )
        .await
    }
}

fn version_of(changes: &[Value], handle: &str) -> String {
    changes
        .iter()
        .rev()
        .find(|change| change["handle"] == handle)
        .unwrap_or_else(|| panic!("{handle} not listed"))["version"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn world() -> (Shared, String, tempfile::TempDir) {
    let mut world = World::new();
    world.add_repo(101, "acme/api");
    world.add_repo(202, "acme/web");
    let world = Arc::new(Mutex::new(world));
    let app = fake_github::start(world.clone()).await;
    (world, app, tempfile::tempdir().unwrap())
}

const A: &str = "repository-101";
const B: &str = "repository-202";

#[tokio::test(flavor = "multi_thread")]
async fn lists_reads_and_follows_edits_by_node_id() {
    let (world, app, data) = world().await;
    let (first, second) = {
        let mut world = world.lock().unwrap();
        let first = world.add_issue(101, "Uploads fail");
        let second = world.add_issue(101, "Retry later");
        world.add_comment(&first, "Seen on Safari");
        (first, second)
    };
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    let tools = session.rpc("tools/list", json!({})).await;
    assert_eq!(tools["tools"].as_array().unwrap().len(), 7);
    assert_eq!(
        session.open(A).await.unwrap()["capabilities"],
        json!(["read", "comment", "react", "poll"])
    );

    let (changes, cursor) = session.drain(A, Value::Null).await;
    assert_eq!(changes.len(), 2);
    assert_eq!(
        changes[0]["address"],
        json!({"scope": A, "item": "acme/api#1"})
    );
    let version = version_of(&changes, &first);
    let read = session.read(A, &first, &version).await.unwrap();
    assert_eq!(read["content"]["title"], "Uploads fail");
    assert_eq!(read["content"]["comments"][0]["body"], "Seen on Safari");
    assert_eq!(read["native"]["labels"][0]["name"], "bug");

    world.lock().unwrap().edit(&second, "Retry with backoff");
    let (changes, _) = session.drain(A, cursor).await;
    let edited = version_of(&changes, &second);
    assert_eq!(
        session.read(A, &second, &edited).await.unwrap()["content"]["title"],
        "Retry with backoff"
    );
    if changes.iter().any(|c| c["handle"] == first.as_str()) {
        assert_eq!(version_of(&changes, &first), version);
    }
    assert_eq!(
        session.read(A, &second, "stale").await,
        Err("conflict".into())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_item_carries_its_latest_comment_page() {
    let (world, app, data) = world().await;
    let issue = {
        let mut world = world.lock().unwrap();
        world.comment_page = 2;
        let issue = world.add_issue(101, "Long thread");
        for n in 0..5 {
            world.add_comment(&issue, &format!("comment {n}"));
        }
        issue
    };
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    session.open(A).await.unwrap();
    let (changes, _) = session.drain(A, Value::Null).await;
    let read = session
        .read(A, &issue, &version_of(&changes, &issue))
        .await
        .unwrap();
    let bodies: Vec<_> = read["content"]["comments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["body"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        bodies,
        (3..5).map(|n| format!("comment {n}")).collect::<Vec<_>>()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn posts_a_comment_once_per_intent_across_restarts() {
    let (world, app, data) = world().await;
    let issue = world.lock().unwrap().add_issue(101, "Uploads fail");
    let arguments = |intent: &str| json!({"scope": A, "handle": issue, "version": "any", "intent": intent, "body": "On it"});
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    session.open(A).await.unwrap();
    let first = session
        .call("provider_comment", arguments("intent-1"))
        .await
        .unwrap();
    let again = session
        .call("provider_comment", arguments("intent-1"))
        .await
        .unwrap();
    assert_eq!(first, again);
    drop(session);

    let restarted = Session::new(&app, data.path(), signed_in(TOKEN));
    restarted.open(A).await.unwrap();
    let after = restarted
        .call("provider_comment", arguments("intent-1"))
        .await
        .unwrap();
    assert_eq!(first, after);
    assert_eq!(world.lock().unwrap().posted.len(), 1);

    restarted
        .call("provider_comment", arguments("intent-2"))
        .await
        .unwrap();
    assert_eq!(world.lock().unwrap().posted.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_comment_whose_answer_never_came_is_uncertain_and_never_resent() {
    let (world, app, data) = world().await;
    let issue = world.lock().unwrap().add_issue(101, "Uploads fail");
    let arguments = json!({"scope": A, "handle": issue, "version": "any", "intent": "intent-1", "body": "On it"});
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    session.open(A).await.unwrap();
    IntentFiles::new(data.path().to_path_buf())
        .unwrap()
        .write("intent-1", &IntentRecord::Sending)
        .unwrap();
    assert_eq!(
        session.call("provider_comment", arguments.clone()).await,
        Err("uncertain".into())
    );
    assert!(world.lock().unwrap().posted.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn reactions_are_wanted_state_on_the_issue_and_its_comments() {
    let (world, app, data) = world().await;
    let (issue, comment) = {
        let mut world = world.lock().unwrap();
        let issue = world.add_issue(101, "Uploads fail");
        let comment = world.add_comment(&issue, "Seen on Safari");
        (issue, comment)
    };
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    session.open(A).await.unwrap();
    let react = |target: Value, reaction: &str, on: bool| {
        json!({"scope": A, "handle": issue, "version": "any", "intent": "i",
               "target": target, "reaction": reaction, "on": on})
    };
    for _ in 0..2 {
        session
            .call(
                "provider_react",
                react(json!({"kind": "issue"}), "+1", true),
            )
            .await
            .unwrap();
    }
    session
        .call(
            "provider_react",
            react(
                json!({"kind": "comment", "comment": comment}),
                "heart",
                true,
            ),
        )
        .await
        .unwrap();
    let (changes, _) = session.drain(A, Value::Null).await;
    let read = session
        .read(A, &issue, &version_of(&changes, &issue))
        .await
        .unwrap();
    assert_eq!(
        read["content"]["reactions"],
        json!([{"reaction": "+1", "count": 1, "mine": true}])
    );
    assert_eq!(
        read["content"]["comments"][0]["reactions"],
        json!([{"reaction": "heart", "count": 1, "mine": true}])
    );

    session
        .call(
            "provider_react",
            react(json!({"kind": "issue"}), "+1", false),
        )
        .await
        .unwrap();
    let (changes, _) = session.drain(A, Value::Null).await;
    let read = session
        .read(A, &issue, &version_of(&changes, &issue))
        .await
        .unwrap();
    assert_eq!(read["content"]["reactions"], json!([]));
    assert_eq!(
        session
            .call(
                "provider_react",
                react(
                    json!({"kind": "comment", "comment": "IC_missing"}),
                    "heart",
                    true
                ),
            )
            .await,
        Err("gone".into())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_provider_017_github_transfer_keeps_the_handle() {
    let (world, app, data) = world().await;
    let (deleted, moved) = {
        let mut world = world.lock().unwrap();
        (
            world.add_issue(101, "Delete me"),
            world.add_issue(101, "Move me"),
        )
    };
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    session.open(A).await.unwrap();
    session.open(B).await.unwrap();
    let (changes, _) = session.drain(A, Value::Null).await;
    let deleted_version = version_of(&changes, &deleted);
    let moved_version = version_of(&changes, &moved);

    world.lock().unwrap().delete(&deleted);
    world.lock().unwrap().transfer(&moved, 202);
    assert_eq!(
        session.read(A, &deleted, &deleted_version).await,
        Err("gone".into())
    );
    assert_eq!(
        session.read(A, &moved, &moved_version).await,
        Err("gone".into())
    );

    let (in_b, _) = session.drain(B, Value::Null).await;
    assert_eq!(in_b.len(), 1);
    assert_eq!(in_b[0]["handle"], moved.as_str());
    assert_eq!(
        in_b[0]["address"],
        json!({"scope": B, "item": "acme/web#1"})
    );
    let (in_a, _) = session.drain(A, Value::Null).await;
    assert!(in_a.is_empty(), "{in_a:?}");

    let moved_on = in_b[0]["version"].as_str().unwrap().to_owned();
    let read = session.read(B, &moved, &moved_on).await.unwrap();
    assert_eq!(read["content"]["title"], "Move me");
    session
        .call(
            "provider_comment",
            json!({"scope": B, "handle": moved, "version": moved_on, "intent": "after-move", "body": "still here"}),
        )
        .await
        .unwrap();
    let posted = world.lock().unwrap().posted.clone();
    assert_ne!(
        posted.last().unwrap().0,
        moved,
        "the comment went to the new issue"
    );
    let fresh = Session::new(&app, data.path(), signed_in(TOKEN));
    fresh.open(B).await.unwrap();
    let (again, _) = fresh.drain(B, Value::Null).await;
    assert_eq!(
        again[0]["handle"],
        moved.as_str(),
        "a restart keeps the followed handle"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_provider_017_github_transfer_through_an_unwatched_repository_keeps_the_handle() {
    let (world, app, data) = world().await;
    world.lock().unwrap().add_repo(303, "acme/docs");
    let moved = world.lock().unwrap().add_issue(101, "Move me twice");
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    session.open(A).await.unwrap();
    session.open("repository-303").await.unwrap();
    session.drain(A, Value::Null).await;

    let through = world.lock().unwrap().transfer(&moved, 202);
    world.lock().unwrap().transfer(&through, 303);

    let (in_c, _) = session.drain("repository-303", Value::Null).await;
    assert_eq!(in_c.len(), 1, "{in_c:?}");
    assert_eq!(
        in_c[0]["handle"],
        moved.as_str(),
        "a transfer through a repository nobody watched still keeps the first handle"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn losing_the_repository_or_the_token_revokes_and_an_outage_is_unavailable() {
    let (world, app, data) = world().await;
    let issue = world.lock().unwrap().add_issue(101, "Uploads fail");
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    assert_eq!(session.open("repository-999").await, Err("revoked".into()));
    assert_eq!(session.open("project-1").await, Err("revoked".into()));
    session.open(A).await.unwrap();
    let (changes, cursor) = session.drain(A, Value::Null).await;
    let version = version_of(&changes, &issue);

    world.lock().unwrap().down = true;
    assert_eq!(
        session
            .call("provider_changed", json!({"scope": A, "cursor": cursor}))
            .await,
        Err("unavailable".into())
    );
    assert_eq!(
        session
            .call(
                "provider_comment",
                json!({"scope": A, "handle": issue, "version": version, "intent": "x", "body": "hi"}),
            )
            .await,
        Err("unavailable".into())
    );
    world.lock().unwrap().down = false;

    world.lock().unwrap().repo_mut(101).readable = false;
    assert_eq!(
        session.read(A, &issue, &version).await,
        Err("revoked".into())
    );
    assert_eq!(
        session
            .call("provider_changed", json!({"scope": A, "cursor": cursor}))
            .await,
        Err("revoked".into())
    );

    let stranger = Session::new(&app, data.path(), signed_in("someone-else"));
    assert_eq!(stranger.open(B).await, Err("revoked".into()));
    let signed_out = Session::new(&app, data.path(), SignIns::signed_out());
    assert_eq!(signed_out.open(B).await, Err("revoked".into()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cursor_from_another_scope_or_garbage_has_expired() {
    let (world, app, data) = world().await;
    world.lock().unwrap().add_issue(101, "Uploads fail");
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    session.open(A).await.unwrap();
    session.open(B).await.unwrap();
    let (_, cursor) = session.drain(A, Value::Null).await;
    for cursor in [cursor, json!("not-a-cursor")] {
        assert_eq!(
            session
                .call("provider_changed", json!({"scope": B, "cursor": cursor}))
                .await,
            Err("cursorExpired".into())
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn serves_the_issue_details_page_and_refuses_bad_arguments() {
    let (_world, app, data) = world().await;
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    let describe = session.call("provider_describe", json!({})).await.unwrap();
    let uri = describe["slots"][0]["uri"].as_str().unwrap().to_owned();
    let page = session.rpc("resources/read", json!({"uri": uri})).await;
    assert_eq!(page["contents"][0]["mimeType"], "text/html;profile=mcp-app");
    let html = page["contents"][0]["text"].as_str().unwrap();
    assert!(!html.contains("fetch(") && !html.contains("http://") && !html.contains("<img"));

    let request = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {"name": "provider_open", "arguments": {"scope": A, "extra": 1}}});
    let reply = mcp::answer(&session.provider, &session.contract, &request.to_string())
        .await
        .unwrap();
    assert_eq!(reply["error"]["code"], -32602);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_expired_token_is_refreshed_once_and_kept() {
    let (world, app, data) = world().await;
    let store = signed_in_with("expired", Some(REFRESH));
    let session = Session::new(&app, data.path(), store.clone());
    session.open(A).await.unwrap();
    session.open(B).await.unwrap();
    assert_eq!(world.lock().unwrap().refreshes, 1);
    let kept = store.current().unwrap();
    assert_eq!(kept.token.expose(), TOKEN);
    assert_eq!(kept.refresh_token.unwrap().expose(), REFRESH);

    let refused = Session::new(&app, data.path(), signed_in_with("expired", Some("wrong")));
    assert_eq!(refused.open(A).await, Err("revoked".into()));
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_out_stops_a_running_provider_and_signing_in_again_resumes_it() {
    let (world, app, data) = world().await;
    world.lock().unwrap().add_issue(101, "Uploads fail");
    let store = signed_in(TOKEN);
    let session = Session::new(&app, data.path(), store.clone());
    session.open(A).await.unwrap();
    store.sign_out().unwrap();
    assert_eq!(
        session
            .call("provider_changed", json!({"scope": A, "cursor": null}))
            .await,
        Err("revoked".into())
    );
    store.sign_in(&account(7, TOKEN, None));
    assert_eq!(session.drain(A, Value::Null).await.0.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sign_out_during_a_refresh_stays_signed_out() {
    let (world, app, data) = world().await;
    let store = signed_in_with("expired", Some(REFRESH));
    let signing_out = store.clone();
    world.lock().unwrap().on_refresh = Some(Box::new(move || signing_out.sign_out().unwrap()));
    let session = Session::new(&app, data.path(), store.clone());
    assert_eq!(session.open(A).await, Err("revoked".into()));
    assert_eq!(store.current(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_comment_too_big_for_a_reply_is_left_out_of_the_item() {
    let (world, app, data) = world().await;
    let issue = {
        let mut world = world.lock().unwrap();
        let issue = world.add_issue(101, "Quotes");
        world.add_comment(&issue, &"\"".repeat(300_000));
        issue
    };
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    session.open(A).await.unwrap();
    let (changes, _) = session.drain(A, Value::Null).await;
    let read = session
        .read(A, &issue, &version_of(&changes, &issue))
        .await
        .unwrap();
    assert_eq!(read["content"]["comments"], serde_json::json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refresh_that_finds_another_account_signed_in_does_not_act_for_it() {
    let (world, app, data) = world().await;
    let issue = world.lock().unwrap().add_issue(101, "Uploads fail");
    let store = signed_in_with("expired", Some(REFRESH));
    let switching = store.clone();
    world.lock().unwrap().on_refresh = Some(Box::new(move || {
        switching.sign_in(&account(8, TOKEN, None));
    }));
    let session = Session::new(&app, data.path(), store);
    assert_eq!(session.open(A).await, Err("revoked".into()));
    assert_eq!(
        session
            .call(
                "provider_comment",
                json!({"scope": A, "handle": issue, "version": "any", "intent": "i", "body": "hi"}),
            )
            .await,
        Err("revoked".into())
    );
    assert!(world.lock().unwrap().posted.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_never_acts_for_a_sign_in_that_replaced_the_one_it_started_with() {
    let (world, app, data) = world().await;
    let issue = world.lock().unwrap().add_issue(101, "Uploads fail");
    let store = signed_in(TOKEN);
    let session = Session::new(&app, data.path(), store.clone());
    session.open(A).await.unwrap();
    let (changes, _) = session.drain(A, Value::Null).await;
    let version = version_of(&changes, &issue);
    let switching = store.clone();
    world.lock().unwrap().on_read = Some(Box::new(move || {
        switching.sign_in(&account(8, TOKEN, None));
    }));
    assert_eq!(
        session
            .call(
                "provider_comment",
                json!({"scope": A, "handle": issue, "version": version, "intent": "i", "body": "hi"}),
            )
            .await,
        Err("revoked".into())
    );
    assert_eq!(
        session
            .call(
                "provider_react",
                json!({"scope": A, "handle": issue, "version": version, "intent": "r",
                       "target": {"kind": "issue"}, "reaction": "+1", "on": true}),
            )
            .await,
        Err("revoked".into())
    );
    let world = world.lock().unwrap();
    assert!(world.posted.is_empty());
    assert_eq!(store.current().unwrap().account.id, 8);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issue_whose_comments_outgrow_a_reply_reads_its_latest_that_fit() {
    let (world, app, data) = world().await;
    let heavy = {
        let mut world = world.lock().unwrap();
        let heavy = world.add_issue(101, "Heavy");
        for n in 0..20 {
            world.add_comment(&heavy, &format!("{n:02}{}", "x".repeat(30_000)));
        }
        heavy
    };
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    session.open(A).await.unwrap();
    let (changes, _) = session.drain(A, Value::Null).await;
    let read = session
        .read(A, &heavy, &version_of(&changes, &heavy))
        .await
        .unwrap();
    assert!(read["content"].to_string().len() <= 320 * 1024);
    let comments = read["content"]["comments"].as_array().unwrap();
    assert!(!comments.is_empty() && comments.len() < 20);
    assert!(comments.last().unwrap()["body"]
        .as_str()
        .unwrap()
        .starts_with("19"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issue_too_big_for_one_answer_still_syncs_with_fewer_comments() {
    let (world, app, data) = world().await;
    let (heavy, light) = {
        let mut world = world.lock().unwrap();
        let heavy = world.add_issue(101, "Huge thread");
        for n in 0..100 {
            world.add_comment(&heavy, &format!("{n:02}{}", "x".repeat(50_000)));
        }
        let light = world.add_issue(101, "After it");
        (heavy, light)
    };
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    session.open(A).await.unwrap();
    let (changes, _) = session.drain(A, Value::Null).await;
    let version = version_of(&changes, &heavy);
    assert!(!version_of(&changes, &light).is_empty());
    let read = session.read(A, &heavy, &version).await.unwrap();
    let comments = read["content"]["comments"].as_array().unwrap();
    assert!(!comments.is_empty() && comments.len() <= 10);
    assert!(comments.last().unwrap()["body"]
        .as_str()
        .unwrap()
        .starts_with("99"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_issue_still_listed_where_it_was_before_a_transfer_is_left_to_its_new_scope() {
    let (world, app, data) = world().await;
    let moved = world.lock().unwrap().add_issue(101, "Move me");
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    session.open(A).await.unwrap();
    session.open(B).await.unwrap();
    let (_, cursor) = session.drain(A, Value::Null).await;
    {
        let mut world = world.lock().unwrap();
        let landed = world.transfer(&moved, 202);
        world.still_listed.push((101, landed));
    }
    let (in_a, _) = session.drain(A, cursor).await;
    assert!(in_a.is_empty(), "{in_a:?}");
    let (in_b, _) = session.drain(B, Value::Null).await;
    assert_eq!(in_b.len(), 1);
    assert_eq!(in_b[0]["handle"], moved.as_str());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transfer_redirected_by_repository_name_keeps_the_handle() {
    let (world, app, data) = world().await;
    let moved = world.lock().unwrap().add_issue(101, "Move me");
    world.lock().unwrap().add_issue(101, "Stay");
    let session = Session::new(&app, data.path(), signed_in(TOKEN));
    session.open(A).await.unwrap();
    session.open(B).await.unwrap();
    session.drain(A, Value::Null).await;
    {
        let mut world = world.lock().unwrap();
        world.named_redirects = true;
        world.transfer(&moved, 202);
    }
    let (in_b, _) = session.drain(B, Value::Null).await;
    assert_eq!(in_b.len(), 1);
    assert_eq!(in_b[0]["handle"], moved.as_str());
}
