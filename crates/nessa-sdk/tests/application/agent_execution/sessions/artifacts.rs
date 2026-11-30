//! Artifact records: the values one holds, the one rule a record is committed
//! and read back under, and the fold that appends it and takes it back.

use super::super::test_support::{record_log, snapshot, text, turn};
use super::*;
use crate::application::agent_execution::sessions::{
    records::continuation::Continuation, retained, CurrentLease, LeaseRecord, SessionChange,
};
use crate::domain::agent_execution::leases::{
    AgentWork, CommandExit, CommandOutput, CommandTerms, CommandWork, EnvironmentRef,
    LeaseDeadline, LeaseEndCause, LeaseGrants, LeaseRefusal, LeaseRevision, LeaseTerms, LeaseWork,
    SandboxProfile,
};

const DIGEST: &str = "sha256:00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff00ff";

fn actor(request: &str) -> ActionContext {
    ActionContext::new("person", "desktop", request).unwrap()
}
fn terms() -> LeaseTerms {
    LeaseTerms {
        environment: EnvironmentRef::Here,
        work: LeaseWork::Agent(AgentWork::new("claude", "sonnet").unwrap()),
        sandbox: SandboxProfile::HarnessDefault,
        grants: LeaseGrants::Opening,
        deadline: LeaseDeadline::UntilEnded,
    }
}
fn issued(lease: &str) -> LeaseRecord {
    LeaseRecord::Issued {
        lease: LeaseId::new(lease).unwrap(),
        revision: LeaseRevision::FIRST,
        terms: terms(),
        actor: actor("send"),
    }
}
fn file(size: u64) -> Result<PublishedFile, ArtifactValueError> {
    PublishedFile::new(
        Sha256Digest::parse(DIGEST).unwrap(),
        MediaType::parse("text/plain").unwrap(),
        size,
    )
}
fn artifact(lease: &str, turn: Option<&str>) -> ArtifactRecord {
    ArtifactRecord {
        lease: LeaseId::new(lease).unwrap(),
        turn: turn.map(|turn| ExecutionId::new(turn).unwrap()),
        name: ArtifactName::new("report.pdf").unwrap(),
        file: file(12).unwrap(),
        actor: actor("send"),
    }
}
fn fold(records: &[LeaseRecord]) -> Option<CurrentLease> {
    let mut current = None;
    for record in records {
        current = Some(CurrentLease::apply(current.as_ref(), record).unwrap());
    }
    current
}
/// A conversation with one accepted turn, `turn-1`, under `lease`.
fn under(lease: Option<CurrentLease>) -> SessionSnapshot {
    let mut snapshot = snapshot(vec![turn("turn-1", text(), Vec::new())]);
    snapshot.lease = lease;
    snapshot
}
fn known(snapshot: &SessionSnapshot) -> impl Fn(&ExecutionId) -> Option<ActionContext> + '_ {
    |turn| {
        snapshot
            .invocations
            .iter()
            .find(|invocation| &invocation.request.execution_id == turn)
            .map(|invocation| invocation.actor.clone())
    }
}

#[test]
fn an_artifact_name_is_a_one_line_file_name() {
    let longest = "é".repeat(ArtifactName::MAX_BYTES / 2);
    for accepted in ["report.pdf", "..", " spaced name ", longest.as_str()] {
        assert_eq!(ArtifactName::new(accepted).unwrap().as_str(), accepted);
    }
    let too_long = "x".repeat(ArtifactName::MAX_BYTES + 1);
    for refused in [
        "",
        "a/b",
        "/",
        "nul\0",
        "tab\t",
        "line\n",
        "\u{7f}",
        "\u{85}",
        too_long.as_str(),
    ] {
        assert_eq!(
            ArtifactName::new(refused),
            Err(ArtifactValueError::Name),
            "{refused:?}"
        );
    }
}

