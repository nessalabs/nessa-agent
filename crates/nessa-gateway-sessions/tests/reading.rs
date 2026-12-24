use std::sync::Arc;

use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_contract_sessions::methods::{
    AttachmentsRead, SessionsGet, SessionsGetActiveTurn, SessionsGetEarlier, SessionsGetIdentity,
    SessionsGetTranscript, SessionsList, SessionsListAll, SessionsSearchTranscript,
};
use nessa_conversation::application::{error_code, ConversationCaller, ConversationError};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_frame::Caller;
use nessa_gateway_sessions::stand_ins::{KeptReads, Looked, StandInDoor};
use nessa_gateway_sessions::{Between, NoConversations, NotRun, Opened, Pages, ReadingArea, Shut};
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::ConversationBound;
use serde_json::{json, Map, Value};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const PARENT: &str = "6ba7b811-9dad-41d1-80b4-00c04fd430c8";
const CHILD: &str = "6ba7b812-9dad-41d1-80b4-00c04fd430c8";

const METHODS: [&str; 9] = [
    "sessions.get",
    "sessions.getEarlier",
    "sessions.getActiveTurn",
    "sessions.getTranscript",
    "sessions.searchTranscript",
    "attachments.read",
    "sessions.getIdentity",
    "sessions.list",
    "sessions.listAll",
];

const OF_ONE_CHAT: usize = 7;

struct Setup {
    area: ReadingArea,
    door: Arc<StandInDoor>,
    kept: Arc<KeptReads>,
}

fn setup(door: StandInDoor, kept: KeptReads) -> Setup {
    let (door, kept) = (Arc::new(door), Arc::new(kept));
    Setup {
        area: ReadingArea {
            door: door.clone(),
            views: kept.clone(),
            history: kept.clone(),
        },
        door,
        kept,
    }
}

fn who() -> Value {
    json!({
        "sessionId": CHAT,
        "title": "A chat",
        "rootSessionId": CHAT,
        "delegatedBy": PARENT,
        "agent": "claude",
        "model": "model",
        "approvalMode": "auto",
        "subagents": [{ "sessionId": CHILD, "model": "model", "open": true }],
        "truncated": false,
        "ownershipKnown": true,
        "guidance": "none",
    })
}

fn view() -> Value {
    let mut features = Map::new();
    for (said, of) in [
        (
            "unknown",
            &[
                "permissionDenial",
                "nativeHookSuppression",
                "elicitationForwarding",
                "preToolPolicy",
                "policyEndTurn",
                "policyCloseAgentSession",
                "incomingElicitation",
            ][..],
        ),
        (
            "unsupported_not_implemented",
            &[
                "compactionReporting",
                "modelSwitchReporting",
                "permissionDeferral",
            ],
        ),
    ] {
        features.extend(
            of.iter()
                .map(|feature| ((*feature).to_owned(), json!(said))),
        );
    }
    features.insert("nativeHooks".to_owned(), json!("off"));
    json!({
        "sessionId": CHAT,
        "revision": "7",
        "serverNowMs": 9,
        "messages": [],
        "pending": [],
        "permissions": [],
        "tools": [],
        "capabilities": {
            "queue": true,
            "steer": true,
            "resume": true,
            "permissions": true,
            "imageInput": false,
            "agentFeatures": features,
        },
        "lifecycle": { "phase": "attached" },
        "truncated": false,
        "earlier": false,
        "queueComplete": true,
        "transcriptState": "complete",
        "artifacts": [],
        "artifactsTotal": 0,
        "notes": [],
        "handoffs": [],
        "unreadable": [],
        "unreadableTruncated": false,
        "title": null,
        "questions": [],
        "approvalMode": "auto",
        "approvalModes": [],
        "agent": "claude",
        "model": "model",
    })
}

fn kept() -> KeptReads {
    KeptReads::showing(view(), who())
}

fn reads() -> Setup {
    setup(StandInDoor::default(), kept())
}

fn me() -> Caller {
    owner(person("person", "org"))
}

fn chat() -> ConversationId {
    ConversationId::new(CHAT).unwrap()
}

fn mine() -> Opened {
    Opened {
        chat: chat(),
        acting: ConversationCaller::signed_in(&person("person", "org"), "frame".to_owned()),
    }
}

