use super::*;
use nessa_auth_pairing::application::pairing::{OwnerPhonePurpose, OwnerPhonePurposeSource};

struct BreaksOnce(AtomicBool);

impl OwnerPhonePurposeSource for BreaksOnce {
    fn owner_phone_purpose<'a>(
        &'a self,
        _: &'a AuthenticatedSession,
        _: &'a dyn Clock,
    ) -> PortFuture<'a, Option<OwnerPhonePurpose>> {
        Box::pin(async {
            assert!(self.0.swap(true, Ordering::SeqCst), "the purpose store broke");
            Ok(None)
        })
    }
}

#[tokio::test]
async fn spec_connwork_012_a_request_that_breaks_is_answered_and_the_connection_goes_on() {
    for (method, params, applied) in [
        ("connection.get", json!({}), "no"),
        ("sessions.getCatalogHead", json!({}), "no"),
        ("groups.rename", json!({}), "no"),
    ] {
        let (mut state, _) = fixture(MembershipRole::Member);
        state.owner_phone.purpose = Arc::new(BreaksOnce(AtomicBool::new(false)));
        let session = authenticate(&state).await;
        let (socket, mut peer) = test_socket(None);
        let serving = tokio::spawn(run_authenticated(socket, state, session));
        let mut ask = async |id: &str, method: &str, params: &Value| -> Value {
            let frame = json!({"type": "req", "id": id, "method": method, "params": params});
            let asked = Ok(Message::Text(frame.to_string().into()));
            peer.input.send(asked).unwrap();
            let said = timeout(Duration::from_secs(2), peer.message()).await;
            let Message::Text(text) = said.expect("an answer in time") else {
                panic!("{method}: the connection ended")
            };
            serde_json::from_str(&text).unwrap()
        };

        let broken = ask("broken", method, &params).await;
        assert_eq!(broken["id"], "broken");
        assert_eq!(broken["error"]["code"], "internal_error", "{broken}");
        assert_eq!(broken["error"]["applied"], applied, "{broken}");

        let next = ask("next", "connection.get", &json!({})).await;
        assert_eq!(next["id"], "next");
        assert_eq!(next["ok"], true, "{next}");
        drop(peer);
        timeout(Duration::from_secs(2), serving).await.unwrap().unwrap();
    }
}

#[test]
fn spec_connwork_012_a_change_that_breaks_may_have_taken_effect() {
    let (state, _) = fixture(MembershipRole::Member);
    for (method, applied) in [("groups.rename", "unknown"), ("groups.list", "no")] {
        let slots = Arc::new(Semaphore::new(1));
        let asked = Asked {
            frame: RequestFrame {
                kind: "req".to_owned(),
                id: "broken".to_owned(),
                method: method.to_owned(),
                params: json!({}),
            },
            class: ResponseClass::Ordinary,
            slot: Arc::new(Arc::clone(&slots).try_acquire_owned().unwrap()),
        };
        let (answer, ..) = asked.broke(&state.runs);
        let WireResponse::Ordinary(message) = answer else {
            panic!("an ordinary answer")
        };
        let OutgoingMessage::Response(frame) = *message else {
            panic!("a response")
        };
        let said = serde_json::to_value(frame.error.unwrap()).unwrap();
        assert_eq!(said["applied"], applied, "{method}");
        assert_eq!(slots.available_permits(), 1);
    }
}
