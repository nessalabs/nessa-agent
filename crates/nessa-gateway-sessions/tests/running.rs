use std::sync::Arc;

use nessa_agent_domain::agent_execution::leases::LeaseRefusal;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::permissions::PermissionSelectionState;
use nessa_auth::domain::PrincipalId;
use nessa_contract_sessions::methods::{
    ConversationClose, ConversationRemove, ConversationReorder, ConversationResetSandbox,
    ConversationSetApprovalMode, ConversationSetModel, ConversationStartFresh,
    ConversationSwitchAgent,
};
use nessa_conversation::application::{
    error_code, AccessAction, ConversationCaller, ConversationError,
};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Handle, Refused};
use nessa_gateway_sessions::stand_ins::{Asked, KeptRunning, RunningChat, StandInDoor};
use nessa_gateway_sessions::{Beside, NoConversations, NotRun, RunningArea, Shut};
use nessa_product_values::shapes::ConversationErrorCode as Code;
use nessa_product_values::{Applied, ErrorCode, Method};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationModelId};
use nessa_session_view::view::{ConversationAgentExit, ConversationSandboxView};
use nessa_types::agents::AgentId;
use serde_json::{json, Value};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";

const METHODS: [&str; 8] = [
    "conversation.setModel",
    "conversation.switchAgent",
    "conversation.setApprovalMode",
    "conversation.startFresh",
    "conversation.resetSandbox",
    "conversation.reorder",
    "conversation.remove",
    "conversation.close",
];

#[derive(Clone, Debug, PartialEq)]
struct Told {
    code: &'static str,
    applied: Applied,
    details: Option<Value>,
}

fn told<E: ErrorCode>(refused: Refused<E>) -> Told {
    let (applied, reason): (_, &dyn ErrorCode) = match &refused {
        Refused::Because(own) => (Applied::No, own),
        Refused::Unknown(own) => (Applied::Unknown, own),
        Refused::Shared(shared) => (Applied::No, shared),
        Refused::UnknownShared(shared) => (Applied::Unknown, shared),
    };
    Told {
        code: reason.code(),
        applied,
        details: reason.details(),
    }
}

async fn on<M: Method>(area: &RunningArea, params: Value) -> Result<Value, Told>
where
    RunningArea: Handle<M>,
{
    let params = serde_json::from_value(params).expect("params");
    let answer = Handle::<M>::handle(area, &owner(person("person", "org")), params).await;
    Ok(serde_json::to_value(answer.map_err(told)?).expect("JSON"))
}

async fn call(area: &RunningArea, method: &str, chat: &str) -> Result<Value, Told> {
    let with = |more: Value| {
        let mut params = json!({ "conversationId": chat, "requestId": "request" });
        let given = params.as_object_mut().expect("an object");
        given.extend(more.as_object().expect("an object").clone());
        params
    };
    match method {
        "conversation.setModel" => {
            let model = json!({ "model": "other", "agent": "claude" });
            on::<ConversationSetModel>(area, with(model)).await
        }
        "conversation.switchAgent" => {
            let model = json!({ "model": "other", "agent": "codex" });
            on::<ConversationSwitchAgent>(area, with(model)).await
        }
        "conversation.setApprovalMode" => {
            on::<ConversationSetApprovalMode>(area, with(json!({ "mode": "full" }))).await
        }
        "conversation.startFresh" => on::<ConversationStartFresh>(area, with(json!({}))).await,
        "conversation.resetSandbox" => {
            on::<ConversationResetSandbox>(area, with(json!({ "expectedLease": 7 }))).await
        }
        "conversation.reorder" => {
            on::<ConversationReorder>(area, with(json!({ "executionIds": ["b", "a"] }))).await
        }
        "conversation.remove" => {
            on::<ConversationRemove>(area, with(json!({ "executionId": "a" }))).await
        }
        _ => on::<ConversationClose>(area, with(json!({}))).await,
    }
}

struct Setup {
    area: RunningArea,
    door: Arc<StandInDoor>,
    kept: Arc<KeptRunning>,
}

