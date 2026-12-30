use super::*;
use nessa_contract_machines::methods::{SecretsReplace, SecretsRevoke};

impl Desk {
    async fn replace(&self, who: &'static str, value: &str, chat: Option<&str>) -> Answer {
        let mut params = json!({ "requestId": "r4", "name": NAME, "value": value });
        if let Some(chat) = chat {
            params["sessionId"] = json!(chat);
        }
        ask::<SecretsReplace>(&self.area, &owner(person(who, "o1")), params).await
    }

    async fn revoke(&self, who: &'static str, chat: &str) -> Answer {
        let params = json!({ "requestId": "r5", "name": NAME, "sessionId": chat });
        ask::<SecretsRevoke>(&self.area, &owner(person(who, "o1")), params).await
    }

    async fn in_chat(&self, who: &'static str, chat: &str) -> Value {
        let params = json!({ "sessionId": chat });
        let listed = ask::<SecretsList>(&self.area, &owner(person(who, "o1")), params).await;
        listed.unwrap()["items"][0]["inSession"].clone()
    }

    fn audited(&self) -> Vec<SecretEvent> {
        std::mem::take(&mut *self.record.events.lock().unwrap())
    }
}

#[tokio::test]
async fn spec_chatsecret_004_a_new_value_keeps_the_name_its_place_and_its_chats() {
    for place in ["memory", "vault"] {
        let desk = desk();
        assert_eq!(
            desk.replace("ada", NEXT, None).await,
            nothing("secret_not_found")
        );
        desk.set(KEY, CHAT, place).await.unwrap();
        desk.give("ada", OTHER).await.unwrap();
        assert_eq!(
            desk.replace("bob", NEXT, None).await,
            nothing("secret_not_found")
        );
        let now = desk.replace("ada", NEXT, Some(OTHER)).await.unwrap();
        assert_eq!(now["items"].as_array().unwrap().len(), 1);
        assert_eq!(now["items"][0]["lastFour"], "2100");
        assert_eq!(now["items"][0]["keptIn"], place);
        assert_eq!(now["items"][0]["inSession"], true);
        assert_eq!(desk.takes("ada", CHAT).await.unwrap(), NEXT);
        assert_eq!(desk.takes("ada", OTHER).await.unwrap(), NEXT);
    }
}

#[tokio::test]
async fn spec_chatsecret_004_a_new_value_goes_to_the_one_that_is_listed() {
    let desk = desk();
    desk.set(KEY, CHAT, "memory").await.unwrap();
    desk.entry.turn(Some(SecretUnavailable::Locked));
    let now = desk.replace("ada", NEXT, None).await.unwrap();
    assert_eq!(now["items"][0]["lastFour"], "2100");
    assert_eq!(now["items"][0]["inSession"], Value::Null);
    assert_eq!(now["vaultLocked"], true);
    assert_eq!(desk.takes("ada", CHAT).await.unwrap(), NEXT);
}

#[tokio::test]
async fn spec_chatsecret_004_a_chat_sees_and_changes_the_one_it_uses() {
    let desk = desk();
    desk.set(KEY, CHAT, "vault").await.unwrap();
    desk.entry.turn(Some(SecretUnavailable::Locked));
    desk.set(NEXT, OTHER, "memory").await.unwrap();
    desk.entry.turn(None);
    let third = "a-third-made-up-key-9999";
    let now = desk.replace("ada", third, Some(CHAT)).await.unwrap();
    let change = desk.audited().pop().unwrap();
    assert_eq!(
        (change.act, change.chat),
        (SecretAct::Replace, Some(CHAT.into()))
    );
    assert_eq!(change.keep_in, Some(KeptIn::Vault));
    assert_eq!(now["items"].as_array().unwrap().len(), 1);
    assert_eq!(now["items"][0]["lastFour"], "9999");
    assert_eq!(now["items"][0]["keptIn"], "vault");
    assert_eq!(desk.takes("ada", CHAT).await.unwrap(), third);
    assert_eq!(desk.takes("ada", OTHER).await.unwrap(), NEXT);
}

