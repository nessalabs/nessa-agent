use super::*;
use axum::{
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json, Router,
};
use std::{
    os::unix::fs::PermissionsExt,
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy)]
enum Mode {
    Public,
    Draft,
    Foreign,
    StaleRevision,
    Displaced,
    Reversed,
    Swap,
    LastPartial,
    Repeated,
    Shift,
    Stable,
    ReusedBoundary,
    Renumbered,
    Missing,
    Partial,
    Private,
    Moved,
    Revoked,
    Limited,
    Reflected,
    Ambiguous,
    LongListing,
    NumberCollision,
    HandleCollision,
}

struct Mock {
    root: tempfile::TempDir,
    mode: Arc<Mutex<Mode>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Mock {
    fn drop(&mut self) {
        self.task.abort()
    }
}

async fn http(
    State((mode, secret)): State<(Arc<Mutex<Mode>>, String)>,
    request: Request,
) -> Response {
    let state = mode;
    let mode = *state.lock().unwrap();
    if request
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        != Some(&format!("Bearer {secret}"))
        || matches!(mode, Mode::Revoked)
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if matches!(mode, Mode::Limited) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let body = match request.uri().path() {
        "/repositories/42" if matches!(mode, Mode::Ambiguous) => {
            return r#"{"id":42,"full_name":"before/demo","private":true,"private":false,"visibility":"public"}"#.into_response();
        }
        "/repositories/42" => {
            json!({"id":if matches!(mode,Mode::Moved){43}else{42},"full_name":"before/demo","private":matches!(mode,Mode::Private),"visibility":"public"})
        }
        "/repositories/42/pulls/8" => {
            let mut pull: Value = serde_json::from_str(include_str!("github-review.json")).unwrap();
            match mode {
                Mode::Draft => pull["draft"] = json!(true),
                Mode::Foreign => pull["base"]["repo"]["id"] = json!(43),
                Mode::StaleRevision => pull["head"]["sha"] = json!("d".repeat(40)),
                _ => {}
            }
            pull
        }
        "/repositories/42/issues" => {
            let mut entries:Vec<_>=(1..=6).map(|number|json!({
                "number":number,"node_id":format!("opaque-{number}"),"title":format!("Issue {number}"),
                "state":"open","body":null,"comments":0,"labels":[{"name":"hold"}],"updated_at":"2026-11-29T22:11:29Z"
            })).collect();
            entries[4]["pull_request"] = json!({});
            if matches!(mode, Mode::Reflected) {
                entries[0]["body"] = json!(secret);
            }
            if matches!(mode, Mode::NumberCollision) {
                entries[4]["number"] = json!(1);
            }
            if matches!(mode, Mode::HandleCollision) {
                entries[1]["node_id"] = json!("opaque-1");
            }
            let query = request.uri().query().unwrap();
            match mode {
                Mode::Displaced | Mode::Reversed => {
                    let mut replacement = entries[0].clone();
                    replacement["node_id"] = json!("replacement");
                    entries[0]["number"] = json!(9);
                    entries.push(replacement);
                    if matches!(mode, Mode::Reversed) {
                        entries.reverse();
                    }
                }
                Mode::Swap => {
                    entries[0]["number"] = json!(6);
                    entries[5]["number"] = json!(1);
                }
                Mode::LastPartial if query.contains("per_page=5&page=2") => {
                    return "[".into_response()
                }
                Mode::Shift if query.contains("per_page=5&page=2") => {
                    *state.lock().unwrap() = Mode::Stable;
                    entries.remove(4);
                }
                Mode::Stable => {
                    entries.remove(4);
                }
                Mode::Repeated => entries[5]["node_id"] = json!("opaque-1"),
                Mode::ReusedBoundary => {
                    entries[4].as_object_mut().unwrap().remove("pull_request");
                    let mut seventh = entries[0].clone();
                    seventh["node_id"] = json!("opaque-7");
                    seventh["number"] = json!(7);
                    entries.push(seventh);
                    entries.remove(4);
                    entries.remove(0);
                    entries[4]["number"] = json!(5);
                }
                Mode::Renumbered => {
                    entries[0]["number"] = json!(9);
                    let mut replacement = entries[0].clone();
                    replacement["number"] = json!(1);
                    replacement["node_id"] = json!("replacement");
                    entries.insert(1, replacement);
                    if query.contains("since=") {
                        entries.truncate(2);
                    }
                }
                Mode::Missing if query.contains("since=") => entries.clear(),
                Mode::Missing => {
                    entries.remove(0);
                }
                Mode::Partial => return r#"[{"number":1,"node_id":"opaque-1"},"#.into_response(),
                _ => {}
            }
            let query = query.split("&since=").next().unwrap();
            if matches!(mode, Mode::LongListing) && !query.ends_with("per_page=50&page=11") {
                let page: usize = query.split("page=").last().unwrap().parse().unwrap();
                entries=(1..=50).map(|i|json!({"number":i+50*page,"node_id":format!("pr-{page}-{i}"),"pull_request":{}})).collect();
            } else if matches!(mode, Mode::LongListing) {
                entries = vec![entries[5].clone()];
            } else if query.ends_with("per_page=5&page=1") {
                entries.truncate(5)
            } else if query.ends_with("per_page=5&page=2") {
                entries.drain(..5);
            } else if !query.ends_with("per_page=50&page=1") {
                return StatusCode::BAD_REQUEST.into_response();
            }
            json!(entries)
        }
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    ([("date", "Sun, 29 Nov 2026 22:16:29 GMT")], Json(body)).into_response()
}

impl Mock {
    async fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let mode = Arc::new(Mutex::new(Mode::Public));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let secret = format!("synthetic-{}", uuid::Uuid::new_v4().simple());
        let path = root.path().join("github-fixture.json");
        std::fs::write(
            &path,
            json!({"port":port,"repository":42,"credential":secret}).to_string(),
        )
        .unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let app = Router::new()
            .fallback(http)
            .with_state((mode.clone(), secret));
        let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { root, mode, task }
    }

    async fn open(&self) -> (Github, Option<RepoIdentity>, ContentSchema) {
        let github = Github::fixture(&self.root.path().join("github-fixture.json")).unwrap();
        let (_, schema) = schemas().unwrap();
        let mut opened = None;
        let open = json!({"op":"open","body":{"scope":"repository-42"}});
        let capabilities = github.answer(&mut opened, &open, &schema).await.unwrap();
        assert_eq!(capabilities, json!({"capabilities":["read","poll"]}));
        (github, opened, schema)
    }
}

#[tokio::test]
async fn spec_provider_019_github_http_board() {
    let mock = Mock::new().await;
    let request = json!({"op":"changed","body":{"cursor":null}});
    let first = {
        let (github, mut opened, schema) = mock.open().await;
        github.answer(&mut opened, &request, &schema).await.unwrap()
    };
    assert_eq!(first["more"], false);
    assert_eq!(first["changes"].as_array().unwrap().len(), 5);
    let (github, mut opened, schema) = mock.open().await;
    let resume = json!({"op":"changed","body":{"cursor":first["cursor"]}});
    let next = github.answer(&mut opened, &resume, &schema).await.unwrap();
    assert_eq!(next["more"], false);
    let item = &next["changes"][4];
    assert_eq!(item["handle"], "opaque-6");
    let request = json!({"op":"read","body":{"handle":item["handle"],"version":item["version"],"continuation":null}});
    let read = github.answer(&mut opened, &request, &schema).await.unwrap();
    *mock.mode.lock().unwrap() = Mode::LongListing;
    assert_eq!(
        github.answer(&mut opened, &request, &schema).await.unwrap(),
        read
    );
    let bytes = read["data"]
        .as_str()
        .unwrap()
        .as_bytes()
        .chunks_exact(2)
        .map(|s| u8::from_str_radix(std::str::from_utf8(s).unwrap(), 16).unwrap())
        .collect::<Vec<_>>();
    let content: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(content["workflow"]["state"], "todo");
    assert_eq!(content["workflow"]["labels"], json!(["hold"]));
}

#[tokio::test]
async fn spec_provider_019_github_http_denied() {
    let mock = Mock::new().await;
    let (github, mut opened, schema) = mock.open().await;
    for (mode, code) in [
        (Mode::Private, "revoked"),
        (Mode::Moved, "revoked"),
        (Mode::Revoked, "revoked"),
        (Mode::Limited, "rateLimited"),
        (Mode::Reflected, "unavailable"),
        (Mode::Ambiguous, "unavailable"),
        (Mode::NumberCollision, "unavailable"),
        (Mode::HandleCollision, "unavailable"),
    ] {
        *mock.mode.lock().unwrap() = mode;
        let request = json!({"op":"changed","body":{"cursor":null}});
        assert_eq!(
            github
                .answer(&mut opened, &request, &schema)
                .await
                .unwrap_err(),
            code
        );
    }
}

#[test]
fn oversized_issue_is_unavailable_without_a_partial_chunk() {
    let (frame, _) = schemas().unwrap();
    let answer = json!({"v":1,"id":"read","direction":"reply","op":"read","classification":"shareable","body":{"data":"41".repeat(70_000),"next":null}});
    let result = bounded(answer, &frame);
    assert_eq!(
        result,
        json!({"v":1,"id":"read","direction":"failure","code":"unavailable"})
    );
    assert!(frame.is_valid(&result));
}

impl Mock {
    async fn poll(&self, mode: Mode, cursor: &Value) -> Reply<Value> {
        *self.mode.lock().unwrap() = mode;
        let (github, mut opened, schema) = self.open().await;
        let request = json!({"op":"changed","body":{"cursor":cursor}});
        github.answer(&mut opened, &request, &schema).await
    }