fn acting(principal: &str, request_id: &str) -> ConversationCaller {
    ConversationCaller::signed_in(&person(principal, "org"), request_id.to_owned())
}

fn chat() -> ConversationId {
    ConversationId::new(CHAT).unwrap()
}

fn setup(door: StandInDoor) -> Setup {
    let (door, kept) = (Arc::new(door), Arc::new(KeptRunning::default()));
    let owner = acting("person", "make");
    let model = ConversationModelId::new("model").unwrap();
    let sandbox = ConversationSandboxView {
        state: "ready",
        generation: 1,
        since_ms: 5,
        wake_budget_ms: Some(9),
    };
    let mut chat = RunningChat::of(&owner, AgentId::CLAUDE, model);
    chat.waiting = vec!["a".to_owned(), "b".to_owned()];
    chat.context_lost = true;
    chat.sandbox = Some((7, sandbox));
    kept.put(self::chat(), chat);
    Setup {
        area: RunningArea {
            door: door.clone(),
            runs: kept.clone(),
            turns: kept.clone(),
        },
        door,
        kept,
    }
}

#[tokio::test]
async fn spec_sessarea_032_each_change_is_made_and_told() {
    let setup = setup(StandInDoor::default());
    let applied = json!({ "requestId": "request", "applied": true });
    for (method, answer) in METHODS.into_iter().zip([
        json!({
            "requestId": "request",
            "model": "other",
            "approvalMode": "ask",
            "effect": "nextTurn",
        }),
        json!({ "requestId": "request", "applied": true, "approvalMode": "ask" }),
        json!({ "requestId": "request", "mode": "full" }),
        applied.clone(),
        json!({
            "requestId": "request",
            "sandbox": { "state": "ready", "generation": 2, "sinceMs": 5, "wakeBudgetMs": 9 },
        }),
        json!({ "requestId": "request", "outcome": "applied" }),
        applied.clone(),
        applied,
    ]) {
        assert_eq!(
            call(&setup.area, method, CHAT).await,
            Ok(answer),
            "{method}"
        );
    }
    let kept = setup.kept.chat(&chat()).unwrap();
    assert_eq!(kept.mode, ConversationApprovalMode::Full);
    assert_eq!(kept.agent, AgentId::CODEX);
    assert_eq!(kept.model.as_str(), "other");
    assert_eq!(kept.waiting, ["b"]);
    assert!(kept.closed && !kept.context_lost);
}

#[tokio::test]
async fn spec_sessarea_032_the_door_is_asked_once_and_names_who_acts() {
    for method in METHODS {
        let setup = setup(StandInDoor::opening_as(
            PrincipalId::new("another").unwrap(),
        ));
        let answer = call(&setup.area, method, CHAT).await;
        assert_eq!(answer.unwrap_err().code, "conversation_not_found");
        assert_eq!(
            setup.door.asked(),
            [Asked {
                method,
                principal: "person".to_owned(),
                chat: chat(),
                request_id: "request".to_owned(),
                when_deleted: AccessAction::Act,
            }]
        );
        let [opened] = &setup.kept.calls()[..] else {
            panic!("{method} is tried once")
        };
        let asked_as = &opened.acting;
        assert_eq!(asked_as.principal_id.as_str(), "another");
        assert_eq!(asked_as.action_id, "request");
    }
}

#[tokio::test]
async fn spec_sessarea_032_a_shut_door() {
    for method in METHODS {
        for (shut, code) in [
            (Shut::NotAllowed, "forbidden"),
            (Shut::NotSignedIn, "unauthorized"),
            (Shut::Unavailable, "temporarily_unavailable"),
            (
                Shut::Because("conversation_not_found"),
                "conversation_not_found",
            ),
            (
                Shut::Because("conversation_deleted"),
                "conversation_deleted",
            ),
            (
                Shut::Because("capabilities_refused"),
                "capabilities_refused",
            ),
            (Shut::Because("told_by_nobody"), "temporarily_unavailable"),
        ] {
            let setup = setup(StandInDoor::shut(shut));
            assert_eq!(
                call(&setup.area, method, CHAT).await,
                Err(Told {
                    code,
                    applied: Applied::No,
                    details: None,
                }),
                "{method}"
            );
            assert_eq!(setup.kept.calls(), []);
        }
    }
}