#[test]
fn a_published_file_is_one_byte_to_its_bound() {
    for size in [1, PublishedFile::MAX_BYTES] {
        let file = file(size).unwrap();
        assert_eq!(file.size(), size);
        assert_eq!(file.digest().to_string(), DIGEST);
        assert_eq!(file.media_type().as_str(), "text/plain");
    }
    for size in [0, PublishedFile::MAX_BYTES + 1] {
        assert_eq!(file(size), Err(ArtifactValueError::Size));
    }
    let messages = [ArtifactValueError::Name, ArtifactValueError::Size].map(|e| e.to_string());
    assert_ne!(messages[0], messages[1]);
    assert!(messages[0].contains("255") && messages[1].contains("67108864"));
}

#[test]
fn a_record_under_the_live_lease_its_issuer_asked_for_is_admitted() {
    let snapshot = under(fold(&[issued("lease-1")]));
    for record in [
        artifact("lease-1", Some("turn-1")),
        artifact("lease-1", None),
    ] {
        assert_eq!(record.admit(&snapshot, known(&snapshot)), Ok(()));
        assert_eq!(record.admit_saved(&snapshot, known(&snapshot)), Ok(()));
    }
}

/// The person `turn-1` was for, asking with a request of their own: a file
/// the agent asked to publish during their turn.
fn asked_in_turn(turn: Option<&str>, principal: &str, surface: &str) -> ArtifactRecord {
    ArtifactRecord {
        actor: ActionContext::new(principal, surface, "call-7").unwrap(),
        ..artifact("lease-1", turn)
    }
}

#[test]
fn a_record_its_turns_person_asked_for_under_the_live_lease_is_admitted_and_nobody_elses() {
    let mut snapshot = under(fold(&[issued("lease-1")]));
    let theirs = asked_in_turn(Some("turn-1"), "user", "test");
    assert_eq!(theirs.admit(&snapshot, known(&snapshot)), Ok(()));
    assert_eq!(theirs.admit_saved(&snapshot, known(&snapshot)), Ok(()));
    snapshot.artifacts = vec![theirs];
    assert_eq!(validate_saved(&snapshot), Ok(()));

    for record in [
        // Named for no turn: only the issuer may be its actor.
        asked_in_turn(None, "user", "test"),
        asked_in_turn(Some("turn-1"), "someone", "test"),
        asked_in_turn(Some("turn-1"), "user", "elsewhere"),
    ] {
        let mut snapshot = under(fold(&[issued("lease-1")]));
        assert_eq!(
            record.admit(&snapshot, known(&snapshot)),
            Err(ArtifactRefusal::NotThisLease),
            "{record:?}"
        );
        snapshot.artifacts = vec![record];
        assert!(validate_saved(&snapshot).is_err());
    }
}

#[test]
fn a_record_that_is_not_the_live_lease_s_is_refused() {
    let ending = LeaseRecord::Ending {
        lease: LeaseId::new("lease-1").unwrap(),
        cause: LeaseEndCause::Closed,
        actor: None,
    };
    let refused = LeaseRecord::Refused {
        lease: LeaseId::new("lease-1").unwrap(),
        revision: LeaseRevision::FIRST,
        terms: terms(),
        refusal: LeaseRefusal::SandboxUnavailable,
        actor: actor("send"),
    };
    let mut other_actor = artifact("lease-1", None);
    other_actor.actor = actor("other");
    for (lease, record) in [
        (None, artifact("lease-1", None)),
        (fold(&[refused]), artifact("lease-1", None)),
        (fold(&[issued("lease-2")]), artifact("lease-1", None)),
        (
            fold(&[issued("lease-1"), ending]),
            artifact("lease-1", None),
        ),
        (fold(&[issued("lease-1")]), other_actor),
    ] {
        let snapshot = under(lease);
        assert_eq!(
            record.admit(&snapshot, known(&snapshot)),
            Err(ArtifactRefusal::NotThisLease)
        );
        assert!(matches!(
            record.admit_saved(&snapshot, known(&snapshot)),
            Err(StorageError::Corrupt(message)) if message.contains("not the latest live one")
        ));
    }
}

