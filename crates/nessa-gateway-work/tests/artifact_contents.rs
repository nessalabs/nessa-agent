use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactName};
use nessa_artifacts::application::Written;
use nessa_artifacts::application::{Arrange, ArrangeAsk, ArtifactStore};
use nessa_artifacts::domain::{CommentId, Place};
use nessa_artifacts::infrastructure::{MemoryBytes, MemoryRecords};
use nessa_auth_ports::application::people_admin::{
    PersonAdmin, PersonAdminError, PersonRenameRequest,
};
use nessa_auth_ports::application::ports::PortFuture;
use nessa_auth_ports::domain::{OrganizationId, PersonName, PrincipalId};
use nessa_chat_artifacts::{
    ArtifactCommentsView, ArtifactListing, ArtifactReach, ArtifactRepliesView, CommentAnswer,
    CommentAsk, CommentReader,
};
use nessa_contract_work::methods::{
    ArtifactsAddComment, ArtifactsAddReply, ArtifactsAddVersion as Revise, ArtifactsGet,
    ArtifactsListComments, ArtifactsListReplies, ArtifactsListVersions, ArtifactsResolveComment,
};
use nessa_conversation::application::{
    ArtifactRevise, ConversationCaller, ConversationLimits, ConversationService,
};
use nessa_conversation_stores::conversation_test_support::{
    artifact_store_wiring, fixture_with_wiring,
};
use nessa_gateway_frame::testing::{admitted, person};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused};
use nessa_gateway_work::artifacts::{
    ArtifactDoor, Closed, Commenting, ContentRule, Contents, ContentsArea,
    ContentsFailed as Failed, ServiceContents,
};
use nessa_product_values::{ErrorCode, Method, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use nessa_types::app_identity::ExtensionAppId;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

const ARTIFACT: &str = "0123456789abcdef0123456789abcdef";
const THREAD: &str = "fedcba9876543210fedcba9876543210";
const CHAT: &str = "00000000-0000-4000-8000-000000000001";
const AWAY: &str = "unavailable";
const READS: [&str; 4] = [
    "artifacts.get",
    "artifacts.listVersions",
    "artifacts.listComments",
    "artifacts.listReplies",
];
const COMMENTS: [&str; 3] = [
    "artifacts.addComment",
    "artifacts.addReply",
    "artifacts.resolveComment",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    WithoutAChat,
    ToRead,
    ToChange,
    Opens,
}

struct Door {
    shuts: Option<(Asked, Closed)>,
    reader: CommentReader,
    asked: Mutex<Vec<Asked>>,
}

impl Door {
    fn new(shuts: Option<(Asked, Closed)>) -> Arc<Self> {
        Arc::new(Self {
            shuts,
            reader: CommentReader::AdmittedByGrant,
            asked: Mutex::default(),
        })
    }

    fn ask<T>(&self, asked: Asked, answer: T) -> Result<T, Closed> {
        self.asked.lock().unwrap().push(asked);
        match self.shuts {
            Some((at, closed)) if at == asked => Err(closed),
            _ => Ok(answer),
        }
    }

    fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }
}

#[async_trait]
impl ArtifactDoor for Door {
    async fn without_a_chat(&self, _: &Caller) -> Result<(), Closed> {
        self.ask(Asked::WithoutAChat, ())
    }

    async fn to_read(&self, _: &Caller, _: &ConversationId) -> Result<CommentReader, Closed> {
        self.ask(Asked::ToRead, self.reader)
    }

    async fn to_change(
        &self,
        _: &'static str,
        _: &Caller,
        _: &ConversationId,
    ) -> Result<(), Closed> {
        self.ask(Asked::ToChange, ())
    }

