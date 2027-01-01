use super::{decode, semantic::json_without_duplicate_keys};
use nessa_agent_ports::agent_execution::sessions::StorageError;
use serde_json::Value;
use std::borrow::Cow;

pub(super) struct RecordStep {
    pub(super) from: u64,
    pub(super) change: fn(&mut Value) -> Result<(), StepRefused>,
}

pub(super) struct StepRefused;

const FIRST_KEPT: u64 = 5;
pub(super) const RECORD_STEPS: &[RecordStep] = &[
    RecordStep {
        from: 5,
        change: queued_only,
    },
    RecordStep {
        from: 6,
        change: |_| Ok(()),
    },
    RecordStep {
        from: 7,
        change: |_| Ok(()),
    },
];

const _: () = {
    let mut reached = FIRST_KEPT;
    let mut index = 0;
    while index < RECORD_STEPS.len() {
        assert!(RECORD_STEPS[index].from == reached);
        reached += 1;
        index += 1;
    }
    assert!(reached == StorageError::SCHEMA_VERSION);
};

fn queued_only(change: &mut Value) -> Result<(), StepRefused> {
    if change.get("StopDecision").is_some() {
        return Err(StepRefused);
    }
    let Some(metadata) = change.pointer_mut("/InputAccepted/metadata") else {
        return Ok(());
    };
    if metadata["submission"] == "Immediate" {
        return Err(StepRefused);
    }
    match (metadata.as_object_mut()).and_then(|metadata| metadata.remove("cancellation")) {
        None | Some(Value::Null) => Ok(()),
        Some(_) => Err(StepRefused),
    }
}

pub(super) struct Unread {
    pub(super) error: StorageError,
    pub(super) lease: bool,
}

pub(super) fn to_current<'a>(
    bytes: &'a [u8],
    steps: &[RecordStep],
) -> Result<Cow<'a, [u8]>, Unread> {
    let found = match check(bytes) {
        Ok(()) => return Ok(Cow::Borrowed(bytes)),
        Err(Unread {
            error: StorageError::AnotherVersion { found: Some(found) },
            ..
        }) => found,
        Err(unread) => return Err(unread),
    };
    let converted = convert(bytes, found, steps).map_err(|lease| Unread {
        error: StorageError::AnotherVersion { found: Some(found) },
        lease,
    })?;
    check(&converted)?;
    Ok(Cow::Owned(converted))
}

fn check(bytes: &[u8]) -> Result<(), Unread> {
    let walk = decode::walk_semantic_batch(bytes);
    let lease = walk.lease_failed;
    walk.result.map_err(|error| Unread { error, lease })
}

