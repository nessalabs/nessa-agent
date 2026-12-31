use super::*;
use nessa_auth::domain::{OrganizationId, Owner, PrincipalId};
use nessa_conversation::application::{ConversationDeletionCause, ConversationOwnershipState};
use nessa_conversation::domain::ProviderSessionErasure;
use nessa_gateway_frame::testing::{admitted, owner as as_owner, person};
use nessa_gateway_frame::AdmittedAs;
use nessa_reminders::{Decides, Kept, Owner as Whose, ReminderStore, StoreProblem};
use nessa_types::app_identity::ExtensionAppId;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::watch;

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";

#[tokio::test]
async fn spec_reminders_003_only_the_persons_own_message_clears() {
    let folder = tempfile::tempdir().unwrap();
    let private = folder.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let reminders = compose(&private).unwrap();
    let kept = set_aside(Some(reminders.clone()));
    let chat = ConversationId::new(CHAT).unwrap();
    let dana = as_owner(person("dana", "acme"));
    assert_eq!(kept.came(&dana).await, None);
    let set = |request: &str| By {
        who: "dana".into(),
        request: request.into(),
        cause: Cause::Asked,
    };
    let ask = Ask::Set { until_ms: None };
    let whose = whose_reminders(&reminders, &dana).unwrap();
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
}

#[tokio::test]
async fn spec_reminders_003_every_deletion_clears_the_reminders_of_its_chat() {
    let folder = tempfile::tempdir().unwrap();
    let private = folder.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let reminders = compose(&private).unwrap();
    let clock = Arc::new(crate::composition::local_auth::SystemClock);
    let audit = deletions(&private, clock, Some(reminders.clone())).unwrap();
    let people = ["dana", "alex"].map(|who| as_owner(person(who, "acme")));
    let people = people.map(|who| whose_reminders(&reminders, &who).unwrap());
    for whose in &people {
        let by = By {
            who: whose.person.clone(),
            request: "1".into(),
            cause: Cause::Asked,
        };
        let ask = Ask::Set { until_ms: None };
        reminders.change(whose, CHAT, &by, ask).await.unwrap();
    }
    audit.record(deleted_by_dana()).await.unwrap();
    for whose in &people {
        assert!(reminders.read(whose).await.unwrap().reminders.is_empty());
    }
}

fn deleted_by_dana() -> ConversationDeletionAuditRecord {
    let dana = PrincipalId::new("dana").unwrap();
    ConversationDeletionAuditRecord {
        conversation_id: ConversationId::new(CHAT).unwrap(),
        owner: Owner::person(OrganizationId::new("acme").unwrap(), dana.clone()),
        before: ConversationOwnershipState::Owned,
        after: ConversationOwnershipState::Deleted,
        cause: ConversationDeletionCause::CallerRequested,
        initiator_principal_id: dana,
        initiator_surface_id: "window".into(),
        correlation_id: "d".into(),
        provider_session_id: None,
        provider_erasure: ProviderSessionErasure::Deleted,
        requested_at_ms: 1,
    }
}

struct FailsOnce {
    store: SqlReminders,
    failed: AtomicBool,
}

#[async_trait]
impl ReminderStore for FailsOnce {
    fn changes(&self) -> watch::Receiver<u64> {
        self.store.changes()
    }

    async fn read(&self, owner: &Whose) -> Result<Kept, StoreProblem> {
        self.store.read(owner).await
    }

    async fn whose(&self, chat: &str) -> Result<Vec<Whose>, StoreProblem> {
        if !self.failed.swap(true, Ordering::SeqCst) {
            return Err(StoreProblem("unavailable".into()));
        }
        self.store.whose(chat).await
    }

    async fn change(
        &self,
        owner: &Whose,
        chat: &str,
        by: &By,
        decides: Decides,
    ) -> Result<u64, ChangeProblem> {
        self.store.change(owner, chat, by, decides).await
    }
}

#[tokio::test]
async fn spec_reminders_003_a_deletion_that_could_not_clear_is_tried_again() {
    let folder = tempfile::tempdir().unwrap();
    let private = folder.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = FailsOnce {
        store: SqlReminders::open(&private.join("reminders.sqlite3")).unwrap(),
        failed: AtomicBool::new(false),
    };
    let policy = Arc::new(CedarReminderPolicy::new().unwrap());
    let reminders = PeoplesReminders::new(Arc::new(store), policy);
    let clock = Arc::new(crate::composition::local_auth::SystemClock);
    let audit = deletions(&private, clock, Some(reminders.clone())).unwrap();
    let whose = whose_reminders(&reminders, &as_owner(person("dana", "acme"))).unwrap();
    let by = By {
        who: "dana".into(),
        request: "1".into(),
        cause: Cause::Asked,
    };
    let ask = Ask::Set { until_ms: None };
    reminders.change(&whose, CHAT, &by, ask).await.unwrap();
    assert!(audit.record(deleted_by_dana()).await.is_err());
    assert_eq!(reminders.read(&whose).await.unwrap().reminders.len(), 1);
    audit.record(deleted_by_dana()).await.unwrap();
    assert!(reminders.read(&whose).await.unwrap().reminders.is_empty());
}