#[tokio::test]
async fn spec_chatsecret_004_taken_back_from_one_chat_and_kept_for_the_others() {
    for place in ["memory", "vault"] {
        let desk = desk();
        assert_eq!(desk.revoke("ada", CHAT).await, nothing("secret_not_found"));
        desk.set(KEY, CHAT, place).await.unwrap();
        desk.give("ada", OTHER).await.unwrap();
        assert_eq!(desk.revoke("bob", CHAT).await, nothing("secret_not_found"));
        assert_eq!(desk.in_chat("ada", CHAT).await, true);
        let now = desk.revoke("ada", CHAT).await.unwrap();
        assert_eq!(now["items"][0]["inSession"], false);
        assert_eq!(desk.in_chat("ada", CHAT).await, false);
        assert_eq!(desk.in_chat("ada", OTHER).await, true);
        assert_eq!(desk.takes("ada", CHAT).await, Err(SecretError::NotAllowed));
        assert_eq!(desk.takes("ada", OTHER).await.unwrap(), KEY);
        desk.revoke("ada", CHAT).await.unwrap();
        desk.give("ada", CHAT).await.unwrap();
        assert_eq!(desk.takes("ada", CHAT).await.unwrap(), KEY);
    }
}

#[tokio::test]
async fn spec_chatsecret_004_a_locked_vault_is_said_when_only_it_can_have_the_key() {
    let desk = desk();
    desk.set(KEY, CHAT, "vault").await.unwrap();
    desk.entry.turn(Some(SecretUnavailable::Locked));
    let locked = nothing("vault_locked");
    assert_eq!(desk.revoke("ada", CHAT).await, locked);
    assert_eq!(desk.replace("ada", NEXT, None).await, locked);
    desk.set(KEY, CHAT, "memory").await.unwrap();
    let now = desk.revoke("ada", CHAT).await.unwrap();
    assert_eq!(now["items"][0]["inSession"], false);
    assert_eq!(now["vaultLocked"], true);
}

#[tokio::test]
async fn spec_chatsecret_004_both_are_on_record_without_the_key() {
    let desk = desk();
    desk.set(KEY, CHAT, "vault").await.unwrap();
    desk.record.took();
    desk.replace("ada", NEXT, None).await.unwrap();
    desk.revoke("ada", CHAT).await.unwrap();
    let events = desk.audited();
    let told: Vec<_> = events.iter().map(|e| (e.act, e.progress)).collect();
    let (asked, done) = (Progress::Asked, Progress::Done);
    assert_eq!(
        told,
        [
            (SecretAct::Replace, asked),
            (SecretAct::Replace, done),
            (SecretAct::Revoke, asked),
            (SecretAct::Revoke, done),
        ]
    );
    assert!(events[2..]
        .iter()
        .all(|e| e.chat.as_deref() == Some(CHAT) && e.request == "r5"));
    let words = format!("{events:?}");
    assert!(!words.contains(KEY) && !words.contains(NEXT));
}

#[tokio::test]
async fn spec_chatsecret_004_neither_happens_without_a_record() {
    for place in ["memory", "vault"] {
        let desk = desk();
        desk.set(KEY, CHAT, place).await.unwrap();
        desk.record.keeps_only(0);
        let refused = nothing("audit_unavailable");
        assert_eq!(desk.replace("ada", NEXT, None).await, refused);
        assert_eq!(desk.revoke("ada", CHAT).await, refused);
        desk.record.keeps_only(1);
        assert_eq!(desk.takes("ada", CHAT).await.unwrap(), KEY);
        desk.record.keeps_only(1);
        assert_eq!(desk.revoke("ada", CHAT).await, unknown("audit_unavailable"));
    }
}
