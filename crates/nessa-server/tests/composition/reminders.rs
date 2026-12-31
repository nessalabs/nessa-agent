use super::*;
use nessa_auth_ports::domain::PrincipalId;
use nessa_gateway_frame::testing::{admitted, owner as as_owner, person};
use nessa_types::app_identity::ExtensionAppId;

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";

#[tokio::test]
async fn spec_reminders_003_only_the_persons_own_message_clears() {
    let folder = tempfile::tempdir().unwrap();
    let private = folder.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let reminders = compose(&private).unwrap();
    let kept = KeptReminders(reminders.clone());
    let chat = ConversationId::new(CHAT).unwrap();
    let dana = as_owner(person("dana", "acme"));
    assert_eq!(kept.came(&dana).await, None);
    let set = |request: &str| By {
        who: "dana".into(),
        request: request.into(),
        cause: Cause::Asked,
    };
    let ask = Ask::Set { until_ms: None };
    let whose = owner(&dana);
    let done = reminders.change(&whose, CHAT, &set("1"), ask).await;
    done.unwrap();
    let app = AdmittedAs::App {
        app: ExtensionAppId::new("notes").unwrap(),
        person: PrincipalId::new("dana").unwrap(),
        project: None,
    };
    let app = admitted(person("dana", "acme"), app);
    assert_eq!(kept.came(&app).await, None);
    let came = kept.came(&dana).await.unwrap();
    assert_eq!(came, CameAt(1));
    kept.answered(&dana, &chat, "m", came).await;
    assert!(reminders.read(&whose).await.unwrap().reminders.is_empty());
    let done = reminders.change(&whose, CHAT, &set("2"), ask).await;
    done.unwrap();
    kept.deleted(&dana, &chat, "d").await;
    assert!(reminders.read(&whose).await.unwrap().reminders.is_empty());
}