    async fn opens(
        &self,
        _: &'static str,
        _: &Caller,
        _: &ConversationId,
        themselves: ConversationCaller,
    ) -> Result<ConversationCaller, Closed> {
        self.ask(
            Asked::Opens,
            ConversationCaller {
                principal_id: PrincipalId::new("the owner").unwrap(),
                ..themselves
            },
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Seen {
    opened_by: String,
    signed_by: String,
    action: String,
    reach: ArtifactReach,
}

struct StandIn {
    fails: Failed,
    seen: Mutex<Vec<Seen>>,
}

impl StandIn {
    fn new(fails: Failed) -> Arc<Self> {
        Arc::new(Self {
            fails,
            seen: Mutex::default(),
        })
    }

    fn refuse<T>(
        &self,
        opens: ConversationCaller,
        signs: &ConversationCaller,
        reach: ArtifactReach,
    ) -> Result<T, Failed> {
        self.seen.lock().unwrap().push(Seen {
            opened_by: opens.principal_id.as_str().to_owned(),
            signed_by: signs.principal_id.as_str().to_owned(),
            action: signs.action_id.clone(),
            reach,
        });
        Err(self.fails)
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

#[async_trait]
impl Contents for StandIn {
    async fn versions(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        _: ArtifactId,
    ) -> Result<ArtifactListing, Failed> {
        self.refuse(reader.clone(), &reader, reach)
    }

    async fn comments(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        _: ArtifactId,
        _: Option<u64>,
    ) -> Result<ArtifactCommentsView, Failed> {
        self.refuse(reader.clone(), &reader, reach)
    }

    async fn replies(
        &self,
        reader: ConversationCaller,
        reach: ArtifactReach,
        _: ArtifactId,
        _: CommentId,
        _: u64,
    ) -> Result<ArtifactRepliesView, Failed> {
        self.refuse(reader.clone(), &reader, reach)
    }

    async fn write(
        &self,
        by: Commenting,
        reach: ArtifactReach,
        _: ArtifactId,
        _: CommentAsk,
    ) -> Result<CommentAnswer, Failed> {
        self.refuse(by.opens, &by.signs, reach)
    }

    async fn revise(
        &self,
        by: ConversationCaller,
        chat: ConversationId,
        _: ArtifactRevise,
    ) -> Result<Written, Failed> {
        let reach = ArtifactReach::Chat(chat, CommentReader::Checked);
        self.refuse(by.clone(), &by, reach)
    }
}

struct Names;

impl PersonAdmin for Names {
    fn rename<'a>(&'a self, _: PersonRenameRequest) -> PortFuture<'a, u64, PersonAdminError> {
        Box::pin(async { Err(PersonAdminError::Unavailable) })
    }

    fn names<'a>(
        &'a self,
        organization: &'a OrganizationId,
        people: &'a [PrincipalId],
    ) -> PortFuture<'a, BTreeMap<PrincipalId, PersonName>, PersonAdminError> {
        let name = PersonName::new(format!("Ann of {}", organization.as_str())).unwrap();
        Box::pin(async move {
            Ok(people
                .iter()
                .map(|person| (person.clone(), name.clone()))
                .collect())
        })
    }
}

type Told = Result<Value, (&'static str, &'static str)>;

async fn ask<M>(area: &ContentsArea, caller: &Caller, params: Value) -> Told
where
    M: Method,
    M::Params: DeserializeOwned,
    M::Answer: Serialize,
    ContentsArea: Handle<M>,
{
    let params = serde_json::from_value(params).expect("the request has its shape");
    match Handle::<M>::handle(area, caller, params).await {
        Ok(answer) => Ok(serde_json::to_value(answer).unwrap()),
        Err(Refused::Because(error)) => Err((error.code(), "no")),
        Err(Refused::Unknown(error)) => Err((error.code(), "unknown")),
        Err(Refused::Shared(shared)) => Err((shared.code(), "no")),
        Err(Refused::UnknownShared(shared)) => Err((shared.code(), "unknown")),
    }
}

async fn call(area: &ContentsArea, caller: &Caller, method: &str, params: Value) -> Told {
    match method {
        "artifacts.get" => ask::<ArtifactsGet>(area, caller, params).await,
        "artifacts.listVersions" => ask::<ArtifactsListVersions>(area, caller, params).await,
        "artifacts.listComments" => ask::<ArtifactsListComments>(area, caller, params).await,
        "artifacts.listReplies" => ask::<ArtifactsListReplies>(area, caller, params).await,
        "artifacts.addComment" => ask::<ArtifactsAddComment>(area, caller, params).await,
        "artifacts.addReply" => ask::<ArtifactsAddReply>(area, caller, params).await,
        "artifacts.resolveComment" => ask::<ArtifactsResolveComment>(area, caller, params).await,
        "artifacts.addVersion" => ask::<Revise>(area, caller, params).await,
        other => panic!("{other} is not asked of the area"),
    }
}

fn params(method: &str) -> Value {
    match method {
        "artifacts.get" | "artifacts.listVersions" | "artifacts.listComments" => {
            json!({"artifactId": ARTIFACT})
        }
        "artifacts.listReplies" => {
            json!({"artifactId": ARTIFACT, "commentId": THREAD, "after": "4"})
        }
        "artifacts.addComment" => {
            json!({"requestId": "change", "artifactId": ARTIFACT, "version": 1, "text": "Why?"})
        }
        "artifacts.addReply" => json!({
            "requestId": "change", "artifactId": ARTIFACT, "commentId": THREAD, "text": "So."
        }),
        "artifacts.resolveComment" => json!({
            "requestId": "change", "artifactId": ARTIFACT, "commentId": THREAD, "resolved": true
        }),
        _ => json!({
            "sessionId": CHAT, "requestId": "change", "artifactId": ARTIFACT,
            "ifVersion": 1, "replace": false,
            "upload": {"digest": format!("sha256:{}", "a".repeat(64)), "size": 4}
        }),
    }
}

fn in_a_chat(method: &str) -> Value {
    with(method, "sessionId", json!(CHAT))
}

fn with(method: &str, field: &str, value: Value) -> Value {
    let mut params = params(method);
    params[field] = value;
    params
}

fn area(door: &Arc<Door>, contents: Option<Arc<StandIn>>) -> ContentsArea {
    ContentsArea {
        door: door.clone(),
        contents: contents.map(|contents| contents as Arc<dyn Contents>),
        people: None,
    }
}

fn ann(admitted_as: AdmittedAs) -> Caller {
    admitted(person("ann", "org"), admitted_as)
}

fn every_method() -> impl Iterator<Item = &'static str> {
    READS
        .into_iter()
        .chain(COMMENTS)
        .chain(["artifacts.addVersion"])
}

