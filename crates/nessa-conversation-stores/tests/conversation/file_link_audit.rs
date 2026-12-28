use super::*;
use nessa_agent_domain::{
    agent_execution::prompts::UploadedFileReference,
    common::value_objects::{MediaType, Sha256Digest},
};
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_local_storage::{open, OpenMode};
use serde_json::Value;
use std::{io::Write, path::Path};

fn linked(paths: &[&str], observed_at_ms: u64) -> ConversationFileLinkAuditRecord {
    ConversationFileLinkAuditRecord {
        conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        organization_id: OrganizationId::new("org").unwrap(),
        execution_id: "execution-1".into(),
        paths: paths.iter().map(|path| (*path).to_string()).collect(),
        before: ConversationFileLinkState::NotNamed,
        after: ConversationFileLinkState::Named,
        cause: ConversationFileLinkCause::CallerSubmitted,
        initiator_principal_id: PrincipalId::new("owner").unwrap(),
        initiator_surface_id: "panel".into(),
        observed_at_ms,
    }
}

fn sole_record(directory: &std::path::Path) -> Value {
    let mut entries: Vec<_> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(entries.len(), 1, "{entries:?}");
    serde_json::from_slice(&std::fs::read(entries.pop().unwrap()).unwrap()).unwrap()
}

#[tokio::test]
async fn a_record_names_every_path_its_submission_and_who_pointed_the_agent_there() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("file-links");
    let audit = DurableConversationFileLinkAudit::new(directory.clone()).unwrap();

    audit
        .record(linked(
            &["/Users/ada/report (final).pdf", "/tmp/отчёт.pdf"],
            110,
        ))
        .await
        .unwrap();

    let stored = sole_record(&directory);
    assert_eq!(stored["kind"], "conversation_files_named");
    assert_eq!(
        stored["target"]["conversationId"],
        "00000000-0000-4000-8000-000000000001"
    );
    assert_eq!(stored["target"]["organizationId"], "org");
    assert_eq!(stored["target"]["executionId"], "execution-1");
    assert_eq!(
        stored["target"]["paths"],
        serde_json::json!(["/Users/ada/report (final).pdf", "/tmp/отчёт.pdf"])
    );
    assert_eq!(stored["transition"]["before"], "not_named");
    assert_eq!(stored["transition"]["after"], "named");
    assert_eq!(stored["cause"], "caller_submitted");
    assert_eq!(stored["initiator"]["principalId"], "owner");
    assert_eq!(stored["initiator"]["surfaceId"], "panel");
    assert_eq!(stored["observedAtMs"], 110);
}

#[tokio::test]
async fn the_same_submission_reconciles_and_a_different_one_fails_closed() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("file-links");
    let audit = DurableConversationFileLinkAudit::new(directory.clone()).unwrap();

    audit.record(linked(&["/tmp/a.pdf"], 110)).await.unwrap();
    audit.record(linked(&["/tmp/a.pdf"], 120)).await.unwrap();
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
    assert_eq!(sole_record(&directory)["observedAtMs"], 110);

    for changed in [
        {
            let mut record = linked(&["/tmp/b.pdf"], 130);
            record.execution_id = "execution-1".into();
            record
        },
        {
            let mut record = linked(&["/tmp/a.pdf"], 130);
            record.initiator_principal_id = PrincipalId::new("someone-else").unwrap();
            record
        },
        {
            let mut record = linked(&["/tmp/a.pdf"], 130);
            record.initiator_surface_id = "another-surface".into();
            record
        },
    ] {
        assert!(matches!(
            audit.record(changed).await,
            Err(ConversationError::Audit)
        ));
    }
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);

    let mut other = linked(&["/tmp/a.pdf"], 140);
    other.execution_id = "execution-2".into();
    audit.record(other).await.unwrap();
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 2);
}