#[tokio::test]
async fn spec_sessarea_032_a_chat_id_that_is_none() {
    for method in METHODS {
        let setup = setup(StandInDoor::default());
        let refused = call(&setup.area, method, "no id").await.unwrap_err();
        assert_eq!(
            (refused.code, refused.applied),
            ("invalid_request", Applied::No)
        );
        assert_eq!(setup.door.asked(), []);
    }
}

#[tokio::test]
async fn spec_sessarea_033_a_refusal_says_what_the_service_knows() {
    for method in METHODS {
        for applied in [Applied::No, Applied::Unknown] {
            for (code, wire) in [
                (
                    Code::ConversationStorageUnavailable,
                    "conversation_storage_unavailable",
                ),
                (Code::TemporarilyUnavailable, "temporarily_unavailable"),
                (Code::InvalidRequest, "invalid_request"),
                (Code::McpTimedOut, "temporarily_unavailable"),
            ] {
                let setup = setup(StandInDoor::default());
                setup.kept.next(NotRun {
                    code,
                    applied,
                    beside: None,
                });
                assert_eq!(
                    call(&setup.area, method, CHAT).await,
                    Err(Told {
                        code: wire,
                        applied,
                        details: None,
                    }),
                    "{method}"
                );
            }
        }
    }
}

