use std::sync::Arc;

use nessa_auth_ports::domain::PrincipalId;
use nessa_contract_sessions::methods::{
    SessionsRemoveCompanion, SessionsRemoveCompanionError, SessionsSetCompanion,
    SessionsSetCompanionError,
};
use nessa_contract_sessions::shapes::{SessionsRemoveCompanionParams, SessionsSetCompanionParams};
use nessa_conversation::application::CompanionOwner;
use nessa_gateway_frame::testing::{admitted, owner, person};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused};
use nessa_gateway_sessions::stand_ins::{KeptCompanions, StandInDoor};
use nessa_gateway_sessions::{CompanionsArea, NoConversations, Shut};
use nessa_product_values::shapes::SessionMutationResult;
use nessa_product_values::SharedRefusal;
use nessa_types::app_identity::ExtensionAppId;

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";

type Changed<E> = Result<SessionMutationResult, Refused<E>>;

fn refused<E>(changed: Changed<E>) -> Option<Refused<E>> {
    changed.err()
}

struct Setup {
    area: CompanionsArea,
    kept: Arc<KeptCompanions>,
}

fn setup(door: StandInDoor) -> Setup {
    keeping(door, KeptCompanions::default())
}

fn keeping(door: StandInDoor, kept: KeptCompanions) -> Setup {
    let kept = Arc::new(kept);
    Setup {
        area: CompanionsArea {
            door: Arc::new(door),
            companions: kept.clone(),
        },
        kept,
    }
}

fn app(id: &str) -> Caller {
    admitted(
        person("person", "org"),
        AdmittedAs::App {
            app: ExtensionAppId::new(id).unwrap(),
            person: PrincipalId::new("person").unwrap(),
            project: None,
        },
    )
}

fn params() -> SessionsSetCompanionParams {
    SessionsSetCompanionParams {
        session_id: CHAT.to_owned(),
        request_id: "request".to_owned(),
        view: "phone".to_owned(),
        at: Some("udid-1".to_owned()),
        title: "iPhone 17e".to_owned(),
        status: Some("Running".to_owned()),
        lends: None,
    }
}

async fn set(
    setup: &Setup,
    caller: &Caller,
    params: SessionsSetCompanionParams,
) -> Changed<SessionsSetCompanionError> {
    Handle::<SessionsSetCompanion>::handle(&setup.area, caller, params).await
}

async fn remove(
    setup: &Setup,
    caller: &Caller,
    plugin: Option<&str>,
) -> Changed<SessionsRemoveCompanionError> {
    remove_at(setup, caller, plugin, None).await
}

async fn remove_at(
    setup: &Setup,
    caller: &Caller,
    plugin: Option<&str>,
    at: Option<&str>,
) -> Changed<SessionsRemoveCompanionError> {
    let params = SessionsRemoveCompanionParams {
        session_id: CHAT.to_owned(),
        request_id: "request".to_owned(),
        plugin_id: plugin.map(str::to_owned),
        view: "phone".to_owned(),
        at: at.map(str::to_owned),
    };
    Handle::<SessionsRemoveCompanion>::handle(&setup.area, caller, params).await
}

#[tokio::test]
async fn spec_companion_001_set_is_the_calling_plugins_own() {
    let setup = setup(StandInDoor::default());
    let first = set(&setup, &app("phones"), params()).await.unwrap();
    assert!(first.applied);
    assert_eq!(first.request_id, "request");
    assert!(!set(&setup, &app("phones"), params()).await.unwrap().applied);
    let kept = setup.kept.all();
    assert_eq!(kept.len(), 1);
    let phones = CompanionOwner::App(ExtensionAppId::new("phones").unwrap());
    assert_eq!(kept[0].key.owner, phones);
    assert_eq!(kept[0].words.at.as_deref(), Some("udid-1"));
}

#[tokio::test]
async fn spec_companion_001_a_person_sets_nessas_own() {
    let setup = setup(StandInDoor::default());
    let person = owner(person("person", "org"));
    assert!(set(&setup, &person, params()).await.unwrap().applied);
    assert_eq!(setup.kept.all()[0].key.owner, CompanionOwner::Nessa);
}

#[tokio::test]
async fn spec_lent_010_it_lends_everything_unless_something_else_is_said() {
    use nessa_contract_sessions::shapes::CompanionLends as Asked;
    use nessa_session_view::view::CompanionLends;

    for (asked, lends) in [
        (None, CompanionLends::Everything),
        (Some(Asked::Everything), CompanionLends::Everything),
        (Some(Asked::Reading), CompanionLends::Reading),
        (Some(Asked::Nothing), CompanionLends::Nothing),
    ] {
        let setup = setup(StandInDoor::default());
        let mut params = params();
        params.lends = asked;
        set(&setup, &app("phones"), params).await.unwrap();
        assert_eq!(setup.kept.all()[0].words.lends, lends);
    }
}