fn nothing(code: &'static str) -> Said {
    (Happened::Nothing, code, None)
}

async fn call(area: &ReadingArea, method: &str, chat: &str) -> Result<Value, Said> {
    let (me, of) = (me(), json!({ "sessionId": chat }));
    let with = |more: Value| {
        let mut params = of.clone();
        let given = params.as_object_mut().unwrap();
        given.extend(more.as_object().unwrap().clone());
        params
    };
    match method {
        "sessions.get" => ask::<SessionsGet>(area, &me, of).await,
        "sessions.getEarlier" => {
            let before = with(json!({ "beforeTurn": 9 }));
            ask::<SessionsGetEarlier>(area, &me, before).await
        }
        "sessions.getActiveTurn" => ask::<SessionsGetActiveTurn>(area, &me, of).await,
        "sessions.getTranscript" => {
            let page = with(json!({ "before": 8, "limit": 3 }));
            ask::<SessionsGetTranscript>(area, &me, page).await
        }
        "sessions.searchTranscript" => {
            let page = with(json!({ "query": "look" }));
            ask::<SessionsSearchTranscript>(area, &me, page).await
        }
        "attachments.read" => {
            let file = with(json!({ "attachmentId": "file", "offset": 5 }));
            ask::<AttachmentsRead>(area, &me, file).await
        }
        "sessions.getIdentity" => ask::<SessionsGetIdentity>(area, &me, of).await,
        "sessions.list" => ask::<SessionsList>(area, &me, json!({ "archived": true })).await,
        _ => ask::<SessionsListAll>(area, &me, json!({ "archived": true })).await,
    }
}

#[tokio::test]
async fn spec_sessarea_092_each_read_looks_once_at_what_it_names() {
    let pages = |before, most, tools, saying: Option<&str>| {
        let saying = saying.map(str::to_owned);
        let pages = Pages {
            before,
            most,
            tools,
            saying,
        };
        vec![Looked::Pages(mine(), pages)]
    };
    let between = Between {
        before: ConversationBound::Turn(9),
        after: None,
    };
    for (method, looked, read) in [
        (
            "sessions.getEarlier",
            vec![Looked::Earlier(chat(), between)],
            vec![],
        ),
        (
            "sessions.getActiveTurn",
            vec![Looked::Watch(chat()), Looked::Turn(mine())],
            vec![],
        ),
        (
            "sessions.getTranscript",
            pages(Some(8), Some(3), false, None),
            vec![chat()],
        ),
        (
            "sessions.searchTranscript",
            pages(None, None, true, Some("look")),
            vec![chat()],
        ),
        (
            "attachments.read",
            vec![
                Looked::Files(chat()),
                Looked::File(mine(), "file".to_owned(), 5),
            ],
            vec![],
        ),
        ("sessions.list", vec![Looked::List(true)], vec![]),
        (
            "sessions.listAll",
            vec![Looked::Observe(true, None)],
            vec![],
        ),
    ] {
        let setup = reads();
        let answer = call(&setup.area, method, CHAT).await;
        assert!(answer.is_ok(), "{method}: {answer:?}");
        assert_eq!(setup.kept.looked(), looked, "{method}");
        assert_eq!(setup.door.read(), read, "{method}");
        assert_eq!(setup.door.asked(), []);
    }
}

#[tokio::test]
async fn spec_sessarea_092_a_chat_is_read_as_it_is_shown() {
    let setup = reads();
    assert_eq!(call(&setup.area, "sessions.get", CHAT).await, Ok(view()));
    assert_eq!(setup.kept.looked(), [Looked::Read(chat())]);
}

#[tokio::test]
async fn spec_sessarea_092_a_turn_under_way_is_named() {
    let setup = reads();
    assert_eq!(
        call(&setup.area, "sessions.getActiveTurn", CHAT).await,
        Ok(json!({ "sessionId": CHAT, "turnId": "turn" }))
    );
}