#[tokio::test]
async fn spec_sessarea_033_an_agent_that_exited_says_how() {
    for method in METHODS {
        if method == "conversation.resetSandbox" {
            continue;
        }
        let setup = setup(StandInDoor::default());
        setup.kept.next(NotRun {
            code: Code::AgentExited,
            applied: Applied::No,
            beside: Some(Beside::AgentExit(ConversationAgentExit {
                code: Some(3),
                signal: None,
            })),
        });
        assert_eq!(
            call(&setup.area, method, CHAT).await,
            Err(Told {
                code: "agent_exited",
                applied: Applied::No,
                details: Some(json!({ "code": 3 })),
            }),
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_sessarea_035_a_choice_that_was_not_made_is_told_so() {
    for method in ["conversation.setModel", "conversation.switchAgent"] {
        for (code, wire) in [
            (Code::AgentNotConfigured, "agent_not_configured"),
            (Code::AgentExited, "agent_exited"),
            (Code::TemporarilyUnavailable, "temporarily_unavailable"),
            (Code::InvalidRequest, "invalid_request"),
            (Code::McpTimedOut, "temporarily_unavailable"),
        ] {
            let setup = setup(StandInDoor::default());
            setup.kept.next(NotRun {
                code,
                applied: Applied::No,
                beside: Some(Beside::SelectionNotApplied),
            });
            assert_eq!(
                call(&setup.area, method, CHAT).await,
                Err(Told {
                    code: wire,
                    applied: Applied::No,
                    details: Some(json!({ "selectionOutcome": "notApplied" })),
                }),
                "{method}"
            );
        }
    }
}

#[tokio::test]
async fn spec_sessarea_035_an_answer_that_failed_says_what_became_of_the_question() {
    for (state, wire) in [
        (PermissionSelectionState::Pending, "pending"),
        (PermissionSelectionState::Consumed, "consumed"),
        (PermissionSelectionState::Unknown, "unknown"),
    ] {
        for (code, told) in [
            (Code::AuditUnavailable, "audit_unavailable"),
            (Code::InvalidRequest, "invalid_request"),
        ] {
            let setup = setup(StandInDoor::default());
            setup.kept.next(NotRun {
                code,
                applied: Applied::Unknown,
                beside: Some(Beside::Permission(state)),
            });
            assert_eq!(
                call(&setup.area, "conversation.setApprovalMode", CHAT).await,
                Err(Told {
                    code: told,
                    applied: Applied::Unknown,
                    details: Some(json!({ "selectionState": wire })),
                })
            );
        }
    }
}

#[tokio::test]
async fn spec_sessarea_035_a_model_or_agent_that_is_none() {
    let setup = setup(StandInDoor::default());
    let with = |agent: &str, model: &str| json!({ "conversationId": CHAT, "requestId": "request", "agent": agent, "model": model });
    for params in [with("No agent", "model"), with("codex", " ")] {
        for refused in [
            on::<ConversationSetModel>(&setup.area, params.clone()).await,
            on::<ConversationSwitchAgent>(&setup.area, params).await,
        ] {
            let refused = refused.unwrap_err();
            assert_eq!(
                (refused.code, refused.applied),
                ("invalid_request", Applied::No)
            );
        }
    }
    assert_eq!(setup.kept.calls(), []);
}

fn may_meet(method: &str) -> Vec<ConversationError> {
    use ConversationError as E;
    let reaching = vec![
        E::NotFound,
        E::Deleted,
        E::Metadata,
        E::PlacementUnreadable,
        E::DeferredSourceUnavailable,
        E::DeferredSourceChanged,
        E::AgentUnsupported,
        E::EnvironmentNotConfigured,
        E::TurnRunning,
        E::SandboxResetDenied,
        E::CapabilitiesRefused {
            policies: Vec::new(),
        },
    ];
    let opening = vec![
        E::NotFound,
        E::Deleted,
        E::Metadata,
        E::PlacementUnreadable,
        E::DeferredSourceUnavailable,
        E::DeferredSourceChanged,
        E::Capacity,
        E::RequestConflict,
        E::AgentNotConfigured,
        E::AgentUnsupported,
        E::AgentUnavailable,
        E::LeaseRefused(LeaseRefusal::SandboxUnavailable),
        E::LeaseRefused(LeaseRefusal::EnvironmentBusy),
        E::EnvironmentNotConfigured,
        E::ModelUnavailable,
        E::ModelNotOfferedByProvider,
        E::ModelChangeUncertain,
        E::ApprovalModeUnavailable,
        E::ApprovalModeUncertain,
        E::Agent(AgentError::Closed),
        E::RevisionChanged,
        E::Audit,
    ];
    let own = match method {
        "conversation.resetSandbox" => {
            return reaching.into_iter().chain([E::RevisionChanged]).collect()
        }
        "conversation.close" => vec![E::AttachmentRelease(Box::new(E::Unavailable))],
        "conversation.reorder" => vec![E::Agent(AgentError::SubmissionUnresolved)],
        "conversation.setModel" => vec![
            E::ProfileNotUsable,
            E::SelectionChanged,
            E::ModelChangeNotApplied,
            E::TurnRunning,
        ],
        "conversation.switchAgent" => vec![
            E::ProfileNotUsable,
            E::ModelChangeNotApplied,
            E::TurnRunning,
        ],
        "conversation.setApprovalMode" => {
            vec![E::ApprovalModeNotApplied, E::ModelChangeNotApplied]
        }
        _ => vec![],
    };
    opening.into_iter().chain(own).collect()
}

#[tokio::test]
async fn spec_sessarea_033_what_the_service_may_meet_is_listed() {
    for method in METHODS {
        for error in may_meet(method) {
            let code = error_code(&error);
            let setup = setup(StandInDoor::default());
            setup.kept.next(NotRun {
                code,
                applied: Applied::No,
                beside: None,
            });
            let refused = call(&setup.area, method, CHAT).await.unwrap_err();
            assert_eq!(refused.code, code.as_str(), "{method}: {error:?}");
        }
    }
}

#[tokio::test]
async fn spec_sessarea_012_no_running() {
    let none = Arc::new(NoConversations);
    let area = RunningArea {
        door: Arc::new(StandInDoor::default()),
        runs: none.clone(),
        turns: none,
    };
    for method in METHODS {
        let refused = call(&area, method, CHAT).await.unwrap_err();
        assert_eq!(
            (refused.code, refused.applied),
            ("conversations_not_configured", Applied::No)
        );
    }
}
