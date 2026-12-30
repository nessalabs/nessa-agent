use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::{open, sync_directory, OpenMode};
use serde_json::json;

use super::log::exclusive;
use crate::application::{
    DecisionAuditError, InventoryDecision, InventoryDecisionAudit, InventoryDenial, InventoryFacts,
};

struct SequenceState {
    next_sequence: u64,
    known_len: u64,
}

pub struct FileInventoryDecisions {
    directory: PathBuf,
    path: PathBuf,
    clock: Arc<dyn Clock>,
    state: Mutex<SequenceState>,
}

impl FileInventoryDecisions {
    pub fn open(directory: impl Into<PathBuf>, clock: Arc<dyn Clock>) -> io::Result<Self> {
        let directory = directory.into();
        let path = directory.join("inventory-decisions.jsonl");
        let (next_sequence, known_len) = validate_existing(&path)?;
        Ok(Self {
            directory,
            path,
            clock,
            state: Mutex::new(SequenceState {
                next_sequence,
                known_len,
            }),
        })
    }
}

impl InventoryDecisionAudit for FileInventoryDecisions {
    fn record(
        &self,
        facts: &InventoryFacts<'_>,
        decision: &InventoryDecision,
    ) -> Result<(), DecisionAuditError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| DecisionAuditError::NotStored)?;
        let _file = exclusive(&self.directory).map_err(|_| DecisionAuditError::NotStored)?;
        let mut file =
            open(&self.path, OpenMode::OpenOrCreate).map_err(|_| DecisionAuditError::NotStored)?;
        let current_len = file
            .metadata()
            .map_err(|_| DecisionAuditError::NotStored)?
            .len();
        if current_len != state.known_len {
            let next =
                next_sequence_from_file(&mut file).map_err(|_| DecisionAuditError::NotStored)?;
            state.next_sequence = next;
            state.known_len = current_len;
        }
        let next = state.next_sequence;
        let mut payload = line(facts, decision, next, self.clock.unix_milliseconds())?;
        payload.push('\n');
        let bytes = payload.as_bytes();
        file.seek(SeekFrom::End(0))
            .map_err(|_| DecisionAuditError::NotStored)?;
        if file.write_all(bytes).is_err() || file.sync_data().is_err() {
            let _ = file.set_len(current_len);
            let _ = file.sync_data();
            return Err(DecisionAuditError::NotStored);
        }
        if current_len == 0 {
            sync_directory(&self.directory).map_err(|_| DecisionAuditError::NotStored)?;
        }
        state.next_sequence = next.checked_add(1).ok_or(DecisionAuditError::NotStored)?;
        state.known_len = current_len.saturating_add(bytes.len() as u64);
        Ok(())
    }
}

fn line(
    facts: &InventoryFacts<'_>,
    decision: &InventoryDecision,
    sequence: u64,
    observed_at_ms: u64,
) -> Result<String, DecisionAuditError> {
    let (outcome, policies, denial) = match decision {
        InventoryDecision::Allow { policies } => ("allow", policies.as_slice(), None),
        InventoryDecision::Deny(reason) => ("deny", policy_ids(reason), Some(denial_name(reason))),
    };
    let mut value = json!({
        "recordId": format!("inventory-decision-{sequence}"),
        "kind": "inventory_decision",
        "principalKind": facts.kind,
        "cause": facts.cause.as_str(),
        "action": facts.action.as_str(),
        "outcome": outcome,
        "policies": policies,
        "observedAtMs": observed_at_ms,
    });
    if let Some(denial) = denial {
        value["denial"] = json!(denial);
    }
    serde_json::to_string(&value).map_err(|_| DecisionAuditError::NotStored)
}

fn policy_ids(denial: &InventoryDenial) -> &[String] {
    match denial {
        InventoryDenial::Forbidden { policies } => policies,
        InventoryDenial::NotPermitted | InventoryDenial::Unavailable => &[],
    }
}

fn denial_name(denial: &InventoryDenial) -> &'static str {
    match denial {
        InventoryDenial::Forbidden { .. } => "forbidden",
        InventoryDenial::NotPermitted => "not-permitted",
        InventoryDenial::Unavailable => "unavailable",
    }
}

fn validate_existing(path: &Path) -> io::Result<(u64, u64)> {
    let mut file = match open(path, OpenMode::ReadNonblocking) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok((1, 0)),
        Err(error) => return Err(error),
    };
    file.seek(SeekFrom::Start(0))?;
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    if text.is_empty() {
        return Ok((1, 0));
    }
    if text.ends_with('\n') {
        let next = validate_complete_lines(&text)?;
        return Ok((next, text.len() as u64));
    }
    let valid_len = text.rfind('\n').map_or(0, |pos| pos + 1);
    let next = validate_complete_lines(&text[..valid_len])?;
    drop(file);
    let rw = open(path, OpenMode::ReadWrite)?;
    rw.set_len(valid_len as u64)?;
    rw.sync_data()?;
    Ok((next, valid_len as u64))
}

