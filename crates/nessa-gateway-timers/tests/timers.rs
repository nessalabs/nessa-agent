use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_contract_sessions::methods::{TimersPress, TimersPressError};
use nessa_conversation::application::ConversationCaller;
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_gateway_timers::{ChatTimers, Press, ServiceTimers, TimerDoor, TimersArea};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;
use nessa_view_timers::domain::Control;
use serde_json::{json, Value};

type Told = Result<bool, Refused<TimersPressError>>;

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const VIEW: &str = "0123456789abcdef0123456789abcdef";

struct Door(Option<&'static str>);

#[async_trait]
impl TimerDoor for Door {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        _: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        assert_eq!(method, "timers.press");
        self.0.map_or_else(
            || Ok(ConversationCaller::signed_in(caller.session(), request_id)),
            Err,
        )
    }
}

#[derive(Default)]
struct Presses {
    refuses: Option<SharedRefusal>,
    taken: Mutex<Vec<(String, String, Press)>>,
}

#[async_trait]
impl ChatTimers for Presses {
    async fn press(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        press: Press,
    ) -> Result<(), Refused<TimersPressError>> {
        if let Some(refused) = self.refuses {
            return Err(Refused::Shared(refused));
        }
        let pressed = (chat.to_string(), by.action_id, press);
        self.taken.lock().unwrap().push(pressed);
        Ok(())
    }
}

fn pressing(control: &str, if_revision: u64) -> Value {
    json!({
        "sessionId": CHAT,
        "requestId": "press",
        "viewId": VIEW,
        "ifRevision": if_revision,
        "control": control,
    })
}

async fn press(door: Door, timers: Arc<dyn ChatTimers>, params: Value) -> Told {
    let area = TimersArea {
        door: Arc::new(door),
        timers,
    };
    let caller = owner(person("person", "org"));
    let params = serde_json::from_value(params).unwrap();
    let answer = Handle::<TimersPress>::handle(&area, &caller, params).await?;
    Ok(answer.applied)
}

#[tokio::test]
async fn spec_chatview_006_a_press_reaches_the_timer_as_it_was_seen() {
    let timers = Arc::new(Presses::default());
    let taken = press(Door(None), timers.clone(), pressing("pause", 3)).await;
    assert_eq!(taken, Ok(true));
    let expected = Press {
        view: VIEW.to_owned(),
        control: Control::Pause,
        seen: 3,
    };
    let expected = (CHAT.to_owned(), "press".to_owned(), expected);
    assert_eq!(*timers.taken.lock().unwrap(), [expected]);

    for params in [pressing("explode", 3), pressing("pause", 1 << 40)] {
        let refused = press(Door(None), timers.clone(), params).await;
        assert_eq!(refused, Err(Refused::Shared(SharedRefusal::InvalidRequest)));
    }
    for (code, told) in [
        (
            "session_not_found",
            Refused::Because(TimersPressError::SessionNotFound),
        ),
        ("not_allowed", Refused::Shared(SharedRefusal::NotAllowed)),
        ("a_new_code", Refused::Shared(SharedRefusal::Unavailable)),
    ] {
        let shut = press(Door(Some(code)), timers.clone(), pressing("cancel", 3)).await;
        assert_eq!(shut, Err(told));
    }
    assert_eq!(timers.taken.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn spec_chatview_006_a_refused_press_says_why() {
    for told in [
        SharedRefusal::RevisionMoved { revision: None },
        SharedRefusal::RequestReused,
    ] {
        let timers = Presses {
            refuses: Some(told),
            ..Presses::default()
        };
        let refused = press(Door(None), Arc::new(timers), pressing("undo", 1)).await;
        assert_eq!(refused, Err(Refused::Shared(told)));
    }
    let nobody = press(
        Door(None),
        Arc::new(ServiceTimers(None)),
        pressing("undo", 1),
    )
    .await;
    assert_eq!(nobody, Err(Refused::Shared(SharedRefusal::Unavailable)));
}