#[tokio::test]
async fn spec_workarea_024_an_artifact_is_read_and_talked_about_without_a_chat() {
    let store = ArtifactStore::new(
        Arc::new(MemoryRecords::default()),
        Arc::new(MemoryBytes::default()),
    );
    let (chat_parts, built_artifacts) = artifact_store_wiring(store.clone());
    let (service, ..) = fixture_with_wiring(
        ConversationLimits::default(),
        nessa_conversation::application::ConversationWiring {
            chat_parts: Some(chat_parts),
            ..Default::default()
        },
    );
    let artifacts = built_artifacts.get();
    let service: Arc<ConversationService> = Arc::new(service);
    let caller = ann(AdmittedAs::Owner);
    let made = artifacts
        .create_artifact(
            nessa_chat_ports::ChatCaller::from(&ConversationCaller::signed_in(
                caller.session(),
                "make".into(),
            )),
            ArtifactName::new("Plan.md").unwrap(),
            Place::default(),
        )
        .await
        .unwrap();
    let area = ContentsArea {
        door: Door::new(None),
        contents: Some(Arc::new(ServiceContents {
            artifacts,
            conversations: service,
        })),
        people: Some(Arc::new(Names)),
    };
    let id = made.id.to_string();
    let asked = |method: &str, more: Value| {
        let mut params = json!({"artifactId": id});
        params
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let (area, caller, method) = (&area, &caller, method.to_owned());
        async move { call(area, caller, &method, params).await }
    };
    let versions = asked("artifacts.listVersions", json!({})).await.unwrap();
    assert_eq!(versions["items"].as_array().unwrap().len(), 1);
    assert_eq!(versions["more"], false);
    assert_eq!(versions["named"], false);
    let later = asked("artifacts.listVersions", json!({"after": 1}));
    assert_eq!(later.await.unwrap()["items"], json!([]));
    let newest = asked("artifacts.get", json!({})).await.unwrap();
    assert_eq!(newest["artifact"], versions["items"][0]);
    assert_eq!(newest["artifact"]["name"], "Plan.md");
    let started = asked(
        "artifacts.addComment",
        json!({"requestId": "start", "version": 1, "text": "Why?"}),
    )
    .await
    .unwrap();
    assert_eq!(started["requestId"], "start");
    let thread = started["comment"]["commentId"].clone();
    asked(
        "artifacts.addReply",
        json!({"requestId": "answer", "commentId": thread, "text": "So."}),
    )
    .await
    .unwrap();
    let resolved = asked(
        "artifacts.resolveComment",
        json!({"requestId": "done", "commentId": thread, "resolved": true}),
    )
    .await
    .unwrap();
    assert_eq!(resolved["comment"]["resolved"], true);
    let listed = asked("artifacts.listComments", json!({})).await.unwrap();
    assert_eq!(listed["items"][0]["text"], "Why?");
    assert_eq!(listed["items"][0]["author"]["person"], "ann");
    assert_eq!(listed["items"][0]["author"]["personName"], "Ann of org");
    assert_eq!(listed["revision"], resolved["revision"]);
    let earlier = asked(
        "artifacts.listReplies",
        json!({"commentId": thread, "after": "9"}),
    )
    .await
    .unwrap();
    assert_eq!(earlier["items"][0]["text"], "So.");
    assert_eq!(
        asked(
            "artifacts.addReply",
            json!({"requestId": "lost", "commentId": THREAD, "text": "Who?"})
        )
        .await,
        Err(("comment_target_gone", "no"))
    );
    let rename = ArrangeAsk {
        arrange: Arrange::RenameArtifact {
            id: made.id,
            expected: made.name,
            name: ArtifactName::new("Roadmap.md").unwrap(),
            same_kind: true,
        },
        by: ActionContext::new("ann", "desktop", "rename").unwrap(),
        at_ms: 2_000,
    };
    assert!(store.arrange(rename).await.unwrap().applied);
    let renamed = asked("artifacts.listVersions", json!({"after": 1}));
    assert_eq!(renamed.await.unwrap()["named"], true);
}

