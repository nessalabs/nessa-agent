use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::agents::{
    AgentError, AgentExit, AgentStartupContext, AgentStartupPhase, AgentStartupStep,
    AttachmentFailureCode, AttachmentPhase,
};
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::Written;
use nessa_auth_ports::domain::PrincipalId;
use nessa_contract_work::shapes::ArtifactsCreateParams;
use nessa_conversation::application::{ConversationError, MAX_APP_ARTIFACT_BYTES};
use nessa_conversation::domain::Conversation;
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{AdmittedAs, LaneSizes, Lanes, Refusal, WayIn};
use nessa_gateway_frame_core::Happened;
use nessa_gateway_work::artifacts::{AppSaves, SavedArea, SavedFile};
use nessa_gateway_work::chat_refusals::ChatFailed;
use nessa_product_values::shapes::SessionErrorCode as Code;
use nessa_protocol::protocol::{RequestFrame, MAX_PAYLOAD_BYTES};
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};

const FILE: &str = "0123456789abcdef0123456789abcdef";

#[derive(Default)]
struct Kept {
    fails: Option<ChatFailed>,
    saved: Mutex<Vec<SavedFile>>,
}

#[async_trait]
impl AppSaves for Kept {
    async fn save(&self, saved: SavedFile) -> Result<Written, ChatFailed> {
        self.saved.lock().unwrap().push(saved);
        match &self.fails {
            Some(failed) => Err(failed.clone()),
            None => Ok(Written {
                id: ArtifactId::parse(FILE).unwrap(),
                version: 3,
                change: 1,
                added: true,
            }),
        }
    }
}

fn plugin() -> AdmittedAs {
    AdmittedAs::App {
        app: ExtensionAppId::new("notes").unwrap(),
        person: PrincipalId::new("ann").unwrap(),
        project: None,
    }
}

fn params() -> Value {
    json!({
        "projectId": "ch_aaaaaaaaaa",
        "requestId": "r-1",
        "name": "Cells.md",
        "mediaType": "text/markdown",
        "content": "# Cells",
    })
}

async fn asked(
    saves: Option<Arc<dyn AppSaves>>,
    admits: AdmittedAs,
    who: (&str, &str),
    params: Value,
) -> Told {
    let areas = WayIn::new(SavedArea { saves }.routes(), StandInWire::default());
    let request = areas
        .request(
            "artifacts.create",
            "frame".into(),
            params,
            connected(person(who.0, who.1)),
            Arc::new(KeptEnds::default()),
        )
        .expect("the area has the method");
    let lanes = Lanes::new(LaneSizes {
        requests: 1,
        controls: 1,
        record_reads: 1,
        upload_begins: 1,
        artifact_reads: 1,
        change_reads: 1,
        deletions: 1,
    });
    let admitted = areas.admit(&lanes, request).expect("a lane is free");
    let mut gate = StandInGate::default();
    gate.admits = Some(admits);
    areas.answer(admitted, &gate).await
}

async fn saved(who: (&str, &str), params: Value) -> (Value, SavedFile) {
    let kept = Arc::new(Kept::default());
    let told = asked(Some(kept.clone()), plugin(), who, params).await;
    let Told::Answer(answer) = told else {
        panic!("refused: {told:?}");
    };
    let one = kept.saved.lock().unwrap().pop().expect("one was saved");
    (answer, one)
}

async fn refusal(kept: Arc<Kept>, admits: AdmittedAs, params: Value) -> Refusal {
    let told = asked(Some(kept), admits, ("app:ann:notes", "org"), params).await;
    match told {
        Told::Refusal(refusal) => refusal,
        Told::Answer(answer) => panic!("answered: {answer}"),
    }
}

#[tokio::test]
async fn spec_workarea_037_a_plugins_file_goes_into_a_chat_of_its_own() {
    let (answer, one) = saved(("app:ann:notes", "org"), params()).await;
    let chat = one.chat.to_string();
    assert_eq!(
        answer,
        json!({
            "requestId": "r-1", "sessionId": chat, "artifactId": FILE, "version": 3,
        })
    );
    assert_eq!(one.project.unwrap().as_str(), "ch_aaaaaaaaaa");
    assert_eq!(one.opens.action_id, format!("artifact-save-chat-{chat}"));
    assert_eq!(one.signs.action_id, "r-1");
    assert_eq!(one.signs.principal_id.as_str(), "app:ann:notes");
    assert_eq!(
        (one.file.app.as_str(), one.file.person.as_str()),
        ("notes", "ann")
    );
    assert_eq!(
        (one.file.name.as_str(), one.file.media_type.as_str()),
        ("Cells.md", "text/markdown")
    );
    assert_eq!(one.file.content, b"# Cells");
    let mut home = params();
    home["projectId"] = json!("default");
    assert!(saved(("app:ann:notes", "org"), home)
        .await
        .1
        .project
        .is_none());
}

#[tokio::test]
async fn spec_plugin_010_a_retried_save_names_the_same_chat() {
    let first = saved(("app:ann:notes", "org"), params()).await.1.chat;
    assert_eq!(
        saved(("app:ann:notes", "org"), params()).await.1.chat,
        first
    );
    let mut next = params();
    next["requestId"] = json!("r-2");
    for (who, params) in [
        (("app:ann:notes", "org"), next),
        (("app:ann:other", "org"), params()),
        (("app:ann:notes", "other"), params()),
    ] {
        assert_ne!(saved(who, params).await.1.chat, first);
    }
}

