use std::sync::Arc;

use nessa_auth::domain::CredentialId;
use nessa_contract_sessions::methods::{ConversationWebhookCursor, ConversationWebhookReset};
use nessa_gateway_frame::testing::{ask, owner, person, Happened};
use nessa_gateway_sessions::stand_ins::{PlaceAsked, StandInPlaces};
use nessa_gateway_sessions::{Followed, NotPlaced, Shut, WebhookPlacesArea};
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};
use uuid::Uuid;

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const REQUEST: &str = "6ba7b811-9dad-41d1-80b4-00c04fd430c8";

fn area(places: StandInPlaces) -> (WebhookPlacesArea, Arc<StandInPlaces>) {
    let places = Arc::new(places);
    let area = WebhookPlacesArea {
        places: places.clone(),
    };
    (area, places)
}

fn followed() -> Followed {
    Followed {
        webhook: CredentialId::new("webhook").unwrap(),
        chat: ConversationId::new(CHAT).unwrap(),
    }
}

fn with(more: Value) -> Value {
    let mut params = json!({ "conversationId": CHAT, "credentialId": "webhook" });
    let given = params.as_object_mut().unwrap();
    given.extend(more.as_object().unwrap().clone());
    params
}

#[tokio::test]
async fn spec_sessarea_095_the_newest_is_looked_up_only_when_asked_for() {
    for (asks, with_newest) in [
        (json!({}), false),
        (json!({ "includeSourceHead": false }), false),
        (json!({ "includeSourceHead": true }), true),
    ] {
        let (area, places) = area(StandInPlaces::default());
        let me = owner(person("person", "org"));
        let place = ask::<ConversationWebhookCursor>(&area, &me, with(asks)).await;
        let place = place.unwrap();
        assert_eq!(place["position"], json!("3"));
        assert_eq!(place.get("observedSourceHead").is_some(), with_newest);
        assert_eq!(places.asked(), [PlaceAsked::Place(followed(), with_newest)]);
    }
}

#[tokio::test]
async fn spec_sessarea_095_starting_over_keeps_the_request_it_answers() {
    let (area, places) = area(StandInPlaces::default());
    let me = owner(person("person", "org"));
    let params = with(json!({ "requestId": REQUEST }));
    let done = ask::<ConversationWebhookReset>(&area, &me, params).await;
    let done = done.unwrap();
    assert_eq!(
        (&done["requestId"], &done["position"]),
        (&json!(REQUEST), &json!("0"))
    );
    let request = Uuid::parse_str(REQUEST).unwrap();
    assert_eq!(places.asked(), [PlaceAsked::StartOver(followed(), request)]);
}

#[tokio::test]
async fn spec_sessarea_095_a_malformed_request_reaches_nothing() {
    let (area, places) = area(StandInPlaces::default());
    let me = owner(person("person", "org"));
    let invalid = Err((Happened::Nothing, "invalid_request", None));
    for bad in [
        json!({ "conversationId": "no id" }),
        json!({ "credentialId": "" }),
    ] {
        let place = ask::<ConversationWebhookCursor>(&area, &me, with(bad.clone())).await;
        assert_eq!(place, invalid, "{bad}");
        let mut reset = with(bad);
        reset["requestId"] = json!(REQUEST);
        let reset = ask::<ConversationWebhookReset>(&area, &me, reset).await;
        assert_eq!(reset, invalid);
    }
    for request in ["request".to_owned(), REQUEST.to_uppercase()] {
        let reset = with(json!({ "requestId": request }));
        let reset = ask::<ConversationWebhookReset>(&area, &me, reset).await;
        assert_eq!(reset, invalid);
    }
    assert_eq!(places.asked(), []);
}

#[tokio::test]
async fn spec_sessarea_095_a_refusal_says_whether_the_place_may_have_moved() {
    for (why, code) in [
        (Shut::NotAllowed, "forbidden"),
        (Shut::NotSignedIn, "unauthorized"),
        (Shut::Unavailable, "temporarily_unavailable"),
        (
            Shut::Because("conversation_not_found"),
            "conversation_not_found",
        ),
        (
            Shut::Because("conversations_not_configured"),
            "conversations_not_configured",
        ),
        (Shut::Because("invalid_request"), "invalid_request"),
    ] {
        for applied in [Applied::No, Applied::Unknown] {
            let happened = || match applied {
                Applied::No => Happened::Nothing,
                Applied::Unknown => Happened::Unknown,
            };
            let (area, _) = area(StandInPlaces::refusing(NotPlaced { why, applied }));
            let me = owner(person("person", "org"));
            let params = with(json!({ "requestId": REQUEST }));
            let reset = ask::<ConversationWebhookReset>(&area, &me, params).await;
            assert_eq!(reset, Err((happened(), code, None)));
            let place = ask::<ConversationWebhookCursor>(&area, &me, with(json!({}))).await;
            assert_eq!(place, Err((happened(), code, None)));
        }
    }
}