#[test]
fn a_record_under_an_unreadable_lease_is_refused_but_read_back_as_written() {
    let snapshot = under(fold(&[
        issued("lease-1"),
        LeaseRecord::Unreadable {
            kind: "paused".into(),
            body: "{}".into(),
        },
    ]));
    let record = artifact("lease-1", None);
    assert_eq!(
        record.admit(&snapshot, known(&snapshot)),
        Err(ArtifactRefusal::LeaseUnreadable)
    );
    assert_eq!(record.admit_saved(&snapshot, known(&snapshot)), Ok(()));
}

#[test]
fn a_record_naming_a_turn_never_accepted_is_refused() {
    let snapshot = under(fold(&[issued("lease-1")]));
    let record = artifact("lease-1", Some("never"));
    assert_eq!(
        record.admit(&snapshot, known(&snapshot)),
        Err(ArtifactRefusal::UnknownTurn)
    );
    assert!(record.admit_saved(&snapshot, known(&snapshot)).is_err());
}

#[test]
fn a_full_conversation_refuses_another_rather_than_dropping_one() {
    let mut snapshot = under(fold(&[issued("lease-1")]));
    snapshot.artifacts = vec![artifact("lease-1", None); ArtifactRecord::MAX_PER_CONVERSATION];
    assert_eq!(
        artifact("lease-1", None).admit(&snapshot, known(&snapshot)),
        Err(ArtifactRefusal::Full)
    );
    assert_eq!(validate_saved(&snapshot), Ok(()));
    snapshot.artifacts.push(artifact("lease-1", None));
    assert!(matches!(
        validate_saved(&snapshot),
        Err(StorageError::Corrupt(_))
    ));
}

#[test]
fn a_saved_artifact_must_name_a_turn_the_conversation_accepted() {
    let mut snapshot = under(None);
    snapshot.artifacts = vec![artifact("lease-1", Some("turn-1")), artifact("old", None)];
    assert_eq!(validate_saved(&snapshot), Ok(()));
    snapshot.artifacts.push(artifact("lease-1", Some("never")));
    assert!(matches!(
        validate_saved(&snapshot),
        Err(StorageError::Corrupt(message)) if message.contains("did not accept")
    ));
}

#[test]
fn a_saved_artifact_under_the_latest_lease_must_be_its_issuer_s() {
    let mut snapshot = under(fold(&[issued("lease-1")]));
    snapshot.artifacts = vec![artifact("lease-1", None), artifact("earlier", None)];
    assert_eq!(validate_saved(&snapshot), Ok(()));
    let mut other_actor = artifact("lease-1", None);
    other_actor.actor = actor("other");
    snapshot.artifacts.push(other_actor);
    assert!(matches!(
        validate_saved(&snapshot),
        Err(StorageError::Corrupt(message)) if message.contains("not the latest live one")
    ));

    let refused = LeaseRecord::Refused {
        lease: LeaseId::new("lease-1").unwrap(),
        revision: LeaseRevision::FIRST,
        terms: terms(),
        refusal: LeaseRefusal::SandboxUnavailable,
        actor: actor("send"),
    };
    let mut snapshot = under(fold(&[refused]));
    snapshot.artifacts = vec![artifact("earlier", None)];
    assert_eq!(validate_saved(&snapshot), Ok(()));
    snapshot.artifacts.push(artifact("lease-1", None));
    assert!(validate_saved(&snapshot).is_err());
}