    fn deletions(&self, events: Value) {
        let path = self.root.path().join("github-fixture.json");
        let mut fixture: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        fixture["deletedIssues"] = events;
        std::fs::write(path, fixture.to_string()).unwrap();
    }
}

#[tokio::test]
async fn spec_provider_020_github_lineage() {
    let mock = Mock::new().await;
    let first = mock.poll(Mode::Public, &Value::Null).await.unwrap();
    let second = mock.poll(Mode::Public, &first["cursor"]).await.unwrap();
    let old = &first["changes"][0];
    let next = mock
        .poll(Mode::Renumbered, &second["cursor"])
        .await
        .unwrap();
    let moved = &next["changes"][0];
    assert_eq!(moved["handle"], old["handle"]);
    assert_eq!(moved["address"]["item"], "before/demo#9");
    assert_ne!(moved["version"], old["version"]);
    assert_eq!(next["changes"][1]["address"], old["address"]);
    assert_eq!(next["changes"][1]["handle"], "replacement");
}

#[tokio::test]
async fn spec_provider_020_github_withdrawal() {
    let mock = Mock::new().await;
    let first = mock.poll(Mode::Public, &Value::Null).await.unwrap();
    let second = mock.poll(Mode::Public, &first["cursor"]).await.unwrap();
    let empty = mock.poll(Mode::Missing, &second["cursor"]).await.unwrap();
    assert_eq!(empty["changes"], json!([]));
    let cursor = &empty["cursor"];
    mock.deletions(json!([{"repository":42,"node_id":"opaque-1"}]));
    for mode in [Mode::Partial, Mode::Public] {
        assert_eq!(mock.poll(mode, cursor).await, Err("unavailable"));
    }
    let removed = mock.poll(Mode::Missing, cursor).await.unwrap();
    assert_eq!(
        removed["changes"],
        json!([{"kind":"remove","handle":"opaque-1"}])
    );
    assert_eq!(mock.poll(Mode::Missing, cursor).await.unwrap(), removed);
    let after = mock.poll(Mode::Missing, &removed["cursor"]).await.unwrap();
    assert_eq!(after["changes"], json!([]));
    let (github, mut opened, schema) = mock.open().await;
    for (index, expected) in [(0, Err("revoked")), (1, Ok(json!({})))] {
        let old = &first["changes"][index];
        let visible =
            json!({"op":"visible","body":{"handle":old["handle"],"version":old["version"]}});
        assert_eq!(
            github.answer(&mut opened, &visible, &schema).await,
            expected
        );
    }
    mock.deletions(json!([{"repository":42,"node_id":"opaque-2"}]));
    assert_eq!(
        mock.poll(Mode::Missing, &after["cursor"]).await,
        Err("unavailable")
    );
    mock.deletions(json!([]));
    assert_eq!(
        mock.poll(Mode::Missing, &after["cursor"]).await,
        Err("unavailable")
    );
}

#[tokio::test]
async fn invalid_deletions_cannot_open_the_fixture() {
    let mock = Mock::new().await;
    let event = json!({"repository":42,"node_id":"opaque-1"});
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(mock.root.path().join("github-fixture.json")).unwrap(),
    )
    .unwrap();
    for events in [
        json!([{"repository":42,"node_id":fixture["credential"]}]),
        json!([{"repository":43,"node_id":"opaque-1"}]),
        json!([{"repository":42,"node_id":""}]),
        json!([event, event]),
    ] {
        mock.deletions(events);
        assert!(Github::fixture(&mock.root.path().join("github-fixture.json")).is_none());
    }
}