#[tokio::test]
async fn spec_plugin_010_the_longest_request_still_creates_its_chat() {
    let mut longest = params();
    longest["requestId"] = json!("r".repeat(Conversation::MAX_CREATOR_CONTEXT_BYTES));
    let (_, one) = saved(("app:ann:notes", "org"), longest).await;
    assert!(one.opens.action_id.len() <= Conversation::MAX_CREATOR_CONTEXT_BYTES);
    assert!(one.signs.action_id.len() <= Conversation::MAX_CREATOR_CONTEXT_BYTES);
}

#[tokio::test]
async fn spec_plugin_010_the_largest_save_fits_one_frame_however_it_is_escaped() {
    let quotes = |bytes: usize| "\"".repeat(bytes);
    let largest = ArtifactsCreateParams {
        project_id: "ch_aaaaaaaaaa".into(),
        request_id: quotes(Conversation::MAX_CREATOR_CONTEXT_BYTES),
        name: quotes(255),
        media_type: "text/markdown".into(),
        content: "\u{1}".repeat(MAX_APP_ARTIFACT_BYTES),
    };
    let frame = RequestFrame::new(&quotes(256), "artifacts.create", &largest).unwrap();
    let sent = serde_json::to_string(&frame).unwrap();
    assert!(sent.len() <= MAX_PAYLOAD_BYTES as usize, "{}", sent.len());
    let mut params = params();
    params["content"] = json!("a".repeat(MAX_APP_ARTIFACT_BYTES));
    saved(("app:ann:notes", "org"), params).await;
}

#[tokio::test]
async fn spec_workarea_037_only_a_plugin_saves_and_only_what_may_be_kept() {
    let kept = Arc::new(Kept::default());
    let share = AdmittedAs::Share {
        person: "bob".into(),
    };
    let visitor = AdmittedAs::Visitor {
        person: PrincipalId::new("eve").unwrap(),
    };
    for who in [AdmittedAs::Owner, share, visitor] {
        let refusal = refusal(kept.clone(), who, params()).await;
        assert_eq!(
            (refusal.code, refusal.happened),
            ("not_allowed", Happened::No)
        );
    }
    for (field, value) in [
        ("name", json!("")),
        ("mediaType", json!("text/html")),
        ("content", json!("")),
        ("content", json!("a".repeat(MAX_APP_ARTIFACT_BYTES + 1))),
        ("projectId", json!("not a project")),
    ] {
        let mut params = params();
        params[field] = value;
        let refusal = refusal(kept.clone(), plugin(), params).await;
        assert_eq!(
            (refusal.code, refusal.happened),
            ("invalid_request", Happened::No),
            "{field}"
        );
    }
    assert!(kept.saved.lock().unwrap().is_empty());
    let told = asked(None, plugin(), ("app:ann:notes", "org"), params()).await;
    let Told::Refusal(refusal) = told else {
        panic!("answered without chats");
    };
    assert_eq!(refusal.code, "not_supported");
}

#[tokio::test]
async fn spec_workarea_037_a_refused_save_says_why_and_may_have_begun() {
    for (code, told) in [
        (Code::PluginLimitReached, "plugin_limit_reached"),
        (Code::Revoked, "revoked"),
        (Code::SessionNotFound, "session_not_found"),
        (Code::ArtifactLimitReached, "artifact_limit_reached"),
        (Code::RequestReused, "request_reused"),
        (Code::Busy, "busy"),
    ] {
        let kept = Arc::new(Kept {
            fails: Some(ChatFailed {
                code,
                remote: None,
                exit: None,
                nothing_happened: false,
            }),
            ..Kept::default()
        });
        let refusal = refusal(kept, plugin(), params()).await;
        assert_eq!((refusal.code, refusal.happened), (told, Happened::Unknown));
    }
}

#[tokio::test]
async fn spec_workarea_037_an_agent_that_did_not_start_and_a_project_that_is_gone_are_named() {
    let late = AgentStartupStep::new(AgentStartupPhase::Initialize, AgentStartupContext::New);
    let exit = AgentExit {
        code: Some(3),
        signal: None,
    };
    let agent = |error| ConversationError::not_started(&error);
    let exited = AttachmentPhase::Failed(AttachmentFailureCode::AgentExited(AgentExit {
        code: None,
        signal: Some(9),
    }));
    for (error, code, details) in [
        (
            agent(AgentError::AuthenticationRequired { diagnostic: None }),
            "agent_sign_in_required",
            None,
        ),
        (
            agent(AgentError::StartupDeadline(late)),
            "agent_startup_deadline",
            None,
        ),
        (
            agent(AgentError::AgentExited(exit)),
            "agent_exited",
            Some(json!({"code": 3})),
        ),
        (
            agent(AgentError::AttachmentUnavailable(exited)),
            "agent_exited",
            Some(json!({"signal": 9})),
        ),
        (
            ConversationError::ChannelNotFound,
            "project_not_found",
            None,
        ),
        (ConversationError::OwnerRequired, "owner_required", None),
        (ConversationError::OutputsFull, "output_limit_reached", None),
    ] {
        let kept = Arc::new(Kept {
            fails: Some(ChatFailed::of(&error, false)),
            ..Kept::default()
        });
        let refusal = refusal(kept, plugin(), params()).await;
        assert_eq!((refusal.code, refusal.happened), (code, Happened::Unknown));
        assert_eq!(refusal.details, details, "{code}");
    }
}
