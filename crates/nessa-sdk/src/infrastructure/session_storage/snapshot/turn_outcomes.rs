//! A turn's outcome as stored: its turn and the host's encoding in base64,
//! read back through the same value rules that built it.
//!
//! ```text
//! TurnOutcomeRecord ──encode──▶ WireTurnOutcome ──decode──▶ TurnOutcomeRecord
//! ```
use super::tools::corrupt;
use crate::application::agent_execution::sessions::{
    HostTurnOutcome, StorageError, TurnOutcomeRecord,
};
use crate::domain::agent_execution::executions::ExecutionId;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WireTurnOutcome {
    turn: String,
    outcome: String,
}

impl From<&TurnOutcomeRecord> for WireTurnOutcome {
    fn from(value: &TurnOutcomeRecord) -> Self {
        Self {
            turn: value.turn.as_str().to_owned(),
            outcome: STANDARD.encode(value.outcome.as_bytes()),
        }
    }
}

impl WireTurnOutcome {
    pub(super) fn decode(self) -> Result<TurnOutcomeRecord, StorageError> {
        Ok(TurnOutcomeRecord {
            turn: ExecutionId::new(self.turn).map_err(|_| corrupt("turn outcome turn"))?,
            outcome: STANDARD
                .decode(self.outcome)
                .ok()
                .and_then(HostTurnOutcome::new)
                .ok_or_else(|| corrupt("turn outcome"))?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::agent_execution::sessions::{
        ProviderContext, SessionChange, SessionSnapshot,
    };
    use crate::infrastructure::session_storage::snapshot::{
        checkpoint::{history_fixture, Snapshot, SnapshotRef},
        decode::preflight_checkpoint,
        semantic::{decode_batch, encode_batch},
    };

    fn outcome(turn: &str, bytes: &[u8]) -> TurnOutcomeRecord {
        TurnOutcomeRecord {
            turn: ExecutionId::new(turn).unwrap(),
            outcome: HostTurnOutcome::new(bytes.to_vec()).unwrap(),
        }
    }
    fn checkpoint(snapshot: &SessionSnapshot) -> String {
        serde_json::to_string(&SnapshotRef(snapshot)).unwrap()
    }
    fn decode(text: &str) -> Result<SessionSnapshot, StorageError> {
        preflight_checkpoint(
            format!(
                r#"{{"schemaVersion":{},"snapshot":{text}}}"#,
                StorageError::SCHEMA_VERSION,
            )
            .as_bytes(),
        )?;
        serde_json::from_str::<Snapshot>(text)
            .map_err(corrupt)?
            .decode()
    }
    fn batch(wire: serde_json::Value) -> String {
        serde_json::json!({
            "schemaVersion": StorageError::SCHEMA_VERSION,
            "changes": [{ "TurnOutcome": wire }]
        })
        .to_string()
    }

    #[test]
    fn a_turn_outcome_round_trips_through_the_semantic_stream() {
        let record = outcome("input-0", br#"{"budgetExhausted":{}}"#);
        let encoded = encode_batch(&[SessionChange::TurnOutcome(record.clone())]).unwrap();
        let decoded = decode_batch(&encoded, &ProviderContext::Absent).unwrap();
        assert_eq!(decoded, vec![SessionChange::TurnOutcome(record)]);
    }

    #[test]
    fn a_checkpoint_keeps_its_turn_outcomes_and_writes_none_without_them() {
        let mut snapshot = history_fixture(2);
        let text = checkpoint(&snapshot);
        assert!(!text.contains("turn_outcomes"));
        assert!(decode(&text).unwrap().turn_outcomes.is_empty());
        snapshot.turn_outcomes = vec![outcome("input-1", &[0xff; HostTurnOutcome::MAX_BYTES])];
        assert_eq!(decode(&checkpoint(&snapshot)).unwrap(), snapshot);
        snapshot.turn_outcomes.push(outcome("input-1", b"again"));
        assert!(matches!(
            decode(&checkpoint(&snapshot)),
            Err(StorageError::Corrupt(_))
        ));
        snapshot.turn_outcomes = vec![outcome("input-9", b"x")];
        assert!(matches!(
            decode(&checkpoint(&snapshot)),
            Err(StorageError::Corrupt(_))
        ));
    }

    #[test]
    fn a_stored_outcome_its_rules_refuse_is_corrupt() {
        let wire = serde_json::to_value(WireTurnOutcome::from(&outcome("input-0", b"x"))).unwrap();
        for (key, value) in [
            ("turn", serde_json::json!("")),
            ("outcome", serde_json::json!("")),
            ("outcome", serde_json::json!("not base64!")),
            (
                "outcome",
                serde_json::json!(STANDARD.encode([0u8; HostTurnOutcome::MAX_BYTES + 1])),
            ),
            ("extra", serde_json::json!(1)),
        ] {
            let mut changed = wire.clone();
            changed[key] = value;
            assert!(
                decode_batch(batch(changed).as_bytes(), &ProviderContext::Absent).is_err(),
                "{key}"
            );
        }
    }
}
