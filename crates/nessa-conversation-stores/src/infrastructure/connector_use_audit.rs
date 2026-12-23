//! Immutable, acknowledged `connector.use` decisions, one record a decision.
//! Durability is `write_once`'s: synced file, then synced directory, before
//! the decision is answered.
use super::mode_audit::write_once;
use crate::application::{
    ConnectorUseAudit, ConnectorUseAuditRecord, ConversationError, ConversationFuture,
};
use nessa_auth::application::ports::Clock;
use nessa_local_storage::create_directory;
use serde_json::json;
use std::{path::PathBuf, sync::Arc};

pub struct DurableConnectorUseAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableConnectorUseAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}

impl ConnectorUseAudit for DurableConnectorUseAudit {
    fn record(&self, record: ConnectorUseAuditRecord) -> ConversationFuture<'_, ()> {
        let id = format!("connector-use-{}", uuid::Uuid::new_v4());
        let value = json!({
            "recordId": id, "kind": "connector_use_decision",
            "conversationId": record.conversation.to_string(),
            "organizationId": record.organization,
            "connectorId": record.connector,
            "host": record.host,
            "method": record.method,
            "executionId": record.execution,
            "initiator": { "principalId": record.principal, "ownerInitiated": record.owner_initiated },
            "decision": { "allowed": record.allowed, "policies": record.policies, "reason": record.reason },
            "observedAtMs": self.clock.unix_milliseconds(),
        });
        Box::pin(write_once(self.directory.clone(), id, value))
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
mod tests {
    use super::*;
    use nessa_protocol::conversation::domain::ConversationId;

    struct ClockAt(u64);
    impl Clock for ClockAt {
        fn unix_milliseconds(&self) -> u64 {
            self.0
        }
    }

    #[tokio::test]
    async fn connector_use_decisions_keep_turn_connector_and_answer() {
        let root = tempfile::tempdir().unwrap();
        let audit =
            DurableConnectorUseAudit::new(root.path().join("audit"), Arc::new(ClockAt(7))).unwrap();
        audit
            .record(ConnectorUseAuditRecord {
                conversation: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
                organization: "org".into(),
                connector: "cn_abcdefghij".into(),
                host: None,
                method: "tools/call".into(),
                execution: Some("execution".into()),
                principal: Some("member".into()),
                owner_initiated: false,
                allowed: false,
                policies: vec!["team_chat.no_person_connector".into()],
                reason: Some("forbidden".into()),
            })
            .await
            .unwrap();
        let files: Vec<_> = std::fs::read_dir(root.path().join("audit"))
            .unwrap()
            .map(|file| file.unwrap().path())
            .collect();
        assert_eq!(files.len(), 1);
        let stored: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&files[0]).unwrap()).unwrap();
        assert_eq!(stored["connectorId"], "cn_abcdefghij");
        assert_eq!(stored["method"], "tools/call");
        assert_eq!(stored["executionId"], "execution");
        assert_eq!(stored["initiator"]["principalId"], "member");
        assert_eq!(stored["decision"]["allowed"], false);
        assert_eq!(
            stored["decision"]["policies"][0],
            "team_chat.no_person_connector"
        );
        assert_eq!(stored["observedAtMs"], 7);
    }
}