#[test]
fn every_refusal_explains_itself() {
    let messages: std::collections::HashSet<String> = [
        ArtifactRefusal::Full,
        ArtifactRefusal::NotThisLease,
        ArtifactRefusal::LeaseUnreadable,
        ArtifactRefusal::UnknownTurn,
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(messages.len(), 4);
}

/// The fold appends an admitted record and accounts its bytes; a unit that
/// fails after it takes the record and its bytes back with it.
#[test]
fn the_fold_appends_an_artifact_and_a_failed_unit_takes_it_back() {
    let saved = under(None);
    let mut continuation = Continuation::empty();
    continuation.apply_unit(&record_log(&saved)).unwrap();
    continuation
        .apply_unit(&[SessionChange::Lease(issued("lease-1"))])
        .unwrap();
    let before = continuation.snapshot_bytes;

    let first = artifact("lease-1", Some("turn-1"));
    continuation
        .apply_unit(&[SessionChange::Artifact(first.clone())])
        .unwrap();
    let folded = continuation.snapshot.as_ref().unwrap();
    assert_eq!(folded.artifacts, vec![first.clone()]);
    assert_eq!(continuation.snapshot_bytes, retained::snapshot(folded));
    assert!(continuation.snapshot_bytes > before);
    let accounted = continuation.snapshot_bytes;

    // The second record is admitted and then taken back when the record
    // after it, under another lease, is refused.
    let refused = continuation.apply_unit(&[
        SessionChange::Artifact(artifact("lease-1", None)),
        SessionChange::Artifact(artifact("lease-2", None)),
    ]);
    assert!(matches!(refused, Err(StorageError::Corrupt(_))));
    let folded = continuation.snapshot.as_ref().unwrap();
    assert_eq!(folded.artifacts, vec![first]);
    assert_eq!(continuation.snapshot_bytes, accounted);
}

#[test]
fn a_removal_owes_its_files_and_a_failed_unit_takes_both_back() {
    let saved = under(None);
    let mut continuation = Continuation::empty();
    continuation.apply_unit(&record_log(&saved)).unwrap();
    continuation
        .apply_unit(&[SessionChange::Lease(issued("lease-1"))])
        .unwrap();
    let record = artifact("lease-1", Some("turn-1"));
    continuation
        .apply_unit(&[SessionChange::Artifact(record.clone())])
        .unwrap();

    let refused = continuation.apply_unit(&[
        SessionChange::ArtifactRemoved {
            file: record.file.clone(),
            actor: actor("unpublish"),
        },
        SessionChange::ArtifactReleased(record.file.clone()),
        SessionChange::ArtifactReleased(record.file.clone()),
    ]);
    assert!(
        matches!(refused, Err(StorageError::Corrupt(message)) if message.contains("no owed file"))
    );
    let folded = continuation.snapshot.as_ref().unwrap();
    assert_eq!(folded.artifacts, vec![record.clone()]);
    assert!(folded.unreleased.is_empty());
    assert_eq!(continuation.snapshot_bytes, retained::snapshot(folded));

    continuation
        .apply_unit(&[SessionChange::ArtifactRemoved {
            file: record.file.clone(),
            actor: actor("unpublish"),
        }])
        .unwrap();
    let folded = continuation.snapshot.as_ref().unwrap();
    assert!(folded.artifacts.is_empty());
    assert_eq!(folded.unreleased, vec![record.file.clone()]);
    assert_eq!(continuation.snapshot_bytes, retained::snapshot(folded));
    continuation
        .apply_unit(&[SessionChange::ArtifactReleased(record.file.clone())])
        .unwrap();
    let folded = continuation.snapshot.as_ref().unwrap();
    assert!(folded.unreleased.is_empty());
    assert_eq!(continuation.snapshot_bytes, retained::snapshot(folded));
}

#[test]
fn an_artifact_before_the_conversation_opened_is_corrupt() {
    let mut continuation = Continuation::empty();
    assert!(matches!(
        continuation.apply_unit(&[SessionChange::Artifact(artifact("lease-1", None))]),
        Err(StorageError::Corrupt(message)) if message.contains("precedes session open")
    ));
}

fn command_issued(command: &str, who: &str) -> LeaseRecord {
    LeaseRecord::CommandIssued {
        lease: LeaseId::new(command).unwrap(),
        parent: LeaseId::new("lease-1").unwrap(),
        terms: CommandTerms {
            environment: EnvironmentRef::Here,
            command: CommandWork::new(vec!["echo".into(), "hi".into()], None, 5_000).unwrap(),
            sandbox: SandboxProfile::None,
        },
        actor: actor(who),
    }
}

fn command_ended(command: &str) -> LeaseRecord {
    LeaseRecord::CommandEnded {
        lease: LeaseId::new(command).unwrap(),
        parent: LeaseId::new("lease-1").unwrap(),
        exit: CommandExit::Exited { code: 0 },
        output: CommandOutput::new(0, 0, 0, "", ""),
        cleanup: None,
    }
}

/// Row C12: a file may name a command running under the live agent lease,
/// and only the person that command runs for. Once the command ends, the
/// file is historical.
#[test]
fn a_file_may_name_a_command_running_under_the_live_lease() {
    let live = fold(&[issued("lease-1"), command_issued("command-1", "call-1")]).unwrap();
    let snapshot = under(Some(live));
    let mut named = artifact("command-1", Some("turn-1"));
    named.actor = actor("call-1");
    assert_eq!(named.admit(&snapshot, known(&snapshot)), Ok(()));

    let mut wrong_person = named.clone();
    wrong_person.actor = actor("someone-else");
    assert_eq!(
        wrong_person.admit(&snapshot, known(&snapshot)),
        Err(ArtifactRefusal::NotThisLease)
    );
    assert!(validate_saved(&{
        let mut saved = snapshot.clone();
        saved.artifacts.push(wrong_person);
        saved
    })
    .is_err());

    assert_eq!(
        artifact("command-2", Some("turn-1")).admit(&snapshot, known(&snapshot)),
        Err(ArtifactRefusal::NotThisLease)
    );

    let mut kept = snapshot.clone();
    kept.artifacts.push(named.clone());
    assert_eq!(validate_saved(&kept), Ok(()));

    let ended = fold(&[
        issued("lease-1"),
        command_issued("command-1", "call-1"),
        command_ended("command-1"),
    ])
    .unwrap();
    let after = under(Some(ended));
    assert_eq!(
        named.admit(&after, known(&after)),
        Err(ArtifactRefusal::NotThisLease)
    );
    let mut historical = after;
    historical.artifacts.push(named);
    assert_eq!(validate_saved(&historical), Ok(()));
}

fn named_bytes(name: &str, byte: u8) -> ArtifactRecord {
    ArtifactRecord {
        name: ArtifactName::new(name).unwrap(),
        file: PublishedFile::new(
            Sha256Digest::from_bytes([byte; 32]),
            MediaType::parse("text/markdown").unwrap(),
            1,
        )
        .unwrap(),
        ..artifact("lease-1", Some("turn-1"))
    }
}

#[test]
fn outputs_show_the_newest_record_of_each_name_in_the_order_those_were_made() {
    let plan_v1 = named_bytes("plan.md", 1);
    let shot = named_bytes("shot.png", 2);
    let plan_v2 = named_bytes("plan.md", 3);
    let records = vec![plan_v1.clone(), shot.clone(), plan_v2.clone()];
    assert_eq!(published_files(&records), [&shot, &plan_v2]);
    assert!(published_files(&[]).is_empty());
}

#[test]
fn the_same_bytes_count_as_recorded_only_while_they_are_their_names_newest() {
    let plan_v1 = named_bytes("plan.md", 1);
    let plan_v2 = named_bytes("plan.md", 2);
    assert!(!plan_v1.is_recorded_in(&[]));
    assert!(plan_v1.is_recorded_in(std::slice::from_ref(&plan_v1)));
    assert!(plan_v1.is_recorded_in(&[plan_v1.clone(), named_bytes("other.md", 9)]));
    assert!(!plan_v1.is_recorded_in(&[plan_v1.clone(), plan_v2.clone()]));
    assert!(plan_v2.is_recorded_in(&[plan_v1, plan_v2.clone()]));
}