fn convert(bytes: &[u8], found: u64, steps: &[RecordStep]) -> Result<Vec<u8>, bool> {
    let first = (steps.iter())
        .position(|step| step.from == found)
        .ok_or(false)?;
    let mut record = json_without_duplicate_keys(bytes, decode::CHANGE_BYTES)?;
    let changes = record.get_mut("changes").and_then(Value::as_array_mut);
    for change in changes.ok_or(false)? {
        let lease = change.get("Lease").is_some();
        for step in &steps[first..] {
            (step.change)(change).map_err(|_| lease)?;
        }
    }
    record["schemaVersion"] = (found + (steps.len() - first) as u64).into();
    serde_json::to_vec(&record).map_err(|_| false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::checkpoint::history_fixture;
    use crate::snapshot::semantic::{
        decode_batch, decode_batch_with, encode_batch, read_batch_with, BatchRead, ReadChange,
    };
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    use nessa_agent_domain::agent_execution::{
        executions::ExecutionId,
        prompts::AnsweredAsk,
        questions::{QuestionChoice, QuestionId},
    };
    use nessa_agent_ports::agent_execution::executions::{ExecutionEvent, ExecutionUpdate};
    use nessa_agent_ports::agent_execution::{
        providers::ProviderIdentity,
        sessions::{ProviderContext, SessionChange},
    };
    use serde_json::json;

    const CURRENT: u64 = StorageError::SCHEMA_VERSION;
    const STEPS: &[RecordStep] = &[
        RecordStep {
            from: CURRENT - 2,
            change: |change| rename(change, "session", "chat"),
        },
        RecordStep {
            from: CURRENT - 1,
            change: |change| rename(change, "chat", "id"),
        },
    ];

    fn rename(change: &mut Value, before: &str, after: &str) -> Result<(), StepRefused> {
        let opened = (change.get_mut("Opened"))
            .and_then(Value::as_object_mut)
            .ok_or(StepRefused)?;
        let id = opened.remove(before).ok_or(StepRefused)?;
        opened.insert(after.into(), id);
        Ok(())
    }

    fn opened(id: &str) -> SessionChange {
        SessionChange::Opened {
            id: SessionId::new(id).unwrap(),
            provider: ProviderIdentity::new("fixture", "model", "workspace").unwrap(),
            context: ProviderContext::Absent,
        }
    }

    fn older(changes: &[SessionChange], version: u64, name: &str) -> Value {
        let mut record: Value = serde_json::from_slice(&encode_batch(changes).unwrap()).unwrap();
        record["schemaVersion"] = version.into();
        for change in record["changes"].as_array_mut().unwrap() {
            assert!(rename(change, "id", name).is_ok());
        }
        record
    }

    fn written(record: &Value) -> Vec<u8> {
        let (version, changes) = (&record["schemaVersion"], &record["changes"]);
        format!(r#"{{"schemaVersion":{version},"changes":{changes}}}"#).into_bytes()
    }

    fn continued(bytes: &[u8]) -> Result<Vec<SessionChange>, StorageError> {
        decode_batch_with(bytes, &ProviderContext::Absent, STEPS)
    }

    fn shown(bytes: &[u8]) -> Option<Vec<SessionChange>> {
        let BatchRead::Changes(read) = read_batch_with(bytes, &ProviderContext::Absent, STEPS)
        else {
            return None;
        };
        read.into_iter()
            .map(|change| match change {
                ReadChange::Decoded(change) => Some(*change),
                ReadChange::Failed { .. } => None,
            })
            .collect()
    }

    fn refused(bytes: &[u8], found: u64) {
        refused_with(bytes, found, false);
    }

    fn refused_with(bytes: &[u8], found: u64, lost_lease: bool) {
        assert_eq!(
            continued(bytes),
            Err(StorageError::AnotherVersion { found: Some(found) })
        );
        assert!(matches!(
            read_batch_with(bytes, &ProviderContext::Absent, STEPS),
            BatchRead::Whole { lease } if lease == lost_lease
        ));
    }

    #[test]
    fn spec_saved_001_an_older_record_reads_on_both_ways_in() {
        let changes = [opened("first"), opened("second")];
        let current = encode_batch(&changes).unwrap();
        for (version, name) in [(CURRENT - 2, "session"), (CURRENT - 1, "chat")] {
            let bytes = written(&older(&changes, version, name));
            assert_eq!(continued(&bytes), continued(&current));
            assert_eq!(shown(&bytes).as_deref(), Some(&changes[..]));
        }
    }

    #[test]
    fn spec_saved_001_a_current_record_meets_no_step() {
        let bytes = encode_batch(&[opened("first")]).unwrap();
        assert!(matches!(
            to_current(&bytes, STEPS),
            Ok(Cow::Borrowed(kept)) if std::ptr::eq(kept, bytes.as_slice())
        ));
        assert_eq!(
            decode_batch(&bytes, &ProviderContext::Absent).unwrap(),
            [opened("first")]
        );
    }

    #[test]
    fn spec_saved_002_a_record_a_step_cannot_convert_is_another_version() {
        let old = CURRENT - 1;
        let good = older(&[opened("first"), opened("second")], old, "chat");

        let mut second_refused = good.clone();
        second_refused["changes"][1]["Opened"]
            .as_object_mut()
            .unwrap()
            .remove("chat");
        refused(&written(&second_refused), old);

        for found in [CURRENT - 3, CURRENT + 1] {
            let mut unreached = good.clone();
            unreached["schemaVersion"] = found.into();
            refused(&written(&unreached), found);
        }

        let repeated = String::from_utf8(written(&good)).unwrap().replacen(
            r#""chat":"first""#,
            r#""chat":"first","chat":"other""#,
            1,
        );
        assert!(repeated.contains("other"));
        refused(repeated.as_bytes(), old);

        let lease = |body: &str, version: u64| {
            format!(r#"{{"schemaVersion":{version},"changes":[{{"Lease":{body}}}]}}"#)
        };
        for body in [r#"{"kind":"Held"}"#, r#"{"kind":"Held","kind":"Held"}"#] {
            refused_with(lease(body, old).as_bytes(), old, true);
            refused(lease(body, CURRENT + 1).as_bytes(), CURRENT + 1);
        }
    }

    #[test]
    fn spec_saved_002_a_record_too_large_to_hold_is_not_converted() {
        let read = |budget| json_without_duplicate_keys(br#"{"ab":["c",0]}"#, budget);
        assert!(read(43).is_ok());
        assert_eq!(read(42), Err(false));
    }

    #[test]
    fn spec_saved_005_only_a_message_sent_past_the_queue_is_refused() {
        let input = |submission: &str, cancellation: Value| {
            json!({"InputAccepted": {
                "metadata": {"submission": submission, "cancellation": cancellation},
                "scheduling": [],
            }})
        };
        let mut queued = input("Queued", Value::Null);
        assert!(queued_only(&mut queued).is_ok());
        assert_eq!(
            queued["InputAccepted"]["metadata"],
            json!({"submission": "Queued"})
        );
        let mut other = json!({"StopAsked": {"cancellation": null}});
        assert!(queued_only(&mut other).is_ok());
        assert_eq!(other, json!({"StopAsked": {"cancellation": null}}));
        for mut past in [
            input("Immediate", Value::Null),
            input("Queued", json!({"cause": "Requested"})),
            json!({"StopDecision": {"execution_id": "turn"}}),
        ] {
            assert!(queued_only(&mut past).is_err());
        }
    }

    #[test]
    fn spec_saved_006_what_was_answered_is_saved_and_a_closed_question_of_before_still_reads() {
        let observed = |update| {
            SessionChange::ProviderObservation(ExecutionEvent::new(
                ExecutionId::new("turn").unwrap(),
                update,
            ))
        };
        let id = || QuestionId::new("7").unwrap();
        let context = ProviderContext::recorded_after(
            nessa_agent_domain::agent_execution::sessions::ExecutionSessionId::new("remote")
                .unwrap(),
            0,
        );
        let chosen = QuestionChoice::new("day", vec!["sun".into()], Some("late".into())).unwrap();
        for choices in [Some(vec![chosen]), Some(vec![]), None] {
            let answered = [observed(ExecutionUpdate::QuestionAnswered {
                id: id(),
                choices,
            })];
            let bytes = encode_batch(&answered).unwrap();
            assert_eq!(decode_batch(&bytes, &context).unwrap(), answered);
        }

        let closed = [observed(ExecutionUpdate::QuestionClosed { id: id() })];
        let mut before: Value = serde_json::from_slice(&encode_batch(&closed).unwrap()).unwrap();
        before["schemaVersion"] = 6.into();
        let before = written(&before);
        let read = to_current(&before, RECORD_STEPS).ok().unwrap();
        assert_eq!(decode_batch(&read, &context).unwrap(), closed);
    }

    #[test]
    fn spec_saved_007_a_message_saved_before_says_nothing_of_what_it_answered() {
        let accepted = |answered: Option<AnsweredAsk>| {
            let mut sent = history_fixture(1).invocations.remove(0);
            sent.request.user_message = sent.request.user_message.clone().answering(answered);
            [SessionChange::InputAccepted(Box::new(sent))]
        };
        let asked = AnsweredAsk::new(
            "0123456789abcdef0123456789abcdef",
            "Which?",
            ["One", "Two"],
            Some(1),
        );
        let now = accepted(asked.ok());
        let bytes = encode_batch(&now).unwrap();
        assert_eq!(decode_batch(&bytes, &ProviderContext::Absent).unwrap(), now);

        let said = accepted(None);
        let mut before: Value = serde_json::from_slice(&encode_batch(&said).unwrap()).unwrap();
        before["schemaVersion"] = 7.into();
        assert!(!before.to_string().contains("user_answered"));
        let before = written(&before);
        let read = to_current(&before, RECORD_STEPS).ok().unwrap();
        assert_eq!(decode_batch(&read, &ProviderContext::Absent).unwrap(), said);
    }

    #[test]
    fn spec_saved_003_a_converted_record_is_checked_like_a_current_one() {
        let mut wrong = older(&[opened("first")], CURRENT - 1, "chat");
        wrong["changes"][0]["Opened"]["notInThisShape"] = json!({"x".repeat(129): true});
        let mut current = wrong.clone();
        current["schemaVersion"] = CURRENT.into();
        assert!(rename(&mut current["changes"][0], "chat", "id").is_ok());
        let wrong = written(&wrong);
        let current = written(&current);
        let refusal = to_current(&wrong, STEPS).err().map(|unread| unread.error);
        assert!(matches!(refusal, Some(StorageError::Corrupt(_))));
        assert!(matches!(continued(&current), Err(StorageError::Corrupt(_))));
        assert_eq!(shown(&wrong), None);
    }
}
