use std::{io::Write, path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use nessa_telemetry::{Fact, Run};
use serde_json::json;
use uuid::Uuid;

use crate::named_secrets::application::{
    KeptIn, Progress, SecretAct, SecretAudit, SecretCause, SecretEvent,
};

#[derive(Clone)]
pub struct DurableSecretAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableSecretAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }

    fn keep(&self, event: &SecretEvent) -> std::io::Result<()> {
        let at = self.clock.unix_milliseconds();
        let id = format!("named-secret-{at:013}-{}", Uuid::new_v4());
        let (act, asked, done, failed) = match event.act {
            SecretAct::Keep => (
                "keep",
                "machines.named_secret_keep_requested",
                "machines.named_secret_kept",
                "machines.named_secret_keep_failed",
            ),
            SecretAct::Give => (
                "give",
                "machines.named_secret_give_requested",
                "machines.named_secret_given",
                "machines.named_secret_give_failed",
            ),
            SecretAct::Replace => (
                "replace",
                "machines.named_secret_replace_requested",
                "machines.named_secret_replaced",
                "machines.named_secret_replace_failed",
            ),
            SecretAct::Revoke => (
                "revoke",
                "machines.named_secret_revoke_requested",
                "machines.named_secret_revoked",
                "machines.named_secret_revoke_failed",
            ),
            SecretAct::Delete => (
                "delete",
                "machines.named_secret_delete_requested",
                "machines.named_secret_deleted",
                "machines.named_secret_delete_failed",
            ),
            SecretAct::Use => (
                "use",
                "machines.named_secret_use_requested",
                "machines.named_secret_used",
                "machines.named_secret_use_failed",
            ),
            SecretAct::End => {
                let ended = "machines.named_secret_ended";
                ("end", ended, ended, ended)
            }
        };
        let (progress, fact, failure) = match event.progress {
            Progress::Asked => ("asked", asked, None),
            Progress::Done => ("done", done, None),
            Progress::Failed(why) => ("failed", failed, Some(why)),
        };
        let before = event.before.as_ref();
        let before = before.map(|places| places.iter().map(|one| one.word()).collect::<Vec<_>>());
        let (cause, initiator) = match event.cause {
            SecretCause::PersonAsked => (
                "caller_requested",
                json!({ "kind": "principal", "principalId": event.by }),
            ),
            SecretCause::TimeWasUp => (
                "time_was_up",
                json!({ "kind": "system", "keyOf": event.by }),
            ),
            SecretCause::AgentCalledTool => (
                "agent_tool_called",
                json!({ "kind": "agent", "sessionId": event.chat, "turnOf": event.by }),
            ),
        };
        let value = json!({
            "recordId": id,
            "requestId": event.request,
            "observedAtMs": at,
            "kind": "named_secret",
            "name": event.name.as_str(),
            "action": act,
            "progress": progress,
            "failure": failure,
            "keptBefore": before,
            "keepIn": event.keep_in.map(KeptIn::word),
            "sessionId": event.chat,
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

#[async_trait]
impl SecretAudit for DurableSecretAudit {
    async fn record(&self, event: SecretEvent) -> Result<(), String> {
        let audit = self.clone();
        nessa_telemetry::blocking(move || audit.keep(&event))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())
    }
}
