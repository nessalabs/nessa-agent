use std::sync::Arc;

use nessa_contract_sessions::methods::{ReplyStylesGet, ReplyStylesSet};
use nessa_contract_sessions::shapes::{
    ReplyStyleMode, ReplyStyleRole, ReplyStyleSelection, ReplyStyles, ReplyStylesGetParams,
    ReplyStylesSetParams,
};
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_gateway_sessions::stand_ins::{KeptReplyStyles, StyleFault};
use nessa_gateway_sessions::{NoConversations, ReplyStyleArea};
use nessa_product_values::SharedRefusal;
use nessa_product_values::UnlistedCode;

use serde_json::json;

const CHANNEL: &str = "ch_bbbbbbbbbb";
const NOT_FOUND: UnlistedCode = UnlistedCode("project_not_found");
const UNAVAILABLE: UnlistedCode = UnlistedCode("reply_style_unavailable");

type Answer = Result<ReplyStyles, Refused<UnlistedCode>>;

struct Setup {
    area: ReplyStyleArea,
    kept: Arc<KeptReplyStyles>,
}

fn setup() -> Setup {
    let kept = Arc::new(KeptReplyStyles::default());
    Setup {
        area: ReplyStyleArea {
            styles: kept.clone(),
        },
        kept,
    }
}

fn caller() -> Caller {
    owner(person("person", "org"))
}

async fn read(area: &ReplyStyleArea, channel: Option<&str>) -> Answer {
    let params = ReplyStylesGetParams {
        project_id: channel.map(str::to_owned),
    };
    Handle::<ReplyStylesGet>::handle(area, &caller(), params).await
}

async fn set(
    area: &ReplyStyleArea,
    channel: Option<&str>,
    mode: ReplyStyleSelection,
    text: Option<&str>,
) -> Answer {
    set_for(area, ReplyStyleRole::Session, channel, mode, text).await
}

async fn set_for(
    area: &ReplyStyleArea,
    role: ReplyStyleRole,
    channel: Option<&str>,
    mode: ReplyStyleSelection,
    text: Option<&str>,
) -> Answer {
    let params = ReplyStylesSetParams {
        project_id: channel.map(str::to_owned),
        role,
        mode,
        text: text.map(str::to_owned),
    };
    Handle::<ReplyStylesSet>::handle(area, &caller(), params).await
}

fn refused(answer: Answer) -> Refused<UnlistedCode> {
    answer.err().expect("it is refused")
}

#[tokio::test]
async fn spec_sessarea_007_each_choice_is_answered_as_it_is_kept() {
    for (mode, text, own, effective) in [
        (
            ReplyStyleSelection::Off,
            None,
            Some(ReplyStyleMode::Off),
            ReplyStyleMode::Off,
        ),
        (
            ReplyStyleSelection::Custom,
            Some("Short."),
            Some(ReplyStyleMode::Custom),
            ReplyStyleMode::Custom,
        ),
        (
            ReplyStyleSelection::Plain,
            None,
            Some(ReplyStyleMode::Plain),
            ReplyStyleMode::Plain,
        ),
        (
            ReplyStyleSelection::Default,
            None,
            None,
            ReplyStyleMode::Plain,
        ),
    ] {
        for role in [ReplyStyleRole::Coordinator, ReplyStyleRole::Session] {
            let setup = setup();
            let answer = set_for(&setup.area, role, None, mode, text)
                .await
                .ok()
                .unwrap();
            assert!(answer.project_id.is_none() && answer.project.is_none());
            let (coordinator, thread) = (
                (answer.nessa.coordinator, answer.effective.coordinator),
                (answer.nessa.session, answer.effective.session),
            );
            let (chosen, other) = match role {
                ReplyStyleRole::Coordinator => (coordinator, thread),
                ReplyStyleRole::Session => (thread, coordinator),
            };
            assert_eq!(chosen.0.map(|choice| choice.mode), own);
            assert_eq!(chosen.1.mode, effective);
            assert_eq!(chosen.1.text.as_deref(), text);
            assert!(other.0.is_none());
            assert_eq!(other.1.mode, ReplyStyleMode::Plain);
        }
    }
}

#[tokio::test]
async fn spec_sessarea_007_a_channel_shows_both_levels() {
    let setup = setup();
    let by = nessa_conversation::application::ConversationCaller {
        organization_id: caller().organization().clone(),
        principal_id: caller().principal().clone(),
        surface_id: "panel".to_owned(),
        action_id: "create".to_owned(),
        person: None,
    };
    setup
        .kept
        .put_channel(&by, &ChannelId::new(CHANNEL).unwrap());
    set(&setup.area, None, ReplyStyleSelection::Off, None)
        .await
        .ok()
        .unwrap();

    let answer = read(&setup.area, Some(CHANNEL)).await.ok().unwrap();
    assert_eq!(answer.project_id.as_deref(), Some(CHANNEL));
    assert!(answer.project.unwrap().session.is_none());
    assert_eq!(answer.effective.session.mode, ReplyStyleMode::Off);
    assert_eq!(answer.effective.coordinator.mode, ReplyStyleMode::Plain);

    let answer = set(
        &setup.area,
        Some(CHANNEL),
        ReplyStyleSelection::Custom,
        Some("Short."),
    )
    .await
    .ok()
    .unwrap();
    let own = answer.project.unwrap().session.unwrap();
    assert_eq!(own.mode, ReplyStyleMode::Custom);
    assert_eq!(own.text.as_deref(), Some("Short."));
    assert_eq!(answer.nessa.session.unwrap().mode, ReplyStyleMode::Off);
    assert_eq!(answer.effective.session.mode, ReplyStyleMode::Custom);
}

