//! Artifact values, and who may write under a lease.

use super::super::test_support::{snapshot, text, turn};
use super::*;
use crate::application::agent_execution::sessions::{CurrentLease, LeaseRecord};
use crate::domain::agent_execution::leases::{
    AgentWork, CommandExit, CommandOutput, CommandTerms, CommandWork, EnvironmentRef,
    LeaseDeadline, LeaseEndCause, LeaseGrants, LeaseRefusal, LeaseRevision, LeaseTerms, LeaseWork,
    SandboxProfile,
};
use crate::domain::common::value_objects::Sha256Digest;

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
fn write(lease: &str, turn: Option<&str>, actor: ActionContext) -> LeaseWrite {
    LeaseWrite {
        lease: LeaseId::new(lease).unwrap(),
        turn: turn.map(|turn| ExecutionId::new(turn).unwrap()),
        actor,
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
fn the_issuer_and_the_turns_person_write_under_the_live_lease_and_nobody_else() {
    let snapshot = under(fold(&[issued("lease-1")]));
    let person =
        |principal: &str, surface: &str| ActionContext::new(principal, surface, "again").unwrap();
    for admitted in [
        write("lease-1", None, actor("send")),
        write("lease-1", Some("turn-1"), actor("send")),
        write("lease-1", Some("turn-1"), person("user", "test")),
    ] {
        assert_eq!(admitted.admit(&snapshot, known(&snapshot)), Ok(()));
    }
    for (refused, refusal) in [
        (
            write("lease-1", None, person("user", "test")),
            LeaseWriteRefusal::NotThisLease,
        ),
        (
            write("lease-1", Some("turn-1"), person("someone", "test")),
            LeaseWriteRefusal::NotThisLease,
        ),
        (
            write("lease-1", Some("turn-1"), person("user", "elsewhere")),
            LeaseWriteRefusal::NotThisLease,
        ),
        (
            write("lease-1", Some("never"), actor("send")),
            LeaseWriteRefusal::UnknownTurn,
        ),
    ] {
        assert_eq!(
            refused.admit(&snapshot, known(&snapshot)),
            Err(refusal),
            "{refused:?}"
        );
    }
}

#[test]
fn a_write_outside_the_live_lease_is_refused() {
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
    let unreadable = LeaseRecord::Unreadable {
        kind: "paused".into(),
        body: "{}".into(),
    };
    for lease in [
        None,
        fold(&[refused]),
        fold(&[issued("lease-2")]),
        fold(&[issued("lease-1"), ending]),
        fold(&[issued("lease-1"), unreadable]),
    ] {
        let snapshot = under(lease);
        assert_eq!(
            write("lease-1", None, actor("send")).admit(&snapshot, known(&snapshot)),
            Err(LeaseWriteRefusal::NotThisLease)
        );
    }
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

#[test]
fn a_command_running_under_the_live_lease_writes_only_for_its_own_person() {
    let running = fold(&[issued("lease-1"), command_issued("command-1", "call-1")]);
    let snapshot = under(running);
    let named = write("command-1", Some("turn-1"), actor("call-1"));
    assert_eq!(named.admit(&snapshot, known(&snapshot)), Ok(()));
    for refused in [
        write("command-1", Some("turn-1"), actor("someone-else")),
        write("command-2", Some("turn-1"), actor("call-1")),
    ] {
        assert_eq!(
            refused.admit(&snapshot, known(&snapshot)),
            Err(LeaseWriteRefusal::NotThisLease)
        );
    }
    let ended = under(fold(&[
        issued("lease-1"),
        command_issued("command-1", "call-1"),
        command_ended("command-1"),
    ]));
    assert_eq!(
        named.admit(&ended, known(&ended)),
        Err(LeaseWriteRefusal::NotThisLease)
    );
}

#[test]
fn every_lease_write_refusal_explains_itself() {
    let messages: std::collections::HashSet<String> = [
        LeaseWriteRefusal::NotLoaded,
        LeaseWriteRefusal::NotThisLease,
        LeaseWriteRefusal::UnknownTurn,
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(messages.len(), 3);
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