#[tokio::test]
async fn spec_workarea_024_a_chat_is_asked_for_before_what_it_holds() {
    let chat = ConversationId::new(CHAT).unwrap();
    for method in every_method() {
        let door = Door::new(None);
        let contents = StandIn::new(Failed::Lost);
        let area = area(&door, Some(contents.clone()));
        let _ = call(&area, &ann(AdmittedAs::Owner), method, in_a_chat(method)).await;
        let (asked, reader, opened_by, action) = match method {
            "artifacts.addVersion" => (
                vec![Asked::ToChange],
                CommentReader::Checked,
                "ann",
                "change",
            ),
            method if COMMENTS.contains(&method) => (
                vec![Asked::ToChange, Asked::Opens],
                CommentReader::Checked,
                "the owner",
                "change",
            ),
            "artifacts.get" | "artifacts.listVersions" => (
                vec![Asked::ToRead, Asked::Opens],
                CommentReader::AdmittedByGrant,
                "ann",
                "frame",
            ),
            _ => (
                vec![Asked::ToRead, Asked::Opens],
                CommentReader::AdmittedByGrant,
                "the owner",
                "frame",
            ),
        };
        assert_eq!(door.asked(), asked, "{method}");
        let seen = contents.seen().remove(0);
        assert_eq!(seen.opened_by, opened_by, "{method}");
        if COMMENTS.contains(&method) {
            assert_eq!(seen.signed_by, "ann", "{method}");
        }
        assert_eq!(seen.action, action, "{method}");
        assert_eq!(
            seen.reach,
            ArtifactReach::Chat(chat.clone(), reader),
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_workarea_024_only_a_person_on_their_own_gateway_leaves_the_chat_out() {
    let principal = || PrincipalId::new("ann").unwrap();
    let grant = AdmittedAs::Grant {
        receiver: "phone".into(),
        policy_revision: 1,
    };
    for (admitted_as, may) in [
        (AdmittedAs::Owner, true),
        (grant, false),
        (
            AdmittedAs::Share {
                person: "ann".into(),
            },
            false,
        ),
        (
            AdmittedAs::Visitor {
                person: principal(),
            },
            false,
        ),
        (
            AdmittedAs::App {
                app: ExtensionAppId::new("tasks").unwrap(),
                person: principal(),
                project: None,
            },
            false,
        ),
    ] {
        for method in READS.into_iter().chain(COMMENTS) {
            let door = Door::new(None);
            let contents = StandIn::new(Failed::Lost);
            let area = area(&door, Some(contents.clone()));
            let told = call(&area, &ann(admitted_as.clone()), method, params(method)).await;
            if may {
                assert_eq!(door.asked(), [Asked::WithoutAChat], "{method}");
                assert_eq!(contents.seen()[0].reach, ArtifactReach::Artifact);
            } else {
                assert_eq!(told, Err(("invalid_request", "no")), "{method}");
                assert!(door.asked().is_empty(), "{method}");
                assert!(contents.seen().is_empty(), "{method}");
            }
        }
    }
}

#[tokio::test]
async fn spec_workarea_025_each_method_names_what_it_was_refused_for() {
    use ContentRule as Rule;
    let codes = BTreeMap::from([
        ("artifact_not_found", Rule::ArtifactNotFound),
        ("session_not_found", Rule::ChatNotFound),
        ("capabilities_refused", Rule::OthersChat),
        ("comment_target_gone", Rule::CommentGone),
        ("quota", Rule::Full),
        ("rate_limited", Rule::TooOften),
        ("request_reused", Rule::RequestReused),
        ("revision_moved", Rule::Stale),
        ("replace_required", Rule::ReplaceRequired),
        ("not_a_document", Rule::NotADocument),
        ("version_limit_reached", Rule::VersionCap),
        ("attachment_not_found", Rule::UploadNotHeld),
    ]);
    let listed = |method: &str| -> Vec<&'static str> {
        let mut told = vec!["artifact_not_found", "session_not_found"];
        if method == "artifacts.listReplies" {
            told.push("comment_target_gone");
        }
        if COMMENTS.contains(&method) {
            told.extend([
                "capabilities_refused",
                "comment_target_gone",
                "rate_limited",
                "request_reused",
            ]);
        }
        if ["artifacts.addComment", "artifacts.addReply"].contains(&method) {
            told.push("quota");
        }
        if method == "artifacts.addVersion" {
            told.extend([
                "capabilities_refused",
                "quota",
                "request_reused",
                "revision_moved",
                "replace_required",
                "not_a_document",
                "version_limit_reached",
                "attachment_not_found",
            ]);
        }
        told
    };
    for method in every_method() {
        let refusal = |rule: ContentRule| async move {
            let area = area(&Door::new(None), Some(StandIn::new(Failed::Refused(rule))));
            call(&area, &ann(AdmittedAs::Owner), method, in_a_chat(method)).await
        };
        for (code, rule) in &codes {
            let told = if listed(method).contains(code) {
                *code
            } else {
                AWAY
            };
            assert_eq!(refusal(*rule).await, Err((told, "no")), "{method} {code}");
        }
        assert_eq!(
            refusal(Rule::Malformed).await,
            Err(("invalid_request", "no"))
        );
        assert_eq!(refusal(Rule::NoneKept).await, Err(("not_supported", "no")));
    }
}

#[tokio::test]
async fn spec_workarea_025_a_change_whose_end_was_lost_may_have_happened() {
    for method in every_method() {
        for (failed, happened) in [(Failed::NotStarted, "no"), (Failed::Lost, "unknown")] {
            let area = area(&Door::new(None), Some(StandIn::new(failed)));
            let told = call(&area, &ann(AdmittedAs::Owner), method, in_a_chat(method)).await;
            let happened = if READS.contains(&method) {
                "no"
            } else {
                happened
            };
            assert_eq!(told, Err((AWAY, happened)), "{method}");
        }
    }
}

#[tokio::test]
async fn spec_workarea_025_a_bad_request_reaches_nothing() {
    let short = || json!("short");
    let no_text = || json!(" ");
    let anchor = json!({"quote": "", "prefix": "", "suffix": ""});
    let mut bad = vec![
        ("artifacts.listComments", "after", short()),
        ("artifacts.listReplies", "commentId", short()),
        ("artifacts.listReplies", "after", short()),
        ("artifacts.addComment", "text", no_text()),
        ("artifacts.addComment", "anchor", anchor),
        ("artifacts.addComment", "version", json!(u64::MAX)),
        ("artifacts.addReply", "text", no_text()),
        ("artifacts.addReply", "commentId", short()),
        ("artifacts.resolveComment", "commentId", short()),
        ("artifacts.addVersion", "ifVersion", json!(u64::MAX)),
    ];
    for method in every_method() {
        bad.push((method, "artifactId", short()));
        bad.push((method, "sessionId", short()));
    }
    for (method, field, value) in bad {
        let door = Door::new(None);
        let contents = StandIn::new(Failed::Lost);
        let area = area(&door, Some(contents.clone()));
        let asked = with(method, field, value);
        assert_eq!(
            call(&area, &ann(AdmittedAs::Owner), method, asked).await,
            Err(("invalid_request", "no")),
            "{method} {field}"
        );
        assert!(contents.seen().is_empty(), "{method} {field}");
        assert!(door.asked().is_empty(), "{method} {field}");
    }
}

#[tokio::test]
async fn spec_workarea_026_a_closed_door_lets_nothing_be_asked() {
    for method in every_method() {
        let changes = !READS.contains(&method);
        let at = if changes {
            Asked::ToChange
        } else {
            Asked::ToRead
        };
        let others = if changes {
            "capabilities_refused"
        } else {
            AWAY
        };
        for (closed, code) in [
            (Closed::Shared(SharedRefusal::NotAllowed), "not_allowed"),
            (Closed::Shared(SharedRefusal::NotSignedIn), "not_signed_in"),
            (Closed::Shared(SharedRefusal::Unavailable), AWAY),
            (Closed::NoChat, "session_not_found"),
            (Closed::OthersChat, others),
        ] {
            let contents = StandIn::new(Failed::Lost);
            let area = area(&Door::new(Some((at, closed))), Some(contents.clone()));
            assert_eq!(
                call(&area, &ann(AdmittedAs::Owner), method, in_a_chat(method)).await,
                Err((code, "no")),
                "{method} {closed:?}"
            );
            assert!(contents.seen().is_empty(), "{method} {closed:?}");
        }
        if method == "artifacts.addVersion" {
            continue;
        }
        for (at, asked) in [
            (Asked::Opens, in_a_chat(method)),
            (Asked::WithoutAChat, params(method)),
        ] {
            let contents = StandIn::new(Failed::Lost);
            let shut = Closed::Shared(SharedRefusal::NotAllowed);
            let area = area(&Door::new(Some((at, shut))), Some(contents.clone()));
            assert_eq!(
                call(&area, &ann(AdmittedAs::Owner), method, asked).await,
                Err(("not_allowed", "no")),
                "{method} {at:?}"
            );
            assert!(contents.seen().is_empty(), "{method} {at:?}");
        }
    }
}

#[tokio::test]
async fn spec_workarea_026_a_gateway_without_chats_has_none_of_these() {
    for method in every_method() {
        let area = area(&Door::new(None), None);
        assert_eq!(
            call(&area, &ann(AdmittedAs::Owner), method, in_a_chat(method)).await,
            Err(("not_supported", "no")),
            "{method}"
        );
    }
}

#[test]
fn spec_workarea_026_a_door_is_told_by_the_code_it_was_closed_with() {
    for (code, closed) in [
        ("session_not_found", Closed::NoChat),
        ("session_deleted", Closed::NoChat),
        ("capabilities_refused", Closed::OthersChat),
        ("not_supported", Closed::Shared(SharedRefusal::NotSupported)),
        (
            "invalid_request",
            Closed::Shared(SharedRefusal::InvalidRequest),
        ),
        ("not_allowed", Closed::Shared(SharedRefusal::NotAllowed)),
        ("not_signed_in", Closed::Shared(SharedRefusal::NotSignedIn)),
        (AWAY, Closed::Shared(SharedRefusal::Unavailable)),
        ("another", Closed::Shared(SharedRefusal::Unavailable)),
    ] {
        assert_eq!(Closed::told(code), closed, "{code}");
    }
}

#[tokio::test]
async fn artifacts_add_comment_validates_and_forwards_relpos_anchors() {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;

    let contents = StandIn::new(Failed::Lost);
    let area = area(&Door::new(None), Some(contents.clone()));
    let valid_start = STANDARD.encode([1u8, 2, 3, 4]);
    let valid_end = STANDARD.encode([5u8, 6, 7, 8]);

    let make_params = |anchor: serde_json::Value| {
        serde_json::json!({
            "requestId": "req-relpos",
            "artifactId": "a".repeat(32),
            "version": 1,
            "anchor": anchor,
            "text": "anchored note"
        })
    };

    for bad_anchor in [
        serde_json::json!({ "quote": "hello", "prefix": "", "suffix": "", "startRelpos": valid_start }),
        serde_json::json!({ "quote": "hello", "prefix": "", "suffix": "", "endRelpos": valid_end }),
        serde_json::json!({ "quote": "hello", "prefix": "", "suffix": "", "startRelpos": "!!!", "endRelpos": valid_end }),
        serde_json::json!({
            "quote": "hello",
            "prefix": "",
            "suffix": "",
            "startRelpos": STANDARD.encode(vec![9u8; 257]),
            "endRelpos": valid_end
        }),
    ] {
        assert_eq!(
            call(
                &area,
                &ann(AdmittedAs::Owner),
                "artifacts.addComment",
                make_params(bad_anchor),
            )
            .await,
            Err(("invalid_request", "no"))
        );
    }
    assert!(contents.seen().is_empty());

    let ok_params = make_params(serde_json::json!({
        "quote": "hello",
        "prefix": "",
        "suffix": "",
        "startRelpos": valid_start,
        "endRelpos": valid_end
    }));
    let result = call(
        &area,
        &ann(AdmittedAs::Owner),
        "artifacts.addComment",
        ok_params,
    )
    .await;
    assert_eq!(result, Err((AWAY, "unknown")));
    assert_eq!(contents.seen().len(), 1);
}
