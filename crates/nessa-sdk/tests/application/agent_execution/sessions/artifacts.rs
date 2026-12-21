//! Artifact records: the values one holds, the one rule a record is committed
//! and read back under, and the fold that appends it and takes it back.

use super::super::test_support::{identify, record_log, snapshot, text, turn};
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
fn source(lease: &str, turn: Option<&str>) -> ArtifactSource {
    ArtifactSource::Lease {
        lease: LeaseId::new(lease).unwrap(),
        turn: turn.map(|turn| ExecutionId::new(turn).unwrap()),
    }
}
fn artifact(lease: &str, turn: Option<&str>) -> ArtifactRecord {
    ArtifactRecord {
        id: ArtifactId::from_bytes([1; 16]),
        version: 1,
        source: source(lease, turn),
        name: ArtifactName::new("report.pdf").unwrap(),
        file: file(12).unwrap(),
        actor: actor("send"),
        recorded_at_ms: 1_700_000_000_000,
        replaced: None,
        request: None,
        comment: None,
    }
}
fn new_artifact(name: &str, byte: u8, fresh: u8) -> NewArtifact {
    NewArtifact {
        source: source("lease-1", Some("turn-1")),
        name: ArtifactName::new(name).unwrap(),
        file: PublishedFile::new(
            Sha256Digest::from_bytes([byte; 32]),
            MediaType::parse("text/plain").unwrap(),
            1,
        )
        .unwrap(),
        actor: actor("send"),
        recorded_at_ms: 1_700_000_000_000,
        fresh: ArtifactId::from_bytes([fresh; 16]),
        write: ArtifactWrite::Publish,
        request: None,
    }
}
fn listed(records: Vec<ArtifactRecord>) -> Vec<ArtifactRecord> {
    let mut listed: Vec<ArtifactRecord> = Vec::new();
    for (index, record) in records.into_iter().enumerate() {
        let mut bytes = [0x11; 16];
        bytes[..8].copy_from_slice(&(index as u64).to_be_bytes());
        let (id, version) = match listed
            .iter()
            .rev()
            .find(|earlier| earlier.name == record.name)
        {
            Some(newest) => (newest.id, newest.version + 1),
            None => (ArtifactId::from_bytes(bytes), 1),
        };
        listed.push(ArtifactRecord {
            id,
            version,
            ..record
        });
    }
    listed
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
    snapshot.artifacts = listed(
        (0..ArtifactRecord::MAX_PER_CONVERSATION)
            .map(|index| ArtifactRecord {
                name: ArtifactName::new(format!("report-{}.pdf", index % 8)).unwrap(),
                ..artifact("lease-1", None)
            })
            .collect(),
    );
    let mut next = artifact("lease-1", None);
    next.name = ArtifactName::new("report-0.pdf").unwrap();
    next.id = snapshot.artifacts[0].id;
    next.version = u32::try_from(ArtifactRecord::MAX_PER_CONVERSATION / 8).unwrap() + 1;
    assert_eq!(
        next.admit(&snapshot, known(&snapshot)),
        Err(ArtifactRefusal::Full)
    );
    assert_eq!(validate_saved(&snapshot), Ok(()));
    snapshot.artifacts.push(next);
    assert!(matches!(
        validate_saved(&snapshot),
        Err(StorageError::Corrupt(_))
    ));
}

#[test]
fn a_saved_artifact_must_name_a_turn_the_conversation_accepted() {
    let mut snapshot = under(None);
    snapshot.artifacts = listed(vec![
        artifact("lease-1", Some("turn-1")),
        artifact("old", None),
    ]);
    assert_eq!(validate_saved(&snapshot), Ok(()));
    snapshot.artifacts = listed(vec![
        artifact("lease-1", Some("turn-1")),
        artifact("old", None),
        artifact("lease-1", Some("never")),
    ]);
    assert!(matches!(
        validate_saved(&snapshot),
        Err(StorageError::Corrupt(message)) if message.contains("did not accept")
    ));
}