#[tokio::test]
async fn spec_companion_001_refused_by_the_policy_and_in_a_chat_it_may_not_change() {
    let open = keeping(StandInDoor::default(), KeptCompanions::refusing());
    let not_allowed = Some(Refused::Shared(SharedRefusal::NotAllowed));
    let answer = set(&open, &app("phones"), params()).await;
    assert_eq!(refused(answer), not_allowed);
    let answer = remove(&open, &app("other"), Some("phones")).await;
    assert_eq!(
        refused(answer),
        Some(Refused::Shared(SharedRefusal::NotAllowed))
    );

    let shut = setup(StandInDoor::shut(Shut::NotAllowed));
    let answer = set(&shut, &app("phones"), params()).await;
    assert_eq!(refused(answer), not_allowed);
    let answer = remove(&shut, &app("phones"), None).await;
    assert_eq!(
        refused(answer),
        Some(Refused::Shared(SharedRefusal::NotAllowed))
    );
    assert!(shut.kept.all().is_empty());
}

#[tokio::test]
async fn spec_companion_001_words_that_cannot_be_shown_are_refused() {
    let setup = setup(StandInDoor::default());
    let long = |count: usize| "a".repeat(count);
    let with = |change: &dyn Fn(&mut SessionsSetCompanionParams)| {
        let mut params = params();
        change(&mut params);
        params
    };
    for bad in [
        with(&|params| params.view = "Not A View".to_owned()),
        with(&|params| params.title = String::new()),
        with(&|params| params.title = " iPhone\n".to_owned()),
        with(&|params| params.title = long(81)),
        with(&|params| params.status = Some(long(121))),
        with(&|params| params.at = Some(String::new())),
        with(&|params| params.at = Some(long(513))),
        with(&|params| params.at = Some("shelf\u{1}2".to_owned())),
        with(&|params| params.session_id = "not-an-id".to_owned()),
    ] {
        assert_eq!(
            refused(set(&setup, &app("phones"), bad).await),
            Some(Refused::Shared(SharedRefusal::InvalidRequest))
        );
    }
    assert!(setup.kept.all().is_empty());
}

#[tokio::test]
async fn spec_companion_002_removed_only_while_it_shows_what_is_named() {
    let setup = setup(StandInDoor::default());
    let phones = app("phones");
    set(&setup, &phones, params()).await.unwrap();
    let other = remove_at(&setup, &phones, None, Some("udid-2")).await;
    assert!(!other.unwrap().applied);
    assert_eq!(setup.kept.all().len(), 1);
    let odd = remove_at(&setup, &phones, None, Some("")).await;
    assert!(matches!(refused(odd), Some(Refused::Shared(_))));
    let this = remove_at(&setup, &phones, None, Some("udid-1")).await;
    assert!(this.unwrap().applied);
}

#[tokio::test]
async fn spec_companion_002_the_one_named_is_removed_and_a_plugins_own_when_none_is() {
    let setup = setup(StandInDoor::default());
    set(&setup, &app("phones"), params()).await.unwrap();
    assert!(!remove(&setup, &app("other"), None).await.unwrap().applied);
    let person = owner(person("person", "org"));
    assert!(!remove(&setup, &person, None).await.unwrap().applied);
    assert_eq!(setup.kept.all().len(), 1);
    assert!(
        remove(&setup, &person, Some("phones"))
            .await
            .unwrap()
            .applied
    );

    set(&setup, &app("phones"), params()).await.unwrap();
    let own = remove(&setup, &app("phones"), Some("phones")).await;
    assert!(own.unwrap().applied);
    assert!(setup.kept.all().is_empty());
}

#[tokio::test]
async fn a_gateway_with_no_chats_supports_neither() {
    let area = CompanionsArea {
        door: Arc::new(StandInDoor::default()),
        companions: Arc::new(NoConversations),
    };
    let answer = Handle::<SessionsSetCompanion>::handle(&area, &app("phones"), params()).await;
    assert_eq!(
        refused(answer),
        Some(Refused::Shared(SharedRefusal::NotSupported))
    );
}

#[test]
fn the_words_of_a_companion_are_as_long_as_the_schema_says() {
    use nessa_gateway_sessions::{MAX_AT_BYTES, MAX_STATUS_CHARS, MAX_TITLE_CHARS};
    let schema: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../protocol/product/v1.json"
    )))
    .unwrap();
    for shape in ["SessionCompanion", "SessionsSetCompanionParams"] {
        let words = &schema["$defs"][shape]["properties"];
        let limit = |word: &str, kind: &str| words[word][kind].as_u64().unwrap() as usize;
        assert_eq!(limit("title", "maxLength"), MAX_TITLE_CHARS, "{shape}");
        assert_eq!(limit("status", "maxLength"), MAX_STATUS_CHARS, "{shape}");
        assert_eq!(limit("at", "x-utf8MaxBytes"), MAX_AT_BYTES, "{shape}");
    }
}