#[tokio::test]
async fn spec_sessarea_093_a_chat_names_only_the_chats_its_reader_may_see() {
    let setup = reads();
    let seen = call(&setup.area, "sessions.getIdentity", CHAT)
        .await
        .unwrap();
    assert_eq!(seen["delegatedBy"], json!(PARENT));
    assert_eq!(seen["subagents"][0]["sessionId"], json!(CHILD));

    let parent = ConversationId::new(PARENT).unwrap();
    let child = ConversationId::new(CHILD).unwrap();
    for (hidden, delegated, children) in [(&parent, false, 1), (&child, true, 0)] {
        let door = StandInDoor::hiding_only(hidden.clone(), Shut::NotAllowed);
        let setup = self::setup(door, kept());
        let seen = call(&setup.area, "sessions.getIdentity", CHAT)
            .await
            .unwrap();
        assert_eq!(seen.get("delegatedBy").is_some(), delegated);
        assert_eq!(seen["subagents"].as_array().unwrap().len(), children);
        assert_eq!(setup.door.read(), [chat(), parent.clone(), child.clone()]);
    }
}

#[tokio::test]
async fn spec_sessarea_094_a_read_that_is_shut_out_says_why() {
    for (why, code) in [
        (Shut::NotAllowed, "not_allowed"),
        (Shut::Because("session_not_found"), "session_not_found"),
        (Shut::Because("session_deleted"), "session_deleted"),
    ] {
        for method in &METHODS[..OF_ONE_CHAT] {
            let setup = setup(StandInDoor::hiding(why), kept().shut(why));
            assert_eq!(
                call(&setup.area, method, CHAT).await,
                Err(nothing(code)),
                "{method}"
            );
            let looked = setup.kept.looked();
            assert!(!looked.iter().any(|looked| matches!(
                looked,
                Looked::Turn(_) | Looked::Pages(..) | Looked::File(..) | Looked::Who(_)
            )));
        }
    }
}

#[tokio::test]
async fn spec_sessarea_087_a_malformed_read_reaches_nothing() {
    let setup = reads();
    for method in &METHODS[..OF_ONE_CHAT] {
        assert_eq!(
            call(&setup.area, method, "no id").await,
            Err(nothing("invalid_request")),
            "{method}"
        );
    }
    let nowhere = json!({ "sessionId": CHAT });
    assert_eq!(
        ask::<SessionsGetEarlier>(&setup.area, &me(), nowhere).await,
        Err(nothing("invalid_request"))
    );
    assert_eq!(setup.kept.looked(), []);
    assert_eq!(setup.door.read(), []);
}

fn may_meet(method: &str) -> Vec<ConversationError> {
    use ConversationError as E;
    if !METHODS[..OF_ONE_CHAT].contains(&method) {
        return vec![E::Metadata, E::RevisionChanged];
    }
    let every = vec![
        E::NotFound,
        E::Deleted,
        E::Metadata,
        E::PlacementUnreadable,
        E::DeferredSourceUnavailable,
        E::DeferredSourceChanged,
        E::RevisionChanged,
        E::Agent(AgentError::Closed),
    ];
    let own = match method {
        "sessions.get" => vec![
            E::Capacity,
            E::AgentNotConfigured,
            E::ProfileRequired,
            E::ProfileNotUsable,
            E::ModelAccountMissing,
            E::OwnerRequired,
            E::Revoked,
            E::Audit,
        ],
        "sessions.getEarlier" | "sessions.getActiveTurn" => vec![E::Capacity, E::Audit],
        "attachments.read" => vec![E::AttachmentNotFound],
        _ => Vec::new(),
    };
    [every, own].concat()
}

#[tokio::test]
async fn spec_sessarea_088_what_the_service_may_meet_is_listed() {
    for method in METHODS {
        for error in may_meet(method) {
            let code = error_code(&error);
            let setup = reads();
            setup.kept.next(NotRun {
                code,
                applied: Applied::No,
                beside: None,
            });
            assert_eq!(
                call(&setup.area, method, CHAT).await,
                Err(nothing(code.as_str())),
                "{method}: {error:?}"
            );
        }
    }
}

#[tokio::test]
async fn spec_sessarea_012_no_history() {
    let mut setup = reads();
    setup.area.history = Arc::new(NoConversations);
    for method in [
        "sessions.getActiveTurn",
        "sessions.getTranscript",
        "sessions.searchTranscript",
        "attachments.read",
        "sessions.getIdentity",
    ] {
        assert_eq!(
            call(&setup.area, method, CHAT).await,
            Err(nothing("not_supported")),
            "{method}"
        );
    }
}