#[test]
fn a_saved_artifact_under_the_latest_lease_must_be_its_issuer_s() {
    let mut snapshot = under(fold(&[issued("lease-1")]));
    snapshot.artifacts = listed(vec![artifact("lease-1", None), artifact("earlier", None)]);
    assert_eq!(validate_saved(&snapshot), Ok(()));
    let mut other_actor = artifact("lease-1", None);
    other_actor.actor = actor("other");
    snapshot.artifacts = listed(vec![
        artifact("lease-1", None),
        artifact("earlier", None),
        other_actor,
    ]);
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
    snapshot.artifacts = listed(vec![artifact("earlier", None), artifact("lease-1", None)]);
    assert!(
        matches!(validate_saved(&snapshot), Err(StorageError::Corrupt(message)) if message.contains("not the latest live one"))
    );
}

#[test]
fn every_refusal_explains_itself() {
    let messages: std::collections::HashSet<String> = [
        ArtifactRefusal::Full,
        ArtifactRefusal::NotThisLease,
        ArtifactRefusal::LeaseUnreadable,
        ArtifactRefusal::UnknownTurn,
        ArtifactRefusal::PersonSource,
        ArtifactRefusal::Identity,
        ArtifactRefusal::VersionCap,
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(messages.len(), 7);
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
            artifact: record.id,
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
            artifact: record.id,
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

fn recorded(artifacts: &[ArtifactRecord], next: NewArtifact) -> Vec<ArtifactRecord> {
    let record = identify(next, artifacts);
    let mut grown = artifacts.to_vec();
    grown.push(record);
    grown
}

#[test]
fn outputs_show_the_newest_record_of_each_name_in_the_order_those_were_made() {
    let records = recorded(&[], new_artifact("plan.md", 1, 1));
    let records = recorded(&records, new_artifact("shot.png", 2, 2));
    let records = recorded(&records, new_artifact("plan.md", 3, 3));
    assert_eq!(published_files(&records), [&records[1], &records[2]]);
    assert!(published_files(&[]).is_empty());
}

#[test]
fn the_same_bytes_count_as_recorded_only_while_they_are_their_names_newest() {
    let plan_v1 = new_artifact("plan.md", 1, 1);
    let plan_v2 = new_artifact("plan.md", 2, 2);
    assert!(plan_v1.recorded_in(&[]).is_none());
    let one = recorded(&[], plan_v1.clone());
    assert_eq!(plan_v1.recorded_in(&one), Some(&one[0]));
    let other = recorded(&one, new_artifact("other.md", 9, 9));
    assert_eq!(plan_v1.recorded_in(&other), Some(&other[0]));
    let replaced = recorded(&one, plan_v2.clone());
    assert!(plan_v1.recorded_in(&replaced).is_none());
    assert_eq!(plan_v2.recorded_in(&replaced), Some(&replaced[1]));
    let mut asked_again = plan_v1.clone();
    asked_again.actor = actor("another-request");
    asked_again.recorded_at_ms += 5;
    assert_eq!(asked_again.recorded_in(&one), Some(&one[0]));
    let mut another_turn = plan_v1;
    another_turn.source = source("lease-1", None);
    assert!(another_turn.recorded_in(&one).is_none());
}

#[test]
fn a_name_keeps_its_id_and_counts_versions_until_its_artifact_is_removed() {
    let records = recorded(&[], new_artifact("plan.md", 1, 1));
    let records = recorded(&records, new_artifact("notes.md", 2, 2));
    let records = recorded(&records, new_artifact("plan.md", 3, 3));
    let identities: Vec<(ArtifactId, u32)> = records
        .iter()
        .map(|record| (record.id, record.version))
        .collect();
    assert_eq!(
        identities,
        [
            (ArtifactId::from_bytes([1; 16]), 1),
            (ArtifactId::from_bytes([2; 16]), 1),
            (ArtifactId::from_bytes([1; 16]), 2),
        ]
    );
    let mut left = records.clone();
    let removed = remove(&mut left, &ArtifactId::from_bytes([1; 16]));
    assert_eq!(removed.len(), 2);
    assert_eq!(left, vec![records[1].clone()]);
    let again = identify(new_artifact("plan.md", 1, 4), &left);
    assert_eq!(
        (again.id, again.version),
        (ArtifactId::from_bytes([4; 16]), 1)
    );
}

#[test]
fn a_removal_takes_only_its_own_artifact_even_with_the_same_bytes() {
    let records = recorded(&[], new_artifact("plan.md", 1, 1));
    let records = recorded(&records, new_artifact("copy.md", 1, 2));
    let mut left = records.clone();
    let removed = remove(&mut left, &ArtifactId::from_bytes([1; 16]));
    assert_eq!(removed, vec![(0, records[0].clone())]);
    assert_eq!(left, vec![records[1].clone()]);
}

#[test]
fn ids_and_versions_that_do_not_follow_are_refused_both_ways() {
    let snapshot = under(fold(&[issued("lease-1")]));
    let first = artifact("lease-1", Some("turn-1"));
    let mut second_version = first.clone();
    second_version.version = 2;
    assert_eq!(
        second_version.admit(&snapshot, known(&snapshot)),
        Err(ArtifactRefusal::Identity)
    );
    let mut with_first = snapshot.clone();
    with_first.artifacts.push(first.clone());
    let mut skipped = first.clone();
    skipped.version = 3;
    let mut other_id = first.clone();
    other_id.id = ArtifactId::from_bytes([2; 16]);
    other_id.version = 2;
    let mut taken = first.clone();
    taken.name = ArtifactName::new("other.md").unwrap();
    for refused in [&skipped, &other_id, &taken, &first] {
        assert_eq!(
            refused.admit(&with_first, known(&with_first)),
            Err(ArtifactRefusal::Identity)
        );
        let mut saved = with_first.clone();
        saved.artifacts.push(refused.clone());
        assert!(
            matches!(validate_saved(&saved), Err(StorageError::Corrupt(message)) if message.contains("next version"))
        );
    }
    second_version.version = 2;
    assert_eq!(
        second_version.admit(&with_first, known(&with_first)),
        Ok(())
    );
}

#[test]
fn an_artifact_at_its_most_versions_refuses_another_both_ways() {
    let mut snapshot = under(fold(&[issued("lease-1")]));
    snapshot.artifacts = listed(vec![
        artifact("lease-1", None);
        usize::try_from(ArtifactRecord::MAX_VERSIONS).unwrap()
    ]);
    assert_eq!(validate_saved(&snapshot), Ok(()));
    let mut next = artifact("lease-1", None);
    next.version = ArtifactRecord::MAX_VERSIONS + 1;
    assert_eq!(
        next.admit(&snapshot, known(&snapshot)),
        Err(ArtifactRefusal::VersionCap)
    );
    let mut other = artifact("lease-1", None);
    other.name = ArtifactName::new("other.pdf").unwrap();
    other.id = ArtifactId::from_bytes([9; 16]);
    assert_eq!(other.admit(&snapshot, known(&snapshot)), Ok(()));
    snapshot.artifacts.push(next);
    assert!(matches!(
        validate_saved(&snapshot),
        Err(StorageError::Corrupt(_))
    ));
}

#[test]
fn a_person_writes_a_later_version_and_never_the_first() {
    let snapshot = under(fold(&[issued("lease-1")]));
    let mut first = artifact("lease-1", Some("turn-1"));
    first.source = ArtifactSource::Person;
    assert_eq!(
        first.admit(&snapshot, known(&snapshot)),
        Err(ArtifactRefusal::PersonSource)
    );
    let mut saved = snapshot.clone();
    saved.artifacts.push(first.clone());
    assert!(
        matches!(validate_saved(&saved), Err(StorageError::Corrupt(message)) if message.contains("cannot be the first"))
    );
    let mut listed = snapshot.clone();
    listed.artifacts.push(artifact("lease-1", Some("turn-1")));
    let second = ArtifactRecord {
        version: 2,
        source: ArtifactSource::Person,
        actor: actor("revise-1"),
        ..artifact("lease-1", Some("turn-1"))
    };
    assert_eq!(second.admit(&listed, known(&listed)), Ok(()));
    let mut kept = listed.clone();
    kept.artifacts.push(second);
    assert_eq!(validate_saved(&kept), Ok(()));
}

#[test]
fn spec_plugin_010_an_app_writes_a_first_version_for_the_person_without_a_lease() {
    let app = || ArtifactSource::App {
        app: nessa_types::app_identity::ExtensionAppId::new("student-workspace").unwrap(),
    };
    let snapshot = under(None);
    let first = ArtifactRecord {
        source: app(),
        actor: actor("save-1"),
        ..artifact("lease-1", None)
    };
    assert_eq!(first.turn(), None);
    assert_eq!(
        first.source.app().map(|app| app.as_str()),
        Some("student-workspace")
    );
    assert_eq!(first.admit(&snapshot, known(&snapshot)), Ok(()));
    let mut kept = snapshot.clone();
    kept.artifacts.push(first.clone());
    assert_eq!(validate_saved(&kept), Ok(()));
    let again = ArtifactRecord {
        id: ArtifactId::from_bytes([2; 16]),
        ..first.clone()
    };
    assert_eq!(
        again.admit(&kept, known(&kept)),
        Err(ArtifactRefusal::Identity)
    );
    let next = ArtifactRecord {
        version: 2,
        actor: actor("save-2"),
        ..first
    };
    assert_eq!(next.admit(&kept, known(&kept)), Ok(()));
}

#[test]
fn comments_owed_name_removed_artifacts_once_each_within_the_bound() {
    let snapshot = under(fold(&[issued("lease-1")]));
    let mut owed = snapshot.clone();
    owed.comments_owed = vec![ArtifactId::from_bytes([7; 16])];
    assert_eq!(validate_saved(&owed), Ok(()));
    let mut twice = owed.clone();
    twice.comments_owed.push(ArtifactId::from_bytes([7; 16]));
    let mut listed = snapshot.clone();
    let record = artifact("lease-1", Some("turn-1"));
    listed.comments_owed = vec![record.id];
    listed.artifacts.push(record);
    let mut too_many = snapshot;
    too_many.comments_owed = (0..=ArtifactRecord::MAX_PER_CONVERSATION)
        .map(|index| {
            let mut bytes = [0; 16];
            bytes[..8].copy_from_slice(&(index as u64).to_be_bytes());
            ArtifactId::from_bytes(bytes)
        })
        .collect();
    for refused in [twice, listed, too_many] {
        assert!(
            matches!(validate_saved(&refused), Err(StorageError::Corrupt(message)) if message.contains("comments owed"))
        );
    }
}

#[test]
fn an_artifact_id_is_32_lowercase_hex_digits() {
    let id = ArtifactId::from_bytes([0xab; 16]);
    assert_eq!(id.to_string(), "ab".repeat(16));
    assert_eq!(ArtifactId::parse(&id.to_string()), Ok(id));
    for refused in [
        "",
        "AB".repeat(16).as_str(),
        "ab".repeat(15).as_str(),
        "zz".repeat(16).as_str(),
        "ab".repeat(17).as_str(),
    ] {
        assert_eq!(
            ArtifactId::parse(refused),
            Err(ArtifactValueError::Id),
            "{refused:?}"
        );
    }
}

fn document(byte: u8, media: &str) -> PublishedFile {
    PublishedFile::new(
        Sha256Digest::from_bytes([byte; 32]),
        MediaType::parse(media).unwrap(),
        1,
    )
    .unwrap()
}
fn written(byte: u8, write: ArtifactWrite, request: &str) -> NewArtifact {
    NewArtifact {
        file: document(byte, "text/markdown"),
        write,
        request: Some(request.into()),
        actor: actor(request),
        ..new_artifact("plan.md", byte, 9)
    }
}
fn with_plan() -> (SessionSnapshot, ArtifactId) {
    let mut held = snapshot(Vec::new());
    let first = NewArtifact {
        file: document(1, "text/markdown"),
        ..new_artifact("plan.md", 1, 5)
    };
    held.artifacts.push(identify(first, &[]));
    (held, ArtifactId::from_bytes([5; 16]))
}
fn refused(decision: Decision) -> Option<WriteRefusal> {
    match decision {
        Decision::Refused(refusal) => Some(refusal),
        _ => None,
    }
}
fn version_of(decision: Decision) -> Option<u32> {
    match decision {
        Decision::Record { record, .. } => Some(record.version),
        Decision::Answered(recorded) => Some(recorded.version),
        Decision::Refused(_) => None,
    }
}

#[test]
fn a_whole_write_over_a_document_needs_the_newest_base_and_replace_from_the_agent() {
    let (held, id) = with_plan();
    let whole = |base, by, replace| ArtifactWrite::Whole {
        id,
        base,
        by,
        replace,
    };
    let named = NewArtifact {
        file: document(2, "text/markdown"),
        ..new_artifact("plan.md", 2, 9)
    };
    assert_eq!(
        refused(named.decide(&held)),
        Some(WriteRefusal::ReplaceRequired)
    );
    let unsaid = written(2, whole(1, WholeWriter::Agent, None), "a");
    assert_eq!(
        refused(unsaid.decide(&held)),
        Some(WriteRefusal::ReplaceRequired)
    );
    let replacement = Some(ArtifactReplacement::between(b"one\n\ntwo", b"one\n\nthree"));
    let stale = written(2, whole(0, WholeWriter::Agent, replacement.clone()), "b");
    assert_eq!(refused(stale.decide(&held)), Some(WriteRefusal::Stale));
    let said = written(2, whole(1, WholeWriter::Agent, replacement.clone()), "c");
    match said.decide(&held) {
        Decision::Record { record, .. } => {
            assert_eq!(record.version, 2);
            assert_eq!(record.replaced.unwrap().overridden(), &[1]);
        }
        _ => panic!("the replacement is recorded"),
    }
    let image = NewArtifact {
        file: document(3, "image/png"),
        ..written(3, whole(1, WholeWriter::Agent, None), "d")
    };
    assert_eq!(
        refused(image.decide(&held)),
        Some(WriteRefusal::ReplaceRequired)
    );
    let person = written(2, whole(1, WholeWriter::Person, None), "e");
    assert_eq!(version_of(person.decide(&held)), Some(2));
    let gone = written(
        2,
        ArtifactWrite::Whole {
            id: ArtifactId::from_bytes([6; 16]),
            base: 1,
            by: WholeWriter::Person,
            replace: None,
        },
        "f",
    );
    assert_eq!(refused(gone.decide(&held)), Some(WriteRefusal::NotFound));
}

#[test]
fn a_patch_and_a_revise_need_a_document_and_a_patch_its_own_newest() {
    let (mut held, id) = with_plan();
    let moved = written(
        2,
        ArtifactWrite::Patch {
            id,
            from: 0,
            comment: None,
        },
        "a",
    );
    assert_eq!(refused(moved.decide(&held)), Some(WriteRefusal::Moved));
    let patch = written(
        2,
        ArtifactWrite::Patch {
            id,
            from: 1,
            comment: None,
        },
        "b",
    );
    assert_eq!(version_of(patch.decide(&held)), Some(2));
    let same = written(
        1,
        ArtifactWrite::Patch {
            id,
            from: 1,
            comment: None,
        },
        "c",
    );
    assert!(matches!(same.decide(&held), Decision::Answered(recorded) if recorded.version == 1));
    held.artifacts[0].file = document(1, "text/plain");
    let plain = written(
        2,
        ArtifactWrite::Patch {
            id,
            from: 1,
            comment: None,
        },
        "d",
    );
    assert_eq!(
        refused(plain.decide(&held)),
        Some(WriteRefusal::NotADocument)
    );
    let revise = written(
        2,
        ArtifactWrite::Whole {
            id,
            base: 1,
            by: WholeWriter::Person,
            replace: None,
        },
        "e",
    );
    assert_eq!(
        refused(revise.decide(&held)),
        Some(WriteRefusal::NotADocument)
    );
}

#[test]
fn a_receipt_answers_its_request_first_and_outlives_the_artifact() {
    let (mut held, id) = with_plan();
    let patch = written(
        2,
        ArtifactWrite::Patch {
            id,
            from: 1,
            comment: None,
        },
        "call-1",
    );
    let Decision::Record { record, .. } = patch.clone().decide(&held) else {
        panic!("the patch is recorded");
    };
    assert_eq!(keep_receipt(&mut held.receipts, &record), None);
    held.artifacts.push(*record);
    remove(&mut held.artifacts, &id);
    assert!(matches!(
        patch.decide(&held),
        Decision::Answered(recorded) if recorded == ArtifactRecorded { id, version: 2 }
    ));
    let other = written(
        2,
        ArtifactWrite::Patch {
            id,
            from: 1,
            comment: None,
        },
        "call-2",
    );
    assert_eq!(refused(other.decide(&held)), Some(WriteRefusal::NotFound));
}

#[test]
fn receipts_keep_the_newest_and_one_per_request() {
    let (held, _) = with_plan();
    let mut receipts = Vec::new();
    let mut record = held.artifacts[0].clone();
    for index in 0..ArtifactReceipt::MAX_PER_CONVERSATION {
        record.request = Some(format!("request-{index}").into());
        assert_eq!(keep_receipt(&mut receipts, &record), None);
    }
    assert_eq!(keep_receipt(&mut receipts, &record), None);
    record.request = Some("one more".into());
    let evicted = keep_receipt(&mut receipts, &record).unwrap();
    assert_eq!(&*evicted.request, "request-0");
    assert_eq!(receipts.len(), ArtifactReceipt::MAX_PER_CONVERSATION);
    record.request = None;
    assert_eq!(keep_receipt(&mut receipts, &record), None);
    assert_eq!(receipts.len(), ArtifactReceipt::MAX_PER_CONVERSATION);
}

#[test]
fn a_file_past_the_held_room_is_refused_and_bytes_already_held_are_not() {
    let mut held = snapshot(Vec::new());
    let big = |byte| {
        PublishedFile::new(
            Sha256Digest::from_bytes([byte; 32]),
            MediaType::parse("text/plain").unwrap(),
            PublishedFile::MAX_BYTES,
        )
        .unwrap()
    };
    let fits = (MAX_HELD_BYTES / PublishedFile::MAX_BYTES) as u8;
    for byte in 0..fits {
        let next = NewArtifact {
            name: ArtifactName::new(format!("part-{byte}")).unwrap(),
            file: big(byte),
            ..new_artifact("x", byte, byte.wrapping_add(100))
        };
        let record = identify(next, &held.artifacts);
        held.artifacts.push(record);
    }
    let over = NewArtifact {
        name: ArtifactName::new("over").unwrap(),
        file: big(fits),
        ..new_artifact("x", fits, 250)
    };
    assert_eq!(refused(over.decide(&held)), Some(WriteRefusal::Quota));
    let again = NewArtifact {
        name: ArtifactName::new("copy").unwrap(),
        file: big(0),
        ..new_artifact("x", 0, 251)
    };
    assert_eq!(version_of(again.decide(&held)), Some(1));
}

#[test]
fn a_replacement_lists_the_blocks_it_does_not_keep() {
    let replaced =
        ArtifactReplacement::between(b"# A\n\none\n\ntwo\n", b"# A\n\nuno\n\ntwo\n\nthree\n");
    assert_eq!(replaced.overridden(), &[1]);
    assert_eq!(
        ArtifactReplacement::from_overridden(vec![2, 1]),
        Err(ArtifactValueError::Replacement)
    );
    assert!(ArtifactReplacement::between(b"same", b"same")
        .overridden()
        .is_empty());
}

#[test]
fn the_same_document_published_again_is_answered_and_not_refused() {
    let (held, _) = with_plan();
    let again = NewArtifact {
        file: document(1, "text/markdown"),
        ..new_artifact("plan.md", 1, 9)
    };
    match again.decide(&held) {
        Decision::Record { already, .. } => {
            assert_eq!(already, Some(held.artifacts[0].recorded()));
        }
        _ => panic!("the same bytes are answered with the newest record"),
    }
}

#[test]
fn a_whole_write_is_decided_by_the_artifact_it_names_and_not_by_its_file_name() {
    let (mut held, id) = with_plan();
    let draft = NewArtifact {
        name: ArtifactName::new("draft.md").unwrap(),
        file: document(2, "text/markdown"),
        ..new_artifact("draft.md", 2, 6)
    };
    let draft = identify(draft, &held.artifacts);
    held.artifacts.push(draft);
    let over = NewArtifact {
        name: ArtifactName::new("draft.md").unwrap(),
        actor: held.artifacts[1].actor.clone(),
        ..written(
            2,
            ArtifactWrite::Whole {
                id,
                base: 1,
                by: WholeWriter::Agent,
                replace: Some(ArtifactReplacement::between(b"one", b"two")),
            },
            "a",
        )
    };
    match over.decide(&held) {
        Decision::Record { record, already } => {
            assert_eq!((record.id, record.version), (id, 2));
            assert_eq!(record.name.as_str(), "plan.md");
            assert_eq!(already, None);
        }
        _ => panic!("the named artifact gets its next version"),
    }
}

#[test]
fn a_replace_over_a_plain_output_records_no_replacement() {
    let (mut held, id) = with_plan();
    held.artifacts[0].file = document(1, "text/plain");
    let over = NewArtifact {
        file: document(2, "text/plain"),
        ..written(
            2,
            ArtifactWrite::Whole {
                id,
                base: 1,
                by: WholeWriter::Agent,
                replace: Some(ArtifactReplacement::between(b"", b"")),
            },
            "a",
        )
    };
    match over.decide(&held) {
        Decision::Record { record, .. } => assert_eq!(record.replaced, None),
        _ => panic!("a plain output is replaced without an audit"),
    }
}

#[test]
fn a_replacement_past_its_list_says_every_later_block_was_overridden() {
    let base = "x\n\n".repeat(ArtifactReplacement::MAX_BLOCKS + 10);
    let replaced = ArtifactReplacement::between(base.as_bytes(), b"");
    let listed = replaced.overridden();
    assert_eq!(listed.len(), ArtifactReplacement::MAX_BLOCKS);
    assert_eq!(listed.last(), Some(&ArtifactReplacement::REST));
    assert_eq!(
        listed[ArtifactReplacement::MAX_BLOCKS - 2],
        (ArtifactReplacement::MAX_BLOCKS - 2) as u32
    );
    assert_eq!(
        ArtifactReplacement::from_overridden(listed.to_vec()),
        Ok(replaced.clone())
    );
}

#[test]
fn a_lease_is_live_for_its_own_turn_and_its_running_commands_only() {
    let lease = |id: &str| LeaseId::new(id).unwrap();
    let running = fold(&[issued("lease-1"), command_issued("command-1", "call-1")]).unwrap();
    assert_eq!(live_under(&running, &lease("lease-1")), Ok(false));
    assert_eq!(live_under(&running, &lease("command-1")), Ok(true));
    assert_eq!(
        live_under(&running, &lease("lease-2")),
        Err(ArtifactRefusal::NotThisLease)
    );
    let ended = fold(&[
        issued("lease-1"),
        command_issued("command-1", "call-1"),
        command_ended("command-1"),
        LeaseRecord::Ending {
            lease: lease("lease-1"),
            cause: LeaseEndCause::Closed,
            actor: None,
        },
    ])
    .unwrap();
    for gone in ["lease-1", "command-1"] {
        assert_eq!(
            live_under(&ended, &lease(gone)),
            Err(ArtifactRefusal::NotThisLease),
            "{gone}"
        );
    }
}
