//! Artifact records as stored: each field as text or a number, read back
//! through the same value rules that built it. A record's source is a kind
//! with the lease and turn beside it, present only for a lease, or the app
//! beside it, present only for an app.
//!
//! ```text
//! ArtifactRecord ──encode──▶ WireArtifact ──decode──▶ ArtifactRecord
//! ```
//!
//! One shape serves the semantic stream and the checkpoint. A checkpoint
//! without artifacts writes none, so it reads back exactly as one written
//! before artifacts existed.
use super::{permissions::Actor, tools::corrupt};
use crate::{
    application::agent_execution::permissions::ActionContext,
    application::agent_execution::sessions::{
        ArtifactId, ArtifactName, ArtifactReceipt, ArtifactRecord, ArtifactRecorded,
        ArtifactReplacement, ArtifactSource, PublishedFile, StorageError,
    },
    domain::{
        agent_execution::{executions::ExecutionId, leases::LeaseId},
        common::value_objects::{MediaType, Sha256Digest},
    },
};
use nessa_types::app_identity::ExtensionAppId;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WireArtifact {
    id: String,
    version: u32,
    source: WireSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lease: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    app: Option<String>,
    name: String,
    digest: String,
    media_type: String,
    size: u64,
    actor: Actor,
    recorded_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replaced: Option<Vec<u32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    request: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum WireSource {
    Lease,
    Person,
    App,
}
impl From<&ArtifactRecord> for WireArtifact {
    fn from(value: &ArtifactRecord) -> Self {
        let (source, lease, turn) = match &value.source {
            ArtifactSource::Lease { lease, turn } => (
                WireSource::Lease,
                Some(lease.as_str().into()),
                turn.as_ref().map(|turn| turn.as_str().into()),
            ),
            ArtifactSource::Person => (WireSource::Person, None, None),
            ArtifactSource::App { .. } => (WireSource::App, None, None),
        };
        Self {
            id: value.id.to_string(),
            version: value.version,
            source,
            lease,
            turn,
            app: value.source.app().map(|app| app.as_str().into()),
            name: value.name.as_str().into(),
            digest: value.file.digest().to_string(),
            media_type: value.file.media_type().as_str().into(),
            size: value.file.size(),
            actor: (&value.actor).into(),
            recorded_at_ms: value.recorded_at_ms,
            replaced: value
                .replaced
                .as_ref()
                .map(|replaced| replaced.overridden().to_vec()),
            request: value.request.as_deref().map(Into::into),
            comment: value.comment.map(|comment| comment.to_string()),
        }
    }
}
impl WireArtifact {
    pub(super) fn decode(self) -> Result<ArtifactRecord, StorageError> {
        let source = match (self.source, self.lease, self.turn, self.app) {
            (WireSource::Lease, Some(lease), turn, None) => ArtifactSource::Lease {
                lease: LeaseId::new(lease).map_err(corrupt)?,
                turn: turn.map(ExecutionId::new).transpose().map_err(corrupt)?,
            },
            (WireSource::Person, None, None, None) => ArtifactSource::Person,
            (WireSource::App, None, None, Some(app)) => ArtifactSource::App {
                app: ExtensionAppId::new(app).map_err(|_| {
                    StorageError::Corrupt("artifact record: its app is not an app id".into())
                })?,
            },
            _ => {
                return Err(StorageError::Corrupt(
                    "artifact record: its source does not match its lease, turn and app".into(),
                ))
            }
        };
        if self.version == 0 {
            return Err(StorageError::Corrupt(
                "artifact record: versions start at 1".into(),
            ));
        }
        Ok(ArtifactRecord {
            id: ArtifactId::parse(&self.id).map_err(corrupt)?,
            version: self.version,
            source,
            name: ArtifactName::new(self.name).map_err(corrupt)?,
            file: PublishedFile::new(
                Sha256Digest::parse(&self.digest).map_err(corrupt)?,
                MediaType::parse(&self.media_type).map_err(corrupt)?,
                self.size,
            )
            .map_err(corrupt)?,
            actor: self.actor.decode()?,
            recorded_at_ms: self.recorded_at_ms,
            replaced: self
                .replaced
                .map(ArtifactReplacement::from_overridden)
                .transpose()
                .map_err(corrupt)?,
            request: match self.request {
                Some(request) if request.is_empty() => {
                    return Err(StorageError::Corrupt(
                        "artifact record: its request is empty".into(),
                    ))
                }
                request => request.map(Into::into),
            },
            comment: self
                .comment
                .as_deref()
                .map(ArtifactId::parse)
                .transpose()
                .map_err(corrupt)?,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WireReceipt {
    principal: String,
    request: String,
    id: String,
    version: u32,
}
impl From<&ArtifactReceipt> for WireReceipt {
    fn from(value: &ArtifactReceipt) -> Self {
        Self {
            principal: value.principal.to_string(),
            request: value.request.to_string(),
            id: value.recorded.id.to_string(),
            version: value.recorded.version,
        }
    }
}
impl WireReceipt {
    pub(super) fn decode(self) -> Result<ArtifactReceipt, StorageError> {
        if self.principal.is_empty() || self.request.is_empty() || self.version == 0 {
            return Err(StorageError::Corrupt(
                "artifact receipt: a key part is empty or its version is 0".into(),
            ));
        }
        Ok(ArtifactReceipt {
            principal: self.principal.into(),
            request: self.request.into(),
            recorded: ArtifactRecorded {
                id: ArtifactId::parse(&self.id).map_err(corrupt)?,
                version: self.version,
            },
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WireArtifactFile {
    digest: String,
    media_type: String,
    size: u64,
}
impl From<&PublishedFile> for WireArtifactFile {
    fn from(value: &PublishedFile) -> Self {
        Self {
            digest: value.digest().to_string(),
            media_type: value.media_type().as_str().into(),
            size: value.size(),
        }
    }
}
impl WireArtifactFile {
    pub(super) fn decode(self) -> Result<PublishedFile, StorageError> {
        PublishedFile::new(
            Sha256Digest::parse(&self.digest).map_err(corrupt)?,
            MediaType::parse(&self.media_type).map_err(corrupt)?,
            self.size,
        )
        .map_err(corrupt)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WireArtifactRemoval {
    artifact: String,
    actor: Actor,
}
impl WireArtifactRemoval {
    pub(super) fn new(artifact: &ArtifactId, actor: &ActionContext) -> Self {
        Self {
            artifact: artifact.to_string(),
            actor: actor.into(),
        }
    }
    pub(super) fn decode(self) -> Result<(ArtifactId, ActionContext), StorageError> {
        Ok((
            ArtifactId::parse(&self.artifact).map_err(corrupt)?,
            self.actor.decode()?,
        ))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WireArtifactComments {
    artifact: String,
}
impl WireArtifactComments {
    pub(super) fn new(artifact: &ArtifactId) -> Self {
        Self {
            artifact: artifact.to_string(),
        }
    }
    pub(super) fn decode(self) -> Result<ArtifactId, StorageError> {
        ArtifactId::parse(&self.artifact).map_err(corrupt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::agent_execution::{
        permissions::ActionContext,
        sessions::{CurrentLease, LeaseRecord, ProviderContext, SessionChange, SessionSnapshot},
    };
    use crate::domain::agent_execution::leases::{
        AgentWork, EnvironmentRef, LeaseDeadline, LeaseGrants, LeaseRevision, LeaseTerms,
        LeaseWork, SandboxProfile,
    };
    use crate::infrastructure::session_storage::snapshot::{
        checkpoint::{history_fixture, Snapshot, SnapshotRef},
        decode::preflight_checkpoint,
        semantic::{decode_batch, encode_batch},
    };

    const DIGEST: &str = "sha256:00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff";

    fn actor() -> ActionContext {
        ActionContext::new("person", "desktop", "send").unwrap()
    }
    fn issued() -> LeaseRecord {
        LeaseRecord::Issued {
            lease: LeaseId::new("lease-1").unwrap(),
            revision: LeaseRevision::FIRST,
            terms: LeaseTerms {
                environment: EnvironmentRef::Here,
                work: LeaseWork::Agent(AgentWork::new("claude", "sonnet").unwrap()),
                sandbox: SandboxProfile::HarnessDefault,
                grants: LeaseGrants::Opening,
                deadline: LeaseDeadline::UntilEnded,
            },
            actor: actor(),
        }
    }
    fn numbered(index: usize) -> ArtifactId {
        let mut bytes = [0x5a; 16];
        bytes[..8].copy_from_slice(&(index as u64).to_be_bytes());
        ArtifactId::from_bytes(bytes)
    }
    fn artifact(name: &str, turn: Option<&str>) -> ArtifactRecord {
        ArtifactRecord {
            id: ArtifactId::from_bytes([3; 16]),
            version: 1,
            source: ArtifactSource::Lease {
                lease: LeaseId::new("lease-1").unwrap(),
                turn: turn.map(|turn| ExecutionId::new(turn).unwrap()),
            },
            recorded_at_ms: 1_700_000_000_000,
            name: ArtifactName::new(name).unwrap(),
            file: PublishedFile::new(
                Sha256Digest::parse(DIGEST).unwrap(),
                MediaType::parse("text/plain").unwrap(),
                12,
            )
            .unwrap(),
            actor: actor(),
            replaced: None,
            request: None,
            comment: None,
        }
    }
    fn with_artifacts(artifacts: Vec<ArtifactRecord>) -> SessionSnapshot {
        let mut snapshot = history_fixture(1);
        snapshot.lease = Some(CurrentLease::apply(None, &issued()).unwrap());
        snapshot.artifacts = artifacts
            .into_iter()
            .enumerate()
            .map(|(index, record)| ArtifactRecord {
                id: numbered(index),
                ..record
            })
            .collect();
        snapshot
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
    fn field(record: &ArtifactRecord, key: &str, value: serde_json::Value) -> String {
        let mut wire = serde_json::to_value(WireArtifact::from(record)).unwrap();
        wire[key] = value;
        serde_json::json!({
            "schemaVersion": StorageError::SCHEMA_VERSION,
            "changes": [{ "Artifact": wire }]
        })
        .to_string()
    }

    #[test]
    fn an_artifact_record_round_trips_through_the_semantic_stream() {
        let mut written = artifact("written.md", None);
        written.source = ArtifactSource::Person;
        written.version = 7;
        let mut saved = artifact("sheet.md", None);
        saved.source = ArtifactSource::App {
            app: ExtensionAppId::new("student-workspace").unwrap(),
        };
        for record in [
            artifact("report.pdf", Some("input-0")),
            artifact("é.txt", None),
            written,
            saved,
        ] {
            let encoded = encode_batch(&[SessionChange::Artifact(record.clone())]).unwrap();
            let decoded = decode_batch(&encoded, &ProviderContext::Absent).unwrap();
            assert_eq!(decoded, vec![SessionChange::Artifact(record)]);
        }
    }

    #[test]
    fn a_stored_value_its_rule_refuses_is_corrupt() {
        let record = artifact("report.pdf", None);
        for (key, value) in [
            ("id", serde_json::json!("ABAB")),
            ("version", serde_json::json!(0)),
            ("source", serde_json::json!("person")),
            ("source", serde_json::json!("robot")),
            ("source", serde_json::json!("app")),
            ("app", serde_json::json!("student-workspace")),
            ("lease", serde_json::json!("not a lease")),
            ("turn", serde_json::json!("")),
            ("name", serde_json::json!("a/b")),
            ("digest", serde_json::json!("sha256:00")),
            ("media_type", serde_json::json!("Text/Plain")),
            ("size", serde_json::json!(0)),
            (
                "actor",
                serde_json::json!({"principal_id": "", "surface_id": "s", "request_id": "r"}),
            ),
        ] {
            let batch = field(&record, key, value);
            assert!(
                matches!(
                    decode_batch(batch.as_bytes(), &ProviderContext::Absent),
                    Err(StorageError::Corrupt(_))
                ),
                "{key}"
            );
        }
    }

    #[test]
    fn artifact_text_past_its_bound_is_refused_before_it_is_read() {
        let record = artifact("report.pdf", None);
        for (key, length) in [
            ("id", ArtifactId::TEXT_BYTES),
            ("lease", LeaseId::MAX_BYTES),
            ("turn", ExecutionId::MAX_BYTES),
            ("app", nessa_types::app_identity::MAX_EXTENSION_APP_ID_BYTES),
            ("name", ArtifactName::MAX_BYTES),
            ("digest", DIGEST.len()),
            ("media_type", MediaType::MAX_BYTES),
        ] {
            let batch = field(&record, key, serde_json::json!("a".repeat(length + 1)));
            let refused = decode_batch(batch.as_bytes(), &ProviderContext::Absent).unwrap_err();
            assert!(
                matches!(&refused, StorageError::Corrupt(message) if message.contains("decoded string limit")),
                "{key}: {refused:?}"
            );
        }
        let batch = field(&record, "extra", serde_json::json!(1));
        assert!(matches!(
            decode_batch(batch.as_bytes(), &ProviderContext::Absent),
            Err(StorageError::Corrupt(message)) if message.contains("unknown field for its schema")
        ));
    }

    #[test]
    fn a_checkpoint_without_artifacts_is_written_and_read_as_before_artifacts_existed() {
        let snapshot = history_fixture(1);
        let text = checkpoint(&snapshot);
        assert!(!text.contains("artifacts"));
        assert_eq!(decode(&text).unwrap().artifacts, Vec::new());
    }

    #[test]
    fn a_checkpoint_keeps_its_artifacts_in_order() {
        let snapshot = with_artifacts(vec![
            artifact("first.txt", Some("input-0")),
            artifact("second.txt", None),
        ]);
        assert_eq!(decode(&checkpoint(&snapshot)).unwrap(), snapshot);
    }

    #[test]
    fn a_checkpoint_past_the_conversation_bound_is_refused_before_it_is_built() {
        let names = |count: usize| {
            (0..count)
                .map(|index| artifact(&format!("a-{index}.txt"), None))
                .collect::<Vec<_>>()
        };
        let snapshot = with_artifacts(names(ArtifactRecord::MAX_PER_CONVERSATION + 1));
        assert!(matches!(
            decode(&checkpoint(&snapshot)),
            Err(StorageError::Corrupt(message)) if message.contains("collection exceeds decoding limit")
        ));
        let full = with_artifacts(names(ArtifactRecord::MAX_PER_CONVERSATION));
        assert_eq!(decode(&checkpoint(&full)).unwrap(), full);
    }

    #[test]
    fn a_checkpoint_artifact_naming_a_turn_never_accepted_is_corrupt() {
        let snapshot = with_artifacts(vec![artifact("a.txt", Some("never"))]);
        assert!(matches!(
            decode(&checkpoint(&snapshot)),
            Err(StorageError::Corrupt(_))
        ));
    }

    #[test]
    fn a_removal_and_a_release_round_trip_through_the_semantic_stream() {
        let record = artifact("report.pdf", None);
        let file = record.file;
        let changes = vec![
            SessionChange::ArtifactRemoved {
                artifact: record.id,
                actor: actor(),
            },
            SessionChange::ArtifactReleased(file),
            SessionChange::ArtifactCommentsRemoved(record.id),
        ];
        let encoded = encode_batch(&changes).unwrap();
        assert_eq!(
            decode_batch(&encoded, &ProviderContext::Absent).unwrap(),
            changes
        );
    }

    #[test]
    fn a_checkpoint_keeps_the_files_still_owed_a_release() {
        let mut snapshot = with_artifacts(Vec::new());
        assert!(!checkpoint(&snapshot).contains("unreleased"));
        snapshot.unreleased = vec![artifact("a.txt", None).file];
        assert_eq!(decode(&checkpoint(&snapshot)).unwrap(), snapshot);
        snapshot.unreleased.push(artifact("a.txt", None).file);
        assert!(matches!(
            decode(&checkpoint(&snapshot)),
            Err(StorageError::Corrupt(_))
        ));
        snapshot.unreleased =
            vec![artifact("a.txt", None).file; ArtifactRecord::MAX_PER_CONVERSATION + 1];
        assert!(matches!(
            decode(&checkpoint(&snapshot)),
            Err(StorageError::Corrupt(message)) if message.contains("collection exceeds decoding limit")
        ));
    }

    #[test]
    fn a_checkpoint_keeps_the_artifacts_whose_comments_are_owed() {
        let mut snapshot = with_artifacts(Vec::new());
        assert!(!checkpoint(&snapshot).contains("comments_owed"));
        snapshot.comments_owed = vec![numbered(1), numbered(2)];
        assert_eq!(decode(&checkpoint(&snapshot)).unwrap(), snapshot);
        snapshot.comments_owed.push(numbered(1));
        assert!(matches!(
            decode(&checkpoint(&snapshot)),
            Err(StorageError::Corrupt(_))
        ));
        snapshot.comments_owed = (0..=ArtifactRecord::MAX_PER_CONVERSATION)
            .map(numbered)
            .collect();
        assert!(matches!(
            decode(&checkpoint(&snapshot)),
            Err(StorageError::Corrupt(message)) if message.contains("collection exceeds decoding limit")
        ));
        let mut text = serde_json::to_value(SnapshotRef(&with_artifacts(Vec::new()))).unwrap();
        text["comments_owed"] = serde_json::json!(["not-an-id"]);
        assert!(matches!(
            decode(&text.to_string()),
            Err(StorageError::Corrupt(_))
        ));
    }

    #[test]
    fn a_replacement_its_request_and_its_comment_round_trip_through_the_semantic_stream() {
        let mut record = artifact("plan.md", None);
        record.version = 3;
        record.replaced = Some(ArtifactReplacement::from_overridden(vec![0, 2]).unwrap());
        record.request = Some("call-1".into());
        record.comment = Some(numbered(7));
        let encoded = encode_batch(&[SessionChange::Artifact(record.clone())]).unwrap();
        let decoded = decode_batch(&encoded, &ProviderContext::Absent).unwrap();
        assert_eq!(decoded, vec![SessionChange::Artifact(record.clone())]);
        for (key, value) in [
            ("replaced", serde_json::json!([2, 1])),
            ("request", serde_json::json!("")),
            ("comment", serde_json::json!("not-a-thread")),
        ] {
            let batch = field(&record, key, value);
            assert!(
                matches!(
                    decode_batch(batch.as_bytes(), &ProviderContext::Absent),
                    Err(StorageError::Corrupt(_))
                ),
                "{key}"
            );
        }
    }

    #[test]
    fn a_checkpoint_keeps_its_receipts_once_each() {
        let mut snapshot = with_artifacts(vec![artifact("plan.md", None)]);
        assert!(!checkpoint(&snapshot).contains("receipts"));
        let receipt = |request: &str| ArtifactReceipt {
            principal: "person".into(),
            request: request.into(),
            recorded: ArtifactRecorded {
                id: numbered(0),
                version: 1,
            },
        };
        snapshot.receipts = vec![receipt("r-1"), receipt("r-2")];
        assert_eq!(decode(&checkpoint(&snapshot)).unwrap(), snapshot);
        snapshot.receipts.push(receipt("r-1"));
        assert!(matches!(
            decode(&checkpoint(&snapshot)),
            Err(StorageError::Corrupt(_))
        ));
    }
}