#[tokio::test]
async fn spec_sessarea_008_a_change_names_the_person_and_the_request() {
    let setup = setup();
    set(&setup.area, None, ReplyStyleSelection::Off, None)
        .await
        .ok()
        .unwrap();
    let caller = caller();
    let by = &setup.kept.changed_by()[0];
    assert_eq!(&by.principal_id, caller.principal());
    assert_eq!(&by.organization_id, caller.organization());
    assert_eq!(by.surface_id, caller.credential().as_str());
    assert_eq!(by.action_id, caller.frame());
}

#[tokio::test]
async fn spec_sessarea_009_a_request_that_makes_no_sense_changes_nothing() {
    let setup = setup();
    let long = "a".repeat(20_000);
    for (channel, mode, text) in [
        (Some("not-an-id"), ReplyStyleSelection::Off, None),
        (None, ReplyStyleSelection::Custom, None),
        (None, ReplyStyleSelection::Custom, Some("  ")),
        (None, ReplyStyleSelection::Custom, Some(long.as_str())),
        (None, ReplyStyleSelection::Off, Some("text")),
        (None, ReplyStyleSelection::Plain, Some("text")),
        (None, ReplyStyleSelection::Default, Some("text")),
    ] {
        assert_eq!(
            refused(set(&setup.area, channel, mode, text).await),
            Refused::Shared(SharedRefusal::InvalidRequest)
        );
    }
    assert_eq!(
        refused(read(&setup.area, Some("not-an-id")).await),
        Refused::Shared(SharedRefusal::InvalidRequest)
    );
    assert!(setup.kept.changed_by().is_empty());
}

#[tokio::test]
async fn spec_sessarea_009_a_channel_not_found() {
    let setup = setup();
    assert_eq!(
        refused(read(&setup.area, Some(CHANNEL)).await),
        Refused::Because(NOT_FOUND)
    );
    assert_eq!(
        refused(set(&setup.area, Some(CHANNEL), ReplyStyleSelection::Off, None).await),
        Refused::Because(NOT_FOUND)
    );
}

#[tokio::test]
async fn spec_sessarea_009_lost_answer() {
    for (fault, happened) in [
        (StyleFault::Breaks, false),
        (StyleFault::LosesTheAnswer, true),
    ] {
        let setup = setup();
        setup.kept.next(fault);
        assert_eq!(
            refused(set(&setup.area, None, ReplyStyleSelection::Off, None).await),
            Refused::Unknown(UNAVAILABLE)
        );
        assert_eq!(!setup.kept.changed_by().is_empty(), happened);
        setup.kept.next(fault);
        assert_eq!(
            refused(read(&setup.area, None).await),
            Refused::Because(UNAVAILABLE)
        );
    }
}

#[test]
fn the_area_answers_its_two_methods() {
    let routes = setup().area.routes();
    assert!(routes.answers("replyStyles.get"));
    assert!(routes.answers("replyStyles.set"));
}

#[test]
fn spec_sessarea_009_null_is_refused() {
    let read = |params| serde_json::from_value::<ReplyStylesGetParams>(params);
    let set = |params| serde_json::from_value::<ReplyStylesSetParams>(params);
    assert!(read(json!({})).is_ok());
    assert!(read(json!({ "projectId": null })).is_err());
    assert!(set(json!({ "role": "session", "mode": "off" })).is_ok());
    for field in ["projectId", "text"] {
        let mut params = json!({ "role": "session", "mode": "off" });
        params[field] = json!(null);
        assert!(set(params).is_err(), "{field}");
    }
}

#[tokio::test]
async fn spec_sessarea_012_no_reply_styles() {
    let area = ReplyStyleArea {
        styles: Arc::new(NoConversations),
    };
    let caller = owner(person("person", "org"));
    let params = ReplyStylesGetParams { project_id: None };
    assert_eq!(
        Handle::<ReplyStylesGet>::handle(&area, &caller, params)
            .await
            .err()
            .unwrap(),
        Refused::Because(UnlistedCode("reply_style_unavailable"))
    );
    let changed = set(&area, None, ReplyStyleSelection::Off, None).await;
    assert_eq!(
        changed.err().unwrap(),
        Refused::Because(UnlistedCode("reply_style_unavailable"))
    );
}