#[tokio::test]
async fn a_submission_identity_is_hashed_rather_than_spelled_into_a_file_name() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("file-links");
    let audit = DurableConversationFileLinkAudit::new(directory.clone()).unwrap();

    let mut record = linked(&["/tmp/a.pdf"], 110);
    record.execution_id = "../../escaped/x\u{0}/y".into();
    audit.record(record).await.unwrap();

    let name = std::fs::read_dir(&directory)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name();
    let name = name.to_str().unwrap();
    assert!(
        name.starts_with("conversation-files-00000000-0000-4000-8000-000000000001-"),
        "{name}"
    );
    assert!(
        name.strip_suffix(".json")
            .unwrap()
            .rsplit('-')
            .next()
            .unwrap()
            .chars()
            .all(|character| character.is_ascii_hexdigit()),
        "{name}"
    );
    assert_eq!(
        sole_record(&directory)["target"]["executionId"],
        "../../escaped/x\u{0}/y"
    );
}

#[test]
fn stored_evidence_answers_absent_agrees_or_refuses_and_never_guesses() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path();
    let put = |path: &Path, bytes: &[u8]| {
        open(path, OpenMode::CreateNew)
            .unwrap()
            .write_all(bytes)
            .unwrap();
    };
    let value = serde_json::json!({"recordId": "r", "target": {"paths": ["/tmp/a.pdf"]}, "observedAtMs": 110});

    let missing = directory.join("missing.json");
    assert!(matches!(
        stored_evidence(&missing, &value, "r", MAX_RECORD_BYTES),
        Ok(Stored::Absent)
    ));

    let same = directory.join("same.json");
    let mut later = value.clone();
    later["observedAtMs"] = serde_json::json!(999);
    put(&same, &serde_json::to_vec(&later).unwrap());
    assert!(matches!(
        stored_evidence(&same, &value, "r", MAX_RECORD_BYTES),
        Ok(Stored::Agrees)
    ));

    let other = directory.join("other.json");
    let mut different = value.clone();
    different["target"]["paths"] = serde_json::json!(["/tmp/b.pdf"]);
    put(&other, &serde_json::to_vec(&different).unwrap());
    assert!(matches!(
        stored_evidence(&other, &value, "r", MAX_RECORD_BYTES),
        Err(ConversationError::Audit)
    ));

    let junk = directory.join("junk.json");
    put(&junk, b"not json at all");
    assert!(matches!(
        stored_evidence(&junk, &value, "r", MAX_RECORD_BYTES),
        Err(ConversationError::Audit)
    ));
    let huge = directory.join("huge.json");
    put(&huge, &[b'x'; MAX_RECORD_BYTES + 1]);
    assert!(matches!(
        stored_evidence(&huge, &value, "r", MAX_RECORD_BYTES),
        Err(ConversationError::Audit)
    ));

    let folder = directory.join("folder.json");
    std::fs::create_dir(&folder).unwrap();
    assert!(matches!(
        stored_evidence(&folder, &value, "r", MAX_RECORD_BYTES),
        Err(ConversationError::Audit)
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_writers_of_one_submission_leave_exactly_one_record() {
    for attempt in 0..32 {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("file-links");
        let audit =
            std::sync::Arc::new(DurableConversationFileLinkAudit::new(directory.clone()).unwrap());

        let gate = std::sync::Arc::new(tokio::sync::Barrier::new(8));
        let mut writing = Vec::new();
        for observed in 0..8 {
            let audit = audit.clone();
            let gate = gate.clone();
            writing.push(tokio::spawn(async move {
                gate.wait().await;
                audit.record(linked(&["/tmp/a.pdf"], 100 + observed)).await
            }));
        }
        for finished in futures_util::future::join_all(writing).await {
            finished.unwrap().unwrap_or_else(|error| {
                panic!("attempt {attempt}: agreeing writers all succeed: {error:?}")
            });
        }
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);

        let mut other = linked(&["/tmp/b.pdf"], 200);
        other.execution_id = "execution-1".into();
        assert!(matches!(
            audit.record(other).await,
            Err(ConversationError::Audit)
        ));
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_of_two_disagreeing_writers_is_refused_rather_than_overwriting() {
    for attempt in 0..32 {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("file-links");
        let audit =
            std::sync::Arc::new(DurableConversationFileLinkAudit::new(directory.clone()).unwrap());
        let gate = std::sync::Arc::new(tokio::sync::Barrier::new(2));

        let mut racing = Vec::new();
        for path in ["/tmp/a.pdf", "/tmp/b.pdf"] {
            let audit = audit.clone();
            let gate = gate.clone();
            racing.push(tokio::spawn(async move {
                gate.wait().await;
                audit.record(linked(&[path], 110)).await
            }));
        }
        let results: Vec<_> = futures_util::future::join_all(racing)
            .await
            .into_iter()
            .map(|joined| joined.unwrap())
            .collect();

        let refused = results.iter().filter(|result| result.is_err()).count();
        assert_eq!(
            refused, 1,
            "attempt {attempt}: {refused} of two disagreeing writers were refused"
        );
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
        let stored = sole_record(&directory);
        let paths = stored["target"]["paths"].as_array().unwrap();
        assert_eq!(paths.len(), 1);
        assert!(
            ["/tmp/a.pdf", "/tmp/b.pdf"].contains(&paths[0].as_str().unwrap()),
            "{stored}"
        );
    }
}

#[tokio::test]
async fn a_directory_that_cannot_be_written_is_a_visible_audit_failure() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("file-links");
    let audit = DurableConversationFileLinkAudit::new(directory.clone()).unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    assert!(matches!(
        audit.record(linked(&["/tmp/a.pdf"], 110)).await,
        Err(ConversationError::Audit)
    ));
}

#[tokio::test]
async fn spec_devrun_010_files_of_a_message_are_told_once_without_their_names() {
    let root = tempfile::tempdir().unwrap();
    let audit = DurableConversationFileLinkAudit::new(root.path().join("file-links")).unwrap();
    let file = UploadedFileReference::new(
        Sha256Digest::from_bytes([7; 32]),
        MediaType::parse("text/plain").unwrap(),
        5,
        "salaries.txt".into(),
    )
    .unwrap();
    let step = |stage, failure| InputFileAudit {
        conversation: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        organization: OrganizationId::new("org").unwrap(),
        execution: "execution-1".into(),
        lease: None,
        attempt: "attempt-1".into(),
        file: file.clone(),
        stage,
        destination: Some("/work/salaries.txt".into()),
        delivered: false,
        failure,
        initiator: None,
        observed_at_ms: 110,
    };
    let steps = [
        (InputFileStage::Submitted, None, "submitted"),
        (InputFileStage::Asked, None, "delivery_requested"),
        (InputFileStage::Confirmed, None, "delivered"),
        (
            InputFileStage::Failed,
            Some(UserFileError::Occupied),
            "delivery_failed",
        ),
        (
            InputFileStage::Cancelled,
            Some(UserFileError::Cancelled),
            "delivery_cancelled",
        ),
        (
            InputFileStage::Uncertain,
            Some(UserFileError::Uncertain),
            "delivery_unconfirmed",
        ),
    ];
    let told = nessa_telemetry::testing::told_lines_in(async {
        for _ in 0..2 {
            let named = linked(&["/Users/ada/report.pdf", "/tmp/plan.md"], 110);
            audit.record(named).await.unwrap();
        }
        for (stage, failure, _) in steps {
            audit.record_input(step(stage, failure)).await.unwrap();
            audit.record_input(step(stage, failure)).await.unwrap();
        }
    })
    .await;
    let of = "conversation=00000000-0000-4000-8000-000000000001 turn=execution-1";
    let mut expected = vec![format!("conversation.files_named {of} files=2")];
    expected.extend(steps.map(|(_, failure, name)| {
        let failure = failure.map_or(String::new(), |failure| {
            format!(" failure={}", not_delivered(failure))
        });
        let delivery = match name {
            "submitted" => "",
            _ => " delivery=attempt-1",
        };
        format!("message_file.{name} {of}{delivery}{failure}")
    }));
    assert_eq!(told, expected);
}