fn next_sequence_from_file(file: &mut File) -> io::Result<u64> {
    file.seek(SeekFrom::Start(0))?;
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    if text.is_empty() {
        return Ok(1);
    }
    if !text.ends_with('\n') {
        return Err(invalid());
    }
    validate_complete_lines(&text)
}

fn validate_complete_lines(text: &str) -> io::Result<u64> {
    if text.is_empty() {
        return Ok(1);
    }
    let mut next = 1u64;
    for line in text.split_terminator('\n') {
        if line.is_empty() {
            return Err(invalid());
        }
        let value: serde_json::Value = serde_json::from_str(line).map_err(|_| invalid())?;
        let expected = format!("inventory-decision-{next}");
        let id = value.get("recordId").and_then(|item| item.as_str());
        let kind = value.get("kind").and_then(|item| item.as_str());
        if id != Some(expected.as_str()) || kind != Some("inventory_decision") {
            return Err(invalid());
        }
        next = next.checked_add(1).ok_or_else(invalid)?;
    }
    Ok(next)
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "inventory decision")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{InventoryAction, InventoryCause};
    use nessa_local_storage::create_directory;

    struct FixedClock(u64);
    impl Clock for FixedClock {
        fn unix_milliseconds(&self) -> u64 {
            self.0
        }
    }

    #[test]
    fn appends_monotonically_without_rewriting_and_resyncs_across_instances() {
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("inv");
        create_directory(&private).unwrap();

        let first = FileInventoryDecisions::open(&private, Arc::new(FixedClock(100))).unwrap();
        let facts = InventoryFacts {
            kind: "person",
            cause: InventoryCause::Operator,
            action: InventoryAction::Record,
        };
        let allow = InventoryDecision::Allow {
            policies: vec!["p1".into()],
        };
        first.record(&facts, &allow).unwrap();
        first.record(&facts, &allow).unwrap();

        let second = FileInventoryDecisions::open(&private, Arc::new(FixedClock(200))).unwrap();
        second.record(&facts, &allow).unwrap();
        first.record(&facts, &allow).unwrap();

        let text = std::fs::read_to_string(private.join("inventory-decisions.jsonl")).unwrap();
        let ids: Vec<String> = text
            .lines()
            .map(|l| {
                serde_json::from_str::<serde_json::Value>(l).unwrap()["recordId"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(
            ids,
            [
                "inventory-decision-1",
                "inventory-decision-2",
                "inventory-decision-3",
                "inventory-decision-4"
            ]
        );
    }

    #[test]
    fn open_drops_unfinished_trailing_partial_line_and_continues_sequence() {
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("inv");
        create_directory(&private).unwrap();

        let log = FileInventoryDecisions::open(&private, Arc::new(FixedClock(100))).unwrap();
        let facts = InventoryFacts {
            kind: "person",
            cause: InventoryCause::Operator,
            action: InventoryAction::Record,
        };
        let allow = InventoryDecision::Allow {
            policies: vec!["p1".into()],
        };
        log.record(&facts, &allow).unwrap();
        log.record(&facts, &allow).unwrap();

        let path = private.join("inventory-decisions.jsonl");
        let mut raw = open(&path, OpenMode::ReadWrite).unwrap();
        raw.seek(SeekFrom::End(0)).unwrap();
        raw.write_all(br#"{"recordId":"inventory-decision-3","truncated":true"#)
            .unwrap();
        drop(raw);

        let reopened = FileInventoryDecisions::open(&private, Arc::new(FixedClock(200))).unwrap();
        reopened.record(&facts, &allow).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        let ids: Vec<String> = text
            .lines()
            .map(|l| {
                serde_json::from_str::<serde_json::Value>(l).unwrap()["recordId"]
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(
            ids,
            [
                "inventory-decision-1",
                "inventory-decision-2",
                "inventory-decision-3"
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn open_refuses_symlinked_decision_log() {
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("inv");
        create_directory(&private).unwrap();
        let outside = dir.path().join("outside.jsonl");
        std::fs::write(&outside, "").unwrap();
        std::os::unix::fs::symlink(&outside, private.join("inventory-decisions.jsonl")).unwrap();

        assert!(FileInventoryDecisions::open(&private, Arc::new(FixedClock(1))).is_err());
    }
}
