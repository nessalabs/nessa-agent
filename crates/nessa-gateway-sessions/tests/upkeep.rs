use std::sync::Arc;

use nessa_artifacts::application::ChatArtifacts;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_contract_sessions::methods::{
    ConversationArchive, ConversationDelete, ConversationRename, ConversationUnarchive,
};
use nessa_contract_sessions::shapes::{
    ConversationArchiveParams, ConversationDeleteParams, ConversationRenameParams,
};
use nessa_conversation::application::{AccessAction, ConversationCaller};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_gateway_sessions::stand_ins::{Asked, Chat, Fault, KeptUpkeep, StandInDoor};
use nessa_gateway_sessions::{NoConversations, Shut, UpkeepArea};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::shapes::ConversationMutationResult;
use nessa_product_values::SharedRefusal;
use nessa_product_values::UnlistedCode;
use nessa_session_view::domain::ConversationId;

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";

type Changed = Result<ConversationMutationResult, Refused<UnlistedCode>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Rename,
    Archive,
    Unarchive,
    Delete,
}

const ALL: [Method; 4] = [
    Method::Rename,
    Method::Archive,
    Method::Unarchive,
    Method::Delete,
];

struct Setup {
    area: UpkeepArea,
    door: Arc<StandInDoor>,
    upkeep: Arc<KeptUpkeep>,
}

fn chat() -> ConversationId {
    ConversationId::new(CHAT).unwrap()
}

fn setup(door: StandInDoor) -> Setup {
    let door = Arc::new(door);
    let upkeep = Arc::new(KeptUpkeep::default());
    upkeep.put(
        chat(),
        Chat::of(
            &ConversationCaller {
                organization_id: OrganizationId::new("org").unwrap(),
                principal_id: PrincipalId::new("person").unwrap(),
                surface_id: "panel".to_owned(),
                action_id: "create".to_owned(),
                person: None,
            },
            true,
        ),
    );
    Setup {
        area: UpkeepArea {
            door: door.clone(),
            upkeep: upkeep.clone(),
        },
        door,
        upkeep,
    }
}

fn caller(principal: &str) -> Caller {
    owner(person(principal, "org"))
}

async fn call(area: &UpkeepArea, method: Method, principal: &str, id: &str) -> Changed {
    let caller = caller(principal);
    let conversation_id = id.to_owned();
    let request_id = "request".to_owned();
    match method {
        Method::Rename => {
            let params = ConversationRenameParams {
                conversation_id,
                request_id,
                title: "Named".to_owned(),
            };
            Handle::<ConversationRename>::handle(area, &caller, params).await
        }
        Method::Archive | Method::Unarchive => {
            let params = ConversationArchiveParams {
                conversation_id,
                request_id,
            };
            if method == Method::Archive {
                Handle::<ConversationArchive>::handle(area, &caller, params).await
            } else {
                Handle::<ConversationUnarchive>::handle(area, &caller, params).await
            }
        }
        Method::Delete => {
            let params = ConversationDeleteParams {
                conversation_id,
                request_id,
                delete_artifacts: Some(true),
            };
            Handle::<ConversationDelete>::handle(area, &caller, params).await
        }
    }
}

fn code(code: ConversationErrorCode) -> UnlistedCode {
    UnlistedCode(code.as_str())
}

#[tokio::test]
async fn spec_sessarea_005_said_yes() {
    for (method, applied) in [
        (Method::Rename, true),
        (Method::Archive, true),
        (Method::Unarchive, false),
        (Method::Delete, true),
    ] {
        let setup = setup(StandInDoor::default());
        let answer = call(&setup.area, method, "person", CHAT).await.unwrap();
        assert_eq!(answer.request_id, "request", "{method:?}");
        assert_eq!(answer.applied, applied, "{method:?}");

        let kept = setup.upkeep.chat(&chat()).unwrap();
        assert_eq!(
            kept.title.map(|title| title.as_str().to_owned()),
            (method == Method::Rename).then(|| "Named".to_owned())
        );
        assert_eq!(kept.archived, method == Method::Archive);
        assert_eq!(
            kept.deleted
                .map(|(by, artifacts)| (by.action_id, artifacts)),
            (method == Method::Delete).then(|| ("request".to_owned(), ChatArtifacts::Delete))
        );
    }
}

#[tokio::test]
async fn unarchive_brings_an_archived_chat_back() {
    let setup = setup(StandInDoor::default());
    call(&setup.area, Method::Archive, "person", CHAT)
        .await
        .unwrap();
    let back = call(&setup.area, Method::Unarchive, "person", CHAT)
        .await
        .unwrap();
    assert!(back.applied);
    assert!(!setup.upkeep.chat(&chat()).unwrap().archived);
}

#[tokio::test]
async fn spec_sessarea_005_not_said_or_said_no() {
    for asked in [None, Some(false)] {
        let setup = setup(StandInDoor::default());
        let params = ConversationDeleteParams {
            conversation_id: CHAT.to_owned(),
            request_id: "request".to_owned(),
            delete_artifacts: asked,
        };
        Handle::<ConversationDelete>::handle(&setup.area, &caller("person"), params)
            .await
            .unwrap();
        let (_, artifacts) = setup.upkeep.chat(&chat()).unwrap().deleted.unwrap();
        assert_eq!(artifacts, ChatArtifacts::Keep);
    }
}