#[tokio::test]
async fn reused_boundary_number_restarts_the_scan_without_skipping_the_sixth_issue() {
    let mock = Mock::new().await;
    mock.deletions(
        json!([{"repository":42,"node_id":"opaque-1"},{"repository":42,"node_id":"opaque-5"}]),
    );
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    let old = json!({"repository":42,"name":"before/demo","pending":[1700000000,5,5],"since":null});
    let cursor = json!(URL_SAFE_NO_PAD.encode(old.to_string()));
    let replay = mock.poll(Mode::ReusedBoundary, &cursor).await.unwrap();
    assert_eq!(replay["more"], false);
    assert_eq!(replay["changes"][5]["handle"], "opaque-6");
    assert_eq!(replay["changes"][6]["handle"], "opaque-7");
    assert_eq!(replay["changes"][6]["address"]["item"], "before/demo#5");
}

#[tokio::test]
async fn moves_and_swaps_across_http_pages_commit_as_one_batch() {
    let mock = Mock::new().await;
    let first = mock.poll(Mode::Public, &Value::Null).await.unwrap();
    let cursor = &first["cursor"];
    for mode in [Mode::LastPartial, Mode::Repeated] {
        assert_eq!(mock.poll(mode, cursor).await, Err("unavailable"));
    }
    for mode in [Mode::Displaced, Mode::Reversed, Mode::Swap] {
        let reply = mock.poll(mode, cursor).await.unwrap();
        assert_eq!(reply["more"], false);
        let changes = reply["changes"].as_array().unwrap();
        let address = |id: &str| {
            changes.iter().find(|entry| entry["handle"] == id).unwrap()["address"]["item"]
                .as_str()
                .unwrap()
        };
        if matches!(mode, Mode::Swap) {
            assert_eq!(address("opaque-1"), "before/demo#6");
            assert_eq!(address("opaque-6"), "before/demo#1");
        } else {
            assert_eq!(address("opaque-1"), "before/demo#9");
            assert_eq!(address("replacement"), "before/demo#1");
        }
    }
}

