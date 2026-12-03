//! The agent's plan as stored: its turn, its sequence and its steps as the
//! JSON text the host accepted, read back through the same value rules that
//! built it.
//!
//! ```text
//! PlanRecord ──encode──▶ WirePlan ──decode──▶ PlanRecord
//! ```
//!
//! One shape serves the semantic stream and the checkpoint. A checkpoint
//! without a plan writes none.
use super::tools::corrupt;
use crate::application::agent_execution::sessions::{PlanRecord, PlanSteps, StorageError};
use crate::domain::agent_execution::executions::ExecutionId;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WirePlan {
    turn: String,
    sequence: u64,
    steps: String,
}

impl From<&PlanRecord> for WirePlan {
    fn from(value: &PlanRecord) -> Self {
        Self {
            turn: value.turn.as_str().to_owned(),
            sequence: value.sequence,
            steps: value.steps.as_str().to_owned(),
        }
    }
}

impl WirePlan {
    pub(super) fn decode(self) -> Result<PlanRecord, StorageError> {
        if self.sequence == 0 {
            return Err(corrupt("plan sequence"));
        }
        Ok(PlanRecord {
            turn: ExecutionId::new(self.turn).map_err(|_| corrupt("plan turn"))?,
            sequence: self.sequence,
            steps: PlanSteps::new(self.steps).map_err(|_| corrupt("plan steps"))?,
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

    fn plan(turn: &str, sequence: u64) -> PlanRecord {
        PlanRecord {
            turn: ExecutionId::new(turn).unwrap(),
            sequence,
            steps: PlanSteps::new(r#"[{"text":"a","status":"done"}]"#).unwrap(),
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
            "changes": [{ "Plan": wire }]
        })
        .to_string()
    }

    #[test]
    fn a_plan_round_trips_through_the_semantic_stream() {
        let record = plan("input-0", 3);
        let encoded = encode_batch(&[SessionChange::Plan(record.clone())]).unwrap();
        let decoded = decode_batch(&encoded, &ProviderContext::Absent).unwrap();
        assert_eq!(decoded, vec![SessionChange::Plan(record)]);
    }

    #[test]
    fn a_checkpoint_keeps_its_plan_and_writes_none_without_one() {
        let mut snapshot = history_fixture(2);
        let text = checkpoint(&snapshot);
        assert!(!text.contains("plan"));
        assert_eq!(decode(&text).unwrap().plan, None);
        snapshot.plan = Some(plan("input-1", 2));
        assert_eq!(decode(&checkpoint(&snapshot)).unwrap(), snapshot);
        snapshot.plan = Some(plan("input-9", 1));
        assert!(matches!(
            decode(&checkpoint(&snapshot)),
            Err(StorageError::Corrupt(_))
        ));
    }

    #[test]
    fn a_stored_plan_its_rules_refuse_is_corrupt() {
        let wire = serde_json::to_value(WirePlan::from(&plan("input-0", 1))).unwrap();
        for (key, value) in [
            ("turn", serde_json::json!("")),
            ("sequence", serde_json::json!(0)),
            ("steps", serde_json::json!("{}")),
            ("steps", serde_json::json!("not json")),
            (
                "steps",
                serde_json::json!(format!("[\"{}\"]", "x".repeat(PlanSteps::MAX_BYTES))),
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
