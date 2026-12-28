use std::sync::Arc;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use nessa_changes::application::{Branches, FolderRefusal};
use nessa_contract_sessions::methods::{
    ProjectFilesGetBranch, ProjectFilesList, ProjectFilesRead, ProjectFilesSearch,
    ProjectsListBranches,
};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Handle, Refused};
use nessa_gateway_project_files::stand_ins::KeptProjectFiles;
use nessa_gateway_project_files::{ProjectFilesArea, ServiceProjectFiles};
use nessa_product_values::{Applied, ErrorCode, Method};
use serde_json::{json, Value};

type Told = Result<Value, (&'static str, Applied)>;

async fn by<M: Method>(area: &ProjectFilesArea, params: Value) -> Told
where
    ProjectFilesArea: Handle<M>,
{
    let params = serde_json::from_value(params).expect("params");
    let caller = owner(person("person", "org"));
    let refused = match Handle::<M>::handle(area, &caller, params).await {
        Ok(answer) => return Ok(serde_json::to_value(answer).expect("JSON")),
        Err(refused) => refused,
    };
    let (applied, reason): (_, &dyn ErrorCode) = match &refused {
        Refused::Because(own) => (Applied::No, own),
        Refused::Unknown(own) => (Applied::Unknown, own),
        Refused::Shared(shared) => (Applied::No, shared),
        Refused::UnknownShared(shared) => (Applied::Unknown, shared),
    };
    Err((reason.code(), applied))
}

const PROJECT: &str = "ch_aaaaaaaaaa";

fn setup() -> (ProjectFilesArea, Arc<KeptProjectFiles>) {
    let kept = Arc::new(KeptProjectFiles::default());
    let maker = ConversationCaller::signed_in(&person("person", "org"), "make".to_owned());
    kept.put(ChannelId::new(PROJECT).unwrap(), &maker);
    kept.folder.put("notes.txt", b"one\ntwo words\n");
    kept.folder.put("src/main.rs", b"fn main() {}\n");
    kept.folder.put("logo.png", b"PNG\0");
    let area = ProjectFilesArea {
        files: kept.clone(),
    };
    (area, kept)
}

async fn each(area: &ProjectFilesArea, project: &str) -> [Told; 5] {
    let on = json!({ "projectId": project });
    let list = json!({ "projectId": project, "path": "" });
    let search = json!({ "projectId": project, "words": "two" });
    let read = json!({ "projectId": project, "path": "notes.txt", "offset": 0, "maxBytes": 9 });
    [
        by::<ProjectFilesList>(area, list).await,
        by::<ProjectFilesSearch>(area, search).await,
        by::<ProjectFilesRead>(area, read).await,
        by::<ProjectFilesGetBranch>(area, on.clone()).await,
        by::<ProjectsListBranches>(area, on).await,
    ]
}

#[tokio::test]
async fn spec_sessarea_101_a_folder_is_told_a_page_at_a_time() {
    let (area, _) = setup();
    let list = |path: &str, after: Option<&str>| {
        let mut params = json!({ "projectId": PROJECT, "path": path });
        if let Some(after) = after {
            params["after"] = json!(after);
        }
        by::<ProjectFilesList>(&area, params)
    };
    let whole = json!({ "items": [
        { "path": "src", "kind": "folder" },
        { "path": "logo.png", "kind": "file", "size": 4 },
        { "path": "notes.txt", "kind": "file", "size": 14 },
    ] });
    assert_eq!(list("", None).await, Ok(whole));
    let rest = list("", Some("logo.png")).await.unwrap();
    assert_eq!(rest["items"].as_array().unwrap().len(), 1);
    let no = |code| Err((code, Applied::No));
    assert_eq!(list("", Some("src/main.rs")).await, no("invalid_request"));
    assert_eq!(list("../a", None).await, no("path_not_found"));
    assert_eq!(list("notes.txt", None).await, no("not_a_folder"));
}

#[tokio::test]
async fn spec_sessarea_102_what_a_search_found_is_told_with_its_line() {
    let (area, _) = setup();
    let search = |words: &str| {
        by::<ProjectFilesSearch>(&area, json!({ "projectId": PROJECT, "words": words }))
    };
    let words = json!({ "items": [{ "path": "notes.txt", "line": 2, "text": "two words" }],
        "truncated": false });
    assert_eq!(search("two").await, Ok(words));
    let name = json!({ "items": [{ "path": "logo.png" }], "truncated": false });
    assert_eq!(search("logo").await, Ok(name));
    assert_eq!(search(" ").await, Err(("invalid_request", Applied::No)));
}

#[tokio::test]
async fn spec_sessarea_103_a_file_is_told_as_text_as_no_text_or_as_missing() {
    let (area, _) = setup();
    let read = |path: &str, most: u64| {
        let params = json!({ "projectId": PROJECT, "path": path, "offset": 4, "maxBytes": most });
        by::<ProjectFilesRead>(&area, params)
    };
    let part = json!({ "state": "ready", "size": 14, "offset": 4, "version": "first",
        "data": STANDARD.encode("two") });
    assert_eq!(read("notes.txt", 3).await, Ok(part));
    let binary = json!({ "state": "binary", "size": 4, "offset": 4, "version": "first" });
    assert_eq!(read("logo.png", 3).await, Ok(binary));
    let missing = json!({ "state": "missing", "size": 0, "offset": 4, "version": "" });
    for path in ["gone.txt", "../a", ""] {
        assert_eq!(read(path, 3).await, Ok(missing.clone()));
    }
    for most in [0, 32 * 1024 + 1] {
        let refused = Err(("invalid_request", Applied::No));
        assert_eq!(read("notes.txt", most).await, refused);
    }
}

#[tokio::test]
async fn spec_sessarea_104_a_branch_is_told_with_its_github_repository() {
    let (area, kept) = setup();
    let branch = || by::<ProjectFilesGetBranch>(&area, json!({ "projectId": PROJECT }));
    assert_eq!(branch().await, Ok(json!({})));
    let branches = Branches {
        names: vec!["main".to_owned(), "work".to_owned()],
        current: Some("work".to_owned()),
        more: true,
    };
    kept.folder.put_branches(
        branches,
        &[
            "git@github.com:my_org/app.git",
            "git@github.com:acme/app.git",
        ],
    );
    let told = json!({ "branch": "work", "repository": "acme/app" });
    assert_eq!(branch().await, Ok(told));
    let listed = by::<ProjectsListBranches>(&area, json!({ "projectId": PROJECT })).await;
    let told = json!({ "items": ["work", "main"], "current": "work", "truncated": true });
    assert_eq!(listed, Ok(told));
}

#[tokio::test]
async fn spec_sessarea_106_each_refusal_has_its_code_and_changed_nothing() {
    let (area, kept) = setup();
    for told in each(&area, "ch_bbbbbbbbbb").await {
        assert_eq!(told, Err(("project_not_found", Applied::No)));
    }
    for told in each(&area, "nothing").await {
        assert_eq!(told, Err(("invalid_request", Applied::No)));
    }
    let branches = each(&area, PROJECT).await[4].clone();
    assert_eq!(branches, Err(("not_a_repository", Applied::No)));
    kept.folder.fail(FolderRefusal::Unavailable);
    for told in each(&area, PROJECT).await {
        assert_eq!(told, Err(("unavailable", Applied::No)));
    }
    let none = ProjectFilesArea {
        files: Arc::new(ServiceProjectFiles(None)),
    };
    for told in each(&none, PROJECT).await {
        assert_eq!(told, Err(("unavailable", Applied::No)));
    }
}