#[tokio::test]
async fn a_pull_request_disappears_between_http_pages() {
    let mock = Mock::new().await;
    let initial = mock.poll(Mode::Public, &Value::Null).await.unwrap();
    let cursor = &initial["cursor"];
    assert_eq!(mock.poll(Mode::Shift, cursor).await, Err("unavailable"));
    let retry = mock.poll(Mode::Stable, cursor).await.unwrap();
    assert_eq!(retry["more"], false);
    assert_eq!(retry["changes"][4]["handle"], "opaque-6");
    assert_ne!(retry["cursor"], *cursor);
}

async fn linked() -> Mock {
    let mock = Mock::new().await;
    let path = mock.root.path().join("github-fixture.json");
    let mut fixture: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    fixture["review"] = json!({"issue":"opaque-1","node_id":"pr-8","number":8});
    std::fs::write(path, fixture.to_string()).unwrap();
    mock
}

#[tokio::test]
async fn spec_provider_021_github_review() {
    let mock = linked().await;
    let first = mock.poll(Mode::Public, &Value::Null).await.unwrap();
    let changes = first["changes"].as_array().unwrap();
    let review = changes.last().unwrap();
    assert_eq!(review["contentKind"], "review");
    assert_eq!(review["handle"], "pr-8");
    let (github, mut opened, schema) = mock.open().await;
    for descriptor in [&changes[0], &changes[1], review] {
        let request = json!({"op":"read","body":{"handle":descriptor["handle"],"version":descriptor["version"],"continuation":null}});
        let value = github.answer(&mut opened, &request, &schema).await.unwrap();
        let bytes = value["data"]
            .as_str()
            .unwrap()
            .as_bytes()
            .chunks_exact(2)
            .map(|s| u8::from_str_radix(std::str::from_utf8(s).unwrap(), 16).unwrap())
            .collect::<Vec<_>>();
        let content: Value = serde_json::from_slice(&bytes).unwrap();
        match descriptor["handle"].as_str().unwrap() {
            "opaque-1" => assert_eq!(content["reviewHandles"], json!(["pr-8"])),
            "opaque-2" => assert_eq!(content["reviewHandles"], json!([])),
            _ => {
                assert_eq!(
                    content["status"],
                    json!({"lifecycle":"open","mergeability":"unavailable","checks":"unavailable"})
                );
                for (index, sha) in ["b", "c"].iter().enumerate() {
                    assert_eq!(content["revisions"][index]["revision"], sha.repeat(40));
                    assert_eq!(
                        content["threads"][index]["anchor"]["revision"],
                        sha.repeat(40)
                    );
                    assert_eq!(content["threads"][index]["resolved"], index == 1);
                }
                assert_eq!(
                    content["threads"][0]["comments"][0]["body"],
                    "**Retry limit** should be `3`."
                );
                assert!(content["revisions"][1]["files"][0]["source"]["patch"]
                    .as_str()
                    .unwrap()
                    .contains("retries = 3"));
                let next = mock.poll(Mode::Draft, &first["cursor"]).await.unwrap();
                assert_ne!(
                    next["changes"].as_array().unwrap().last().unwrap()["version"],
                    review["version"]
                );
                assert_eq!(
                    github.answer(&mut opened, &request, &schema).await,
                    Err("conflict")
                );
            }
        }
    }
}

