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
pub(super) const RECORD_STEPS: &[RecordStep] = &[];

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
    let converted = convert(bytes, found, steps).ok_or(Unread {
        error: StorageError::AnotherVersion { found: Some(found) },
        lease: false,
    })?;
    check(&converted)?;
    Ok(Cow::Owned(converted))
}

fn check(bytes: &[u8]) -> Result<(), Unread> {
    let walk = decode::walk_semantic_batch(bytes);
    let lease = walk.lease_failed;
    walk.result.map_err(|error| Unread { error, lease })
}

fn convert(bytes: &[u8], found: u64, steps: &[RecordStep]) -> Option<Vec<u8>> {
    let first = steps.iter().position(|step| step.from == found)?;
    let mut record = json_without_duplicate_keys(bytes).ok()?;
    let changes = record.get_mut("changes")?.as_array_mut()?;
    for step in &steps[first..] {
        for change in changes.iter_mut() {
            (step.change)(change).ok()?;
        }
    }
    record["schemaVersion"] = steps.last()?.from.checked_add(1)?.into();
    serde_json::to_vec(&record).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::semantic::{
        decode_batch, decode_batch_with, encode_batch, read_batch_with, BatchRead, ReadChange,
    };
    use nessa_agent_domain::agent_execution::sessions::SessionId;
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
        assert_eq!(
            continued(bytes),
            Err(StorageError::AnotherVersion { found: Some(found) })
        );
        assert!(matches!(
            read_batch_with(bytes, &ProviderContext::Absent, STEPS),
            BatchRead::Whole { lease: false }
        ));
    }

    #[test]
    fn spec_saved_001_an_older_record_reads_on_both_ways_in() {
        let changes = [opened("first"), opened("second")];
        let current = encode_batch(&changes).unwrap();
        for (version, name) in [(CURRENT - 2, "session"), (CURRENT - 1, "chat")] {
            let bytes = serde_json::to_vec(&older(&changes, version, name)).unwrap();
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
        let bytes = |record: &Value| serde_json::to_vec(record).unwrap();
        let old = CURRENT - 1;
        let good = older(&[opened("first"), opened("second")], old, "chat");

        let mut second_refused = good.clone();
        second_refused["changes"][1]["Opened"]
            .as_object_mut()
            .unwrap()
            .remove("chat");
        refused(&bytes(&second_refused), old);

        for found in [CURRENT - 3, CURRENT + 1] {
            let mut unreached = good.clone();
            unreached["schemaVersion"] = found.into();
            refused(&bytes(&unreached), found);
        }

        let repeated = String::from_utf8(bytes(&good)).unwrap().replacen(
            r#""chat":"first""#,
            r#""chat":"first","chat":"other""#,
            1,
        );
        assert!(repeated.contains("other"));
        refused(repeated.as_bytes(), old);
    }

    #[test]
    fn spec_saved_003_a_converted_record_is_checked_like_a_current_one() {
        let mut wrong = older(&[opened("first")], CURRENT - 1, "chat");
        wrong["changes"][0]["Opened"]["notInThisShape"] = json!([{"deep": true}]);
        let mut current = wrong.clone();
        current["schemaVersion"] = CURRENT.into();
        assert!(rename(&mut current["changes"][0], "chat", "id").is_ok());
        let wrong = serde_json::to_vec(&wrong).unwrap();
        let current = serde_json::to_vec(&current).unwrap();
        assert!(matches!(continued(&wrong), Err(StorageError::Corrupt(_))));
        assert_eq!(continued(&wrong), continued(&current));
        assert_eq!(shown(&wrong), None);
    }
}