#[tokio::test]
async fn spec_sessarea_001_asked_once() {
    for method in ALL {
        let setup = setup(StandInDoor::default());
        call(&setup.area, method, "person", CHAT).await.unwrap();
        assert_eq!(
            setup.door.asked(),
            [Asked {
                method: match method {
                    Method::Rename => "conversation.rename",
                    Method::Archive => "conversation.archive",
                    Method::Unarchive => "conversation.unarchive",
                    Method::Delete => "conversation.delete",
                },
                principal: "person".to_owned(),
                chat: chat(),
                request_id: "request".to_owned(),
                when_deleted: if method == Method::Delete {
                    AccessAction::Erase
                } else {
                    AccessAction::Act
                },
            }]
        );
    }
}

#[tokio::test]
async fn spec_sessarea_001_shut() {
    let because = ConversationErrorCode::CapabilitiesRefused;
    for (shut, told) in [
        (Shut::NotAllowed, Refused::Shared(SharedRefusal::NotAllowed)),
        (
            Shut::NotSignedIn,
            Refused::Shared(SharedRefusal::NotSignedIn),
        ),
        (
            Shut::Unavailable,
            Refused::Shared(SharedRefusal::Unavailable),
        ),
        (
            Shut::Because(because.as_str()),
            Refused::Because(code(because)),
        ),
    ] {
        for method in ALL {
            let setup = setup(StandInDoor::shut(shut));
            let refused = call(&setup.area, method, "person", CHAT)
                .await
                .err()
                .unwrap();
            assert_eq!(refused, told, "{method:?}");
            assert_eq!(setup.upkeep.calls(), 0, "{method:?}");
        }
    }
}

#[tokio::test]
async fn spec_sessarea_002_bad_id() {
    for method in ALL {
        let setup = setup(StandInDoor::default());
        let refused = call(&setup.area, method, "person", "not-an-id")
            .await
            .err()
            .unwrap();
        assert_eq!(refused, Refused::Shared(SharedRefusal::InvalidRequest));
        assert!(setup.door.asked().is_empty());
        assert_eq!(setup.upkeep.calls(), 0);
    }
}

#[tokio::test]
async fn spec_sessarea_002_bad_title() {
    let params = || ConversationRenameParams {
        conversation_id: CHAT.to_owned(),
        request_id: "request".to_owned(),
        title: " two\nlines ".to_owned(),
    };
    for (door, told) in [
        (
            StandInDoor::default(),
            Refused::Shared(SharedRefusal::InvalidRequest),
        ),
        (
            StandInDoor::shut(Shut::NotAllowed),
            Refused::Shared(SharedRefusal::NotAllowed),
        ),
    ] {
        let setup = setup(door);
        let refused =
            Handle::<ConversationRename>::handle(&setup.area, &caller("person"), params())
                .await
                .err()
                .unwrap();
        assert_eq!(refused, told);
        assert_eq!(setup.upkeep.calls(), 0);
    }
}

#[tokio::test]
async fn a_chat_of_someone_else_is_not_found_and_stays_as_it_was() {
    for method in ALL {
        let setup = setup(StandInDoor::default());
        let before = setup.upkeep.chat(&chat());
        let refused = call(&setup.area, method, "other", CHAT)
            .await
            .err()
            .unwrap();
        assert_eq!(
            refused,
            Refused::Because(code(ConversationErrorCode::ConversationNotFound))
        );
        assert_eq!(setup.upkeep.chat(&chat()), before);
    }
}

#[tokio::test]
async fn spec_sessarea_003_lost_answer() {
    for method in [Method::Rename, Method::Archive, Method::Delete] {
        for (fault, happened) in [(Fault::Breaks, false), (Fault::LosesTheAnswer, true)] {
            let setup = setup(StandInDoor::default());
            let before = setup.upkeep.chat(&chat());
            setup.upkeep.next(fault);
            let refused = call(&setup.area, method, "person", CHAT)
                .await
                .err()
                .unwrap();
            assert_eq!(
                refused,
                Refused::Unknown(code(ConversationErrorCode::ConversationStorageUnavailable)),
                "{method:?} {fault:?}"
            );
            assert_eq!(setup.upkeep.chat(&chat()) != before, happened);
        }
    }
}

#[test]
fn the_area_answers_its_four_methods() {
    let routes = setup(StandInDoor::default()).area.routes();
    for method in [
        "conversation.rename",
        "conversation.archive",
        "conversation.unarchive",
        "conversation.delete",
    ] {
        assert!(routes.answers(method), "{method}");
    }
}

#[tokio::test]
async fn spec_sessarea_001_works_as_the_person_the_door_names() {
    for method in ALL {
        let setup = setup(StandInDoor::opening_as(PrincipalId::new("person").unwrap()));
        call(&setup.area, method, "guest", CHAT).await.unwrap();
        assert_eq!(setup.door.asked()[0].principal, "guest", "{method:?}");
        if let Some((by, _)) = setup.upkeep.chat(&chat()).unwrap().deleted {
            assert_eq!(by.principal_id.as_str(), "person");
        }
    }
}

#[tokio::test]
async fn spec_sessarea_012_no_chats() {
    let area = UpkeepArea {
        door: Arc::new(StandInDoor::default()),
        upkeep: Arc::new(NoConversations),
    };
    for method in ALL {
        assert_eq!(
            call(&area, method, "person", CHAT).await.err().unwrap(),
            Refused::Because(code(ConversationErrorCode::ConversationsNotConfigured)),
            "{method:?}"
        );
    }
}

#[test]
fn spec_sessarea_001_a_door_tells_why() {
    for (told, shut) in [
        ("forbidden", Shut::NotAllowed),
        ("unauthorized", Shut::NotSignedIn),
        ("temporarily_unavailable", Shut::Unavailable),
        (
            "conversation_not_found",
            Shut::Because("conversation_not_found"),
        ),
    ] {
        assert_eq!(Shut::told(told), shut);
    }
}
