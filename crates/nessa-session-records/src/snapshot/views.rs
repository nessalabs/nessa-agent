//! A view as stored: its identity, its turns, its revision and its body as
//! the JSON text the host accepted, read back through the same value rules
//! that built it.
//!
//! ```text
//! ViewRecord ──encode──▶ WireView ──decode──▶ ViewRecord
//! ```
//!
//! One shape serves the semantic stream and the checkpoint. A checkpoint
//! without views writes none.
use super::tools::corrupt;
use nessa_agent_domain::agent_execution::sessions::{ViewBody, ViewRecord};
use nessa_agent_domain::agent_execution::{executions::ExecutionId, prompts::ViewId};
use nessa_agent_ports::agent_execution::sessions::StorageError;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WireView {
    view: String,
    turn: String,
    changed_by: String,
    revision: u32,
    body: String,
    ended: bool,
}

impl From<&ViewRecord> for WireView {
    fn from(value: &ViewRecord) -> Self {
        Self {
            view: value.view.to_string(),
            turn: value.turn.as_str().to_owned(),
            changed_by: value.changed_by.as_str().to_owned(),
            revision: value.revision,
            body: value.body.as_str().to_owned(),
            ended: value.ended,
        }
    }
}

impl WireView {
    pub(super) fn decode(self) -> Result<ViewRecord, StorageError> {
        if self.revision == 0 {
            return Err(corrupt("view revision"));
        }
        Ok(ViewRecord {
            view: ViewId::read(&self.view).ok_or_else(|| corrupt("view id"))?,
            turn: ExecutionId::new(self.turn).map_err(|_| corrupt("view turn"))?,
            changed_by: ExecutionId::new(self.changed_by).map_err(|_| corrupt("view turn"))?,
            revision: self.revision,
            body: ViewBody::new(self.body).map_err(|_| corrupt("view body"))?,
            ended: self.ended,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{
        checkpoint::{history_fixture, Snapshot, SnapshotRef},
        decode::preflight_checkpoint,
        semantic::{decode_batch, encode_batch},
    };
    use nessa_agent_domain::agent_execution::prompts::{AnsweredAsk, ViewPress, ViewVersion};
    use nessa_agent_ports::agent_execution::sessions::{
        ProviderContext, SessionChange, SessionSnapshot,
    };

    fn view(turn: &str) -> ViewRecord {
        ViewRecord {
            view: ViewId::from_bytes([7; 16]),
            turn: ExecutionId::new(turn).unwrap(),
            changed_by: ExecutionId::new(turn).unwrap(),
            revision: 2,
            body: ViewBody::new(r#"{"kind":"message"}"#).unwrap(),
            ended: false,
        }
    }
    fn checkpoint(snapshot: &SessionSnapshot) -> String {
        serde_json::to_string(&SnapshotRef(snapshot)).unwrap()
    }
    fn preflight(text: &str) -> Result<(), StorageError> {
        preflight_checkpoint(
            format!(
                r#"{{"schemaVersion":{},"snapshot":{text}}}"#,
                StorageError::SCHEMA_VERSION,
            )
            .as_bytes(),
        )
        .map(drop)
    }
    fn decode(text: &str) -> Result<SessionSnapshot, StorageError> {
        preflight(text)?;
        serde_json::from_str::<Snapshot>(text)
            .map_err(corrupt)?
            .decode()
    }

    #[test]
    fn spec_chatview_010_a_view_round_trips_through_the_semantic_stream() {
        let record = view("input-0");
        let encoded = encode_batch(&[SessionChange::View(record.clone())]).unwrap();
        let decoded = decode_batch(&encoded, &ProviderContext::Absent).unwrap();
        assert_eq!(decoded, vec![SessionChange::View(record)]);
    }

    #[test]
    fn spec_chatview_010_a_checkpoint_keeps_its_views_and_the_press_on_them() {
        let mut snapshot = history_fixture(2);
        let plain = checkpoint(&snapshot);
        assert!(!plain.contains("views"));
        assert!(!plain.contains("user_press"));
        snapshot.views = vec![view("input-0")];
        let press = ViewPress::new(
            ViewId::from_bytes([7; 16]),
            ViewVersion::new(2, 0).unwrap(),
            "send",
        )
        .and_then(|press| press.showing(Some("Later today")))
        .unwrap();
        let request = &mut snapshot.invocations[1].request;
        request.user_message = request.user_message.clone().pressing(Some(press.clone()));
        let decoded = decode(&checkpoint(&snapshot)).unwrap();
        assert_eq!(decoded, snapshot);
        assert_eq!(
            decoded.invocations[1].request.user_message.press(),
            Some(&press)
        );
    }

    #[test]
    fn spec_dset_012_a_checkpoint_keeps_the_question_a_message_answered() {
        let id = "0123456789abcdef0123456789abcdef";
        for picked in [Some(1), None] {
            let mut snapshot = history_fixture(2);
            assert!(!checkpoint(&snapshot).contains("user_answered"));
            let answered =
                AnsweredAsk::new(id, "Which day?", ["Saturday", "Sunday"], picked).unwrap();
            let request = &mut snapshot.invocations[1].request;
            request.user_message = request.user_message.clone().answering(Some(answered));
            let saved = checkpoint(&snapshot);
            assert_eq!(decode(&saved).unwrap(), snapshot);
            for (kept, damaged) in [
                (r#""Which day?""#, r#"" ""#),
                (r#"["Saturday","Sunday"]"#, "[]"),
                (r#"["Saturday","Sunday"]"#, r#"["a","b","c","d","e"]"#),
                (r#""question":"#, r#""why":"","question":"#),
            ] {
                let broken = saved.replace(kept, damaged);
                assert_ne!(broken, saved);
                assert!(decode(&broken).is_err(), "{damaged}");
            }
        }
    }

    #[test]
    fn spec_chatview_010_a_stored_view_its_rules_refuse_is_corrupt() {
        let wire = serde_json::to_value(WireView::from(&view("input-0"))).unwrap();
        for (key, value) in [
            ("view", serde_json::json!("7")),
            ("turn", serde_json::json!("")),
            ("changed_by", serde_json::json!("")),
            ("revision", serde_json::json!(0)),
            ("body", serde_json::json!("")),
            (
                "body",
                serde_json::json!(format!(
                    r#"{{"text":"{}"}}"#,
                    "x".repeat(ViewBody::MAX_BYTES)
                )),
            ),
            ("extra", serde_json::json!(1)),
        ] {
            let mut changed = wire.clone();
            changed[key] = value;
            let batch = serde_json::json!({
                "schemaVersion": StorageError::SCHEMA_VERSION,
                "changes": [{ "View": changed }]
            })
            .to_string();
            assert!(
                decode_batch(batch.as_bytes(), &ProviderContext::Absent).is_err(),
                "{key}"
            );
        }
    }

    #[test]
    fn spec_chatview_010_a_view_past_its_bounds_is_refused_before_it_is_built() {
        let mut snapshot = history_fixture(2);
        snapshot.views = vec![view("input-0")];
        let wire: serde_json::Value = serde_json::from_str(&checkpoint(&snapshot)).unwrap();
        assert!(preflight(&wire.to_string()).is_ok());
        for (key, value) in [
            (
                "body",
                serde_json::json!("x".repeat(ViewBody::MAX_BYTES + 1)),
            ),
            ("extra", serde_json::json!(1)),
        ] {
            let mut changed = wire.clone();
            changed["views"][0][key] = value;
            assert!(
                matches!(
                    preflight(&changed.to_string()),
                    Err(StorageError::Corrupt(_))
                ),
                "{key}"
            );
        }
    }
}
