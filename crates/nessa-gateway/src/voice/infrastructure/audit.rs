//! Durable evidence of each voice key change and each call started, in
//! `<namespace>/conversations/audit/voice`: one private JSON file per record,
//! named by its operation and phase, published once and synced, as the
//! native-linking audit beside it is. Never the key or a client secret.
use std::{io::Write, path::PathBuf, sync::Arc};

use nessa_auth::application::ports::Clock;
use nessa_local_storage::{create_directory, sync_directory, PrivateTempFile};
use serde_json::{json, Value};

use crate::voice::application::{
    AuditUnavailable, LeaseEndCause, MintFailure, ReadOutcome, VoiceAudit, VoiceEvent, VoiceRecord,
};

pub struct DurableVoiceAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableVoiceAudit {
    /// The audit in `directory`, created private by its first record.
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self { directory, clock }
    }
}

/// The record's phase in its file name, and what it holds.
fn stored(record: &VoiceRecord) -> (&'static str, Value) {
    if let VoiceEvent::DecisionLeaseEnded {
        grant_id,
        cause,
        auto_pick_restarted,
    } = &record.event
    {
        let (phase, after, cause_name, initiator) = match cause {
            LeaseEndCause::ExplicitEnd => (
                "ended",
                "ended",
                "caller_requested",
                json!({
                    "kind": "caller",
                    "organizationId": record.caller.organization_id,
                    "principalId": record.caller.principal_id,
                    "credentialId": record.caller.credential_id,
                }),
            ),
            LeaseEndCause::LeaseExpired => (
                "expired",
                "expired",
                "lease_expired",
                json!({
                    "kind": "system",
                    "component": "voice_lease_sweeper",
                }),
            ),
        };
        return (
            phase,
            json!({
                "kind": "voice_decision_call",
                "operationId": record.operation_id,
                "phase": phase,
                "details": {
                    "grantId": grant_id,
                    "organizationId": record.caller.organization_id,
                    "principalId": record.caller.principal_id,
                    "before": "live",
                    "after": after,
                    "autoPickRestarted": auto_pick_restarted,
                },
                "cause": cause_name,
                "initiator": initiator,
            }),
        );
    }
    let (phase, kind, details) = match &record.event {
        VoiceEvent::KeySaveRequested { replacing } => (
            "requested",
            "voice_key_save",
            json!({ "replacing": replacing }),
        ),
        VoiceEvent::KeySaveFailed => ("failed", "voice_key_save", json!({})),
        VoiceEvent::KeySaved => ("saved", "voice_key_save", json!({})),
        VoiceEvent::KeyForgetRequested => ("requested", "voice_key_forget", json!({})),
        VoiceEvent::KeyForgetFailed => ("failed", "voice_key_forget", json!({})),
        VoiceEvent::KeyForgotten => ("forgotten", "voice_key_forget", json!({})),
        VoiceEvent::CallMinted { conversation_id } => (
            "minted",
            "voice_call",
            json!({ "conversationId": conversation_id }),
        ),
        VoiceEvent::CallRequested { conversation_id } => (
            "requested",
            "voice_call",
            json!({ "conversationId": conversation_id }),
        ),
        VoiceEvent::CallRefused {
            conversation_id,
            reason,
        } => (
            "refused",
            "voice_call",
            json!({
                "conversationId": conversation_id,
                "reason": match reason {
                    MintFailure::Rejected => "key_rejected",
                    MintFailure::Unreachable => "unreachable",
                },
            }),
        ),
        VoiceEvent::DecisionGranted { grant_id } => (
            "granted",
            "voice_decision_call",
            json!({ "grantId": grant_id }),
        ),
        VoiceEvent::DecisionLeaseEnded { .. } => unreachable!(),
        VoiceEvent::DecisionRead {
            grant_id,
            conversation_id,
            ask_id,
            tool,
            target,
            offset,
            outcome,
        } => (
            match outcome {
                ReadOutcome::Answered => "answered",
                ReadOutcome::NoGrant => "no_grant",
                ReadOutcome::Refused(_) => "refused",
                ReadOutcome::Unavailable => "unavailable",
            },
            "voice_decision_read",
            json!({
                "grantId": grant_id,
                "conversationId": conversation_id,
                "askId": ask_id,
                "tool": tool,
                "target": target,
                "offset": offset,
                "refusal": match outcome {
                    ReadOutcome::Refused(code) => Some(*code),
                    _ => None,
                },
            }),
        ),
    };
    (
        phase,
        json!({
            "kind": kind,
            "operationId": record.operation_id,
            "phase": phase,
            "details": details,
            "cause": "caller_requested",
            "initiator": {
                "kind": "caller",
                "organizationId": record.caller.organization_id,
                "principalId": record.caller.principal_id,
                "credentialId": record.caller.credential_id,
            },
        }),
    )
}