#[tokio::test]
async fn spec_provider_021_github_review_denied() {
    let mock = linked().await;
    assert_eq!(mock.poll(Mode::Foreign, &Value::Null).await, Err("revoked"));
    assert_eq!(
        mock.poll(Mode::StaleRevision, &Value::Null).await,
        Err("unavailable")
    );
    let (github, opened, schema) = mock.open().await;
    let link = github.review.as_ref().unwrap();
    let repo = opened.unwrap();
    let pull: Value = serde_json::from_str(include_str!("github-review.json")).unwrap();
    let original = link.project(&repo, &pull, &schema.validator).unwrap().0;
    for (pointer, replacement) in [
        ("/node_id", json!("pr-9")),
        ("/head/repo/private", json!(true)),
        ("/base/repo/visibility", json!("internal")),
        ("/head/repo/visibility", json!("private")),
        ("/head/repo/visibility", Value::Null),
        ("/fixtureRevisions/0/files/0/patch", Value::Null),
        (
            "/fixtureRevisions/0/reviewThreads/nodes/0/path",
            json!("missing"),
        ),
        (
            "/fixtureRevisions/1/reviewThreads/nodes/0/comments/pageInfo/hasNextPage",
            json!(true),
        ),
        (
            "/fixtureRevisions/1/reviewThreads/nodes/0/comments/nodes/0/commit/oid",
            json!("b".repeat(40)),
        ),
        ("/fixtureRevisions/1/reviewThreads/nodes/0/line", json!(0)),
        (
            "/fixtureRevisions/1/reviewThreads/nodes/0/isResolved",
            Value::Null,
        ),
        ("/fixtureRevisions/1/pullRequestId", json!("another")),
        (
            "/fixtureVerdicts",
            json!({"nodes":[{}],"totalCount":1,"pageInfo":{"hasPreviousPage":false,"hasNextPage":false}}),
        ),
    ] {
        let mut changed = pull.clone();
        *changed.pointer_mut(pointer).unwrap() = replacement;
        assert!(
            link.project(&repo, &changed, &schema.validator).is_err(),
            "{pointer}"
        );
    }
    for pointer in [
        "/fixtureRevisions/0/files/0/patch",
        "/fixtureRevisions/1/reviewThreads/nodes/0/comments/nodes/0/body",
    ] {
        let mut changed = pull.clone();
        *changed.pointer_mut(pointer).unwrap() = json!("updated");
        assert_ne!(
            link.project(&repo, &changed, &schema.validator).unwrap().0["version"],
            original["version"]
        );
    }
}
