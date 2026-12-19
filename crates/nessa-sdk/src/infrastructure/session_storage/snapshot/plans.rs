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
        snapshot.earlier_plans = vec![plan("input-0", 1)];
        assert!(checkpoint(&snapshot).contains("earlier_plans"));
        assert_eq!(decode(&checkpoint(&snapshot)).unwrap(), snapshot);
        snapshot.earlier_plans.clear();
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

    #[test]
    fn an_earlier_plan_past_its_bounds_is_refused_before_it_is_built() {
        let mut snapshot = history_fixture(2);
        snapshot.plan = Some(plan("input-1", 2));
        snapshot.earlier_plans = vec![plan("input-0", 1)];
        let text = checkpoint(&snapshot);
        let mut wire: serde_json::Value = serde_json::from_str(&text).unwrap();
        let preflight = |wire: &serde_json::Value| {
            preflight_checkpoint(
                serde_json::json!({
                    "schemaVersion": StorageError::SCHEMA_VERSION,
                    "snapshot": wire,
                })
                .to_string()
                .as_bytes(),
            )
        };
        assert!(preflight(&wire).is_ok());
        let kept = wire.clone();
        wire["earlier_plans"][0]["steps"] = serde_json::json!("x".repeat(PlanSteps::MAX_BYTES + 1));
        assert!(matches!(preflight(&wire), Err(StorageError::Corrupt(_))));
        wire = kept;
        wire["earlier_plans"][0]["extra"] = serde_json::json!(1);
        assert!(matches!(preflight(&wire), Err(StorageError::Corrupt(_))));
    }

    #[test]
    fn a_snapshot_counts_every_earlier_plan_slot_it_holds() {
        let mut snapshot = history_fixture(2);
        snapshot.plan = Some(plan("input-1", 2));
        let without = snapshot.retained_bytes();
        snapshot.earlier_plans = Vec::with_capacity(8);
        let reserved = snapshot.retained_bytes();
        assert_eq!(
            reserved - without,
            8 * std::mem::size_of::<PlanRecord>(),
            "slots held but empty"
        );
        snapshot.earlier_plans.push(plan("input-0", 1));
        let record = plan("input-0", 1);
        assert_eq!(
            snapshot.retained_bytes() - reserved,
            record.turn.as_str().len() + record.steps.as_str().len(),
        );
    }

    mod folding {
        use super::*;
        use crate::application::agent_execution::sessions::plans::{
            admit_saved, fold, next, unfold, validate_saved,
        };
        use std::collections::HashMap;

        const TURNS: usize = 3;

        fn record(turn: usize, sequence: u64) -> PlanRecord {
            PlanRecord {
                turn: ExecutionId::new(format!("input-{turn}")).unwrap(),
                sequence,
                steps: PlanSteps::new(format!(r#"[{{"text":"{sequence}","status":"done"}}]"#))
                    .unwrap(),
            }
        }

        fn held(snapshot: &SessionSnapshot) -> HashMap<String, u64> {
            snapshot
                .earlier_plans
                .iter()
                .chain(snapshot.plan.as_ref())
                .map(|plan| (plan.turn.as_str().to_owned(), plan.sequence))
                .collect()
        }

        fn sequences(length: usize) -> Vec<Vec<usize>> {
            (0..length).fold(vec![Vec::new()], |all, _| {
                all.into_iter()
                    .flat_map(|prefix| {
                        (0..TURNS).map(move |turn| {
                            let mut next = prefix.clone();
                            next.push(turn);
                            next
                        })
                    })
                    .collect()
            })
        }

        #[test]
        fn every_turn_keeps_its_last_plan_and_every_fold_undoes_exactly() {
            for length in 0..=6 {
                for turns in sequences(length) {
                    let mut snapshot = history_fixture(TURNS);
                    let mut last = HashMap::new();
                    for (at, turn) in turns.iter().enumerate() {
                        let sequence = at as u64 + 1;
                        let before_plan = snapshot.plan.clone();
                        let before_earlier = snapshot.earlier_plans.clone();
                        let record = next(
                            &snapshot,
                            |_| true,
                            record(*turn, 0).turn,
                            record(*turn, sequence).steps,
                        )
                        .unwrap();
                        assert_eq!(record.sequence, sequence);
                        let folded = fold(&mut snapshot, record.clone());
                        let mut undone = snapshot.clone();
                        unfold(&mut undone, folded);
                        assert_eq!(undone.plan, before_plan, "{turns:?}");
                        assert_eq!(undone.earlier_plans, before_earlier, "{turns:?}");
                        let folded = fold(&mut undone, record.clone());
                        assert_eq!(undone, snapshot, "{turns:?}");
                        drop(folded);
                        last.insert(format!("input-{turn}"), sequence);
                        assert_eq!(held(&snapshot), last, "{turns:?}");
                        assert_eq!(
                            snapshot.plan.as_ref().map(|plan| plan.sequence),
                            Some(sequence)
                        );
                        validate_saved(&snapshot).unwrap();
                        admit_saved(&before(&before_plan, &before_earlier), |_| true, &record)
                            .unwrap();
                    }
                }
            }
        }

        fn before(plan: &Option<PlanRecord>, earlier: &[PlanRecord]) -> SessionSnapshot {
            let mut snapshot = history_fixture(TURNS);
            snapshot.plan = plan.clone();
            snapshot.earlier_plans = earlier.to_vec();
            snapshot
        }

        #[test]
        fn saved_plans_that_break_the_rules_are_corrupt() {
            let cases: [(Option<PlanRecord>, Vec<PlanRecord>); 5] = [
                (None, vec![record(0, 1)]),
                (Some(record(1, 1)), vec![record(0, 2)]),
                (Some(record(1, 2)), vec![record(1, 1)]),
                (Some(record(0, 3)), vec![record(1, 1), record(2, 1)]),
                (Some(record(9, 1)), Vec::new()),
            ];
            for (plan, earlier) in cases {
                assert!(
                    validate_saved(&before(&plan, &earlier)).is_err(),
                    "{plan:?} {earlier:?}"
                );
            }
            validate_saved(&before(&Some(record(0, 3)), &[record(1, 1), record(2, 2)])).unwrap();
        }
    }
}