impl VoiceAudit for DurableVoiceAudit {
    fn record(&self, record: &VoiceRecord) -> Result<(), AuditUnavailable> {
        let (phase, mut value) = stored(record);
        create_directory(&self.directory).map_err(|_| AuditUnavailable)?;
        let id = format!("voice-{}-{phase}", record.operation_id);
        if let Value::Object(fields) = &mut value {
            fields.insert("recordId".into(), json!(id));
            fields.insert("observedAtMs".into(), json!(self.clock.unix_milliseconds()));
        }
        let mut file = PrivateTempFile::new_in(&self.directory).map_err(|_| AuditUnavailable)?;
        serde_json::to_writer(file.as_file_mut(), &value).map_err(|_| AuditUnavailable)?;
        file.as_file_mut()
            .write_all(b"\n")
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| AuditUnavailable)?;
        // One operation, one record of each phase: a name taken is a fault.
        file.publish(&self.directory.join(format!("{id}.json")))
            .map_err(|_| AuditUnavailable)?;
        sync_directory(&self.directory).map_err(|_| AuditUnavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::application::VoiceCaller;

    struct Fixed;
    impl Clock for Fixed {
        fn unix_milliseconds(&self) -> u64 {
            7
        }
    }

    #[test]
    fn each_phase_is_one_file_naming_the_caller_and_never_a_secret() {
        let directory = tempfile::tempdir().unwrap();
        let audit = DurableVoiceAudit::new(directory.path().join("voice"), Arc::new(Fixed));
        assert!(!directory.path().join("voice").exists());
        let caller = VoiceCaller {
            organization_id: "org".into(),
            principal_id: "owner".into(),
            credential_id: "panel".into(),
        };
        let requested = VoiceRecord {
            operation_id: "op".into(),
            caller: caller.clone(),
            event: VoiceEvent::CallRequested {
                conversation_id: "c".into(),
            },
        };
        audit.record(&requested).unwrap();
        audit
            .record(&VoiceRecord {
                event: VoiceEvent::CallRefused {
                    conversation_id: "c".into(),
                    reason: MintFailure::Rejected,
                },
                ..requested.clone()
            })
            .unwrap();
        let read = |name: &str| -> Value {
            serde_json::from_slice(
                &std::fs::read(directory.path().join("voice").join(name)).unwrap(),
            )
            .unwrap()
        };
        let first = read("voice-op-requested.json");
        assert_eq!(first["kind"], "voice_call");
        assert_eq!(first["initiator"]["credentialId"], "panel");
        assert_eq!(first["observedAtMs"], 7);
        assert_eq!(
            read("voice-op-refused.json")["details"]["reason"],
            "key_rejected"
        );
        // A second record of the same phase is refused, not overwritten.
        assert_eq!(audit.record(&requested), Err(AuditUnavailable));
    }

    #[test]
    fn decision_lease_termination_records_cause_transition_and_initiator() {
        let directory = tempfile::tempdir().unwrap();
        let audit = DurableVoiceAudit::new(directory.path().join("voice"), Arc::new(Fixed));
        let caller = VoiceCaller {
            organization_id: "org".into(),
            principal_id: "owner".into(),
            credential_id: "panel".into(),
        };
        audit
            .record(&VoiceRecord {
                operation_id: "end-1".into(),
                caller: caller.clone(),
                event: VoiceEvent::DecisionLeaseEnded {
                    grant_id: "g-1".into(),
                    cause: LeaseEndCause::ExplicitEnd,
                    auto_pick_restarted: true,
                },
            })
            .unwrap();
        audit
            .record(&VoiceRecord {
                operation_id: "exp-1".into(),
                caller: VoiceCaller {
                    credential_id: String::new(),
                    ..caller
                },
                event: VoiceEvent::DecisionLeaseEnded {
                    grant_id: "g-2".into(),
                    cause: LeaseEndCause::LeaseExpired,
                    auto_pick_restarted: true,
                },
            })
            .unwrap();
        let read = |name: &str| -> Value {
            serde_json::from_slice(
                &std::fs::read(directory.path().join("voice").join(name)).unwrap(),
            )
            .unwrap()
        };
        let ended = read("voice-end-1-ended.json");
        assert_eq!(ended["kind"], "voice_decision_call");
        assert_eq!(ended["cause"], "caller_requested");
        assert_eq!(ended["initiator"]["kind"], "caller");
        assert_eq!(ended["initiator"]["credentialId"], "panel");
        assert_eq!(ended["details"]["grantId"], "g-1");
        assert_eq!(ended["details"]["before"], "live");
        assert_eq!(ended["details"]["after"], "ended");
        assert_eq!(ended["details"]["autoPickRestarted"], true);

        let expired = read("voice-exp-1-expired.json");
        assert_eq!(expired["kind"], "voice_decision_call");
        assert_eq!(expired["cause"], "lease_expired");
        assert_eq!(expired["initiator"]["kind"], "system");
        assert_eq!(expired["details"]["grantId"], "g-2");
        assert_eq!(expired["details"]["organizationId"], "org");
        assert_eq!(expired["details"]["principalId"], "owner");
        assert_eq!(expired["details"]["before"], "live");
        assert_eq!(expired["details"]["after"], "expired");
        assert_eq!(expired["details"]["autoPickRestarted"], true);
    }
}
