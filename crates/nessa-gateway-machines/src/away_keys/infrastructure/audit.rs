use std::{io::Write, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde_json::json;
use uuid::Uuid;

use crate::away_keys::application::{Before, KeyAction, KeyAudit, KeyCause, KeyEvent};

#[derive(Clone)]
pub struct DurableKeyAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableKeyAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }

    fn keep(&self, event: &KeyEvent) -> std::io::Result<()> {
        let at = self.clock.unix_milliseconds();
        let id = format!("away-key-{at:013}-{}", Uuid::new_v4());
        let (action, fact, failure) = acted(event.action);
        let (saved_before, saved_by) = match &event.before {
            None => (None, None),
            Some(Before::Nothing) => (Some("nothing"), None),
            Some(Before::SavedBy(who)) => (Some("a_key"), Some(who)),
            Some(Before::Unreadable) => (Some("unreadable"), None),
        };
        let cause = match event.cause {
            KeyCause::Asked => "caller_requested",
            KeyCause::ThreadPlaced => "thread_placed",
            KeyCause::MessageStarted => "message_started",
        };
        let initiator = match &event.thread {
            Some(thread) => json!({ "kind": "thread", "threadId": thread, "threadOf": event.by }),
            None => json!({ "kind": "principal", "principalId": event.by }),
        };
        let value = json!({
            "recordId": id,
            "requestId": event.request,
            "observedAtMs": at,
            "kind": "away_key",
            "agent": event.agent,
            "action": action,
            "failure": failure,
            "savedBefore": saved_before,
            "savedBeforeBy": saved_by,
            "machineId": event.machine,
            "cause": cause,
            "policies": event.policies,
            "initiator": initiator,
        });
        create_directory(&self.directory)?;
        let mut file = PrivateTempFile::new_in(&self.directory)?;
        serde_json::to_writer(file.as_file_mut(), &value)?;
        file.as_file_mut().write_all(b"\n")?;
        file.as_file().sync_all()?;
        file.publish(&self.directory.join(format!("{id}.json")))?;
        sync_directory(&self.directory)?;
        let fact = Fact::new(fact);
        Run::here().raise(match failure {
            Some(failure) => fact.word("failure", failure),
            None => fact,
        });
        Ok(())
    }
}

const fn acted(action: KeyAction) -> (&'static str, &'static str, Option<&'static str>) {
    match action {
        KeyAction::SaveAsked => ("save_asked", "machines.away_key_save_requested", None),
        KeyAction::Saved => ("saved", "machines.away_key_saved", None),
        KeyAction::SaveFailed(why) => ("save_failed", "machines.away_key_save_failed", Some(why)),
        KeyAction::ForgetAsked => ("forget_asked", "machines.away_key_forget_requested", None),
        KeyAction::Forgotten => ("forgotten", "machines.away_key_forgotten", None),
        KeyAction::ForgetFailed(why) => (
            "forget_failed",
            "machines.away_key_forget_failed",
            Some(why),
        ),
        KeyAction::LendAsked => ("lend_asked", "machines.away_key_lend_requested", None),
        KeyAction::LendFailed(why) => ("lend_failed", "machines.away_key_lend_failed", Some(why)),
        KeyAction::Lent => ("lent", "machines.away_key_lent", None),
        KeyAction::NotLent(why) => ("not_lent", "machines.away_key_not_lent", Some(why)),
        KeyAction::Borrowed => ("borrowed", "machines.away_key_borrowed", None),
        KeyAction::NotBorrowed(why) => {
            ("not_borrowed", "machines.away_key_not_borrowed", Some(why))
        }
    }
}

#[async_trait]
impl KeyAudit for DurableKeyAudit {
    async fn record(&self, event: KeyEvent) -> Result<(), String> {
        let audit = self.clone();
        nessa_telemetry::blocking(move || audit.keep(&event))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())
    }
}
