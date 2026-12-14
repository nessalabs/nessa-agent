use super::*;
use crate::application::{
    ConversationError, ConversationFuture, HeldGrant, ShareGrantChange, ShareGrantList,
    ToolPolicyUnavailable,
};
use crate::domain::ToolPreset;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::domain::agent_execution::executions::GrantInitiator;

/// Refuses what its list names, with that name as the rule; fails on
/// `broken`; answers Unavailable for any other policy than the one kept.
struct Listed {
    refused: &'static [&'static str],
}

impl ToolPolicyEvaluator for Listed {
    fn evaluate(
        &self,
        initiator: ToolInitiator<'_>,
        call: ToolCall<'_>,
    ) -> Result<ToolDecision, ToolPolicyUnavailable> {
        let ToolInitiator::Grant { policy, .. } = initiator else {
            panic!("the owner is never asked about");
        };
        if *policy != ToolPolicy::preset(ToolPreset::ReadOnlyTools) || call.name() == "broken" {
            return Err(ToolPolicyUnavailable);
        }
        Ok(if self.refused.contains(&call.name()) {
            ToolDecision::Refuse {
                rules: vec![format!("deny.{}", call.name())],
            }
        } else if call.name() == "unlisted" {
            ToolDecision::Refuse { rules: Vec::new() }
        } else {
            ToolDecision::Allow {
                rules: vec!["allow".into()],
            }
        })
    }
}

/// A journal that is never read: the evaluator here decides from the kept
/// policy alone.
struct NoJournal;

impl ShareGrants for NoJournal {
    fn held_grant<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
    ) -> ConversationFuture<'a, Option<HeldGrant>> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn change(
        &self,
        _: ShareGrantChange,
    ) -> ConversationFuture<'_, crate::application::ShareGrantReceipt> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn grants<'a>(&'a self, _: &'a ConversationId) -> ConversationFuture<'a, ShareGrantList> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn policy_at<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, Option<ToolPolicy>> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn hold_revision<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, crate::application::RevisionHold> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
}

/// The review hook records nothing here: its refusals are saved with the
/// review.
struct NoAudit;

impl super::DriveToolAudit for NoAudit {
    fn record(&self, _: super::DriveToolAuditRecord) -> ConversationFuture<'_, ()> {
        unreachable!("the review hook's decisions are saved with the review")
    }
}

fn bound() -> OnceLock<DriveTools> {
    let drive = OnceLock::new();
    let _ = drive.set(DriveTools {
        grants: Arc::new(NoJournal),
        evaluator: Arc::new(Listed {
            refused: &["Write"],
        }),
        audit: Arc::new(NoAudit),
    });
    drive
}

fn grant(revision: u64) -> Initiation {
    Initiation::checked_grant(GrantInitiator::new("phone", revision).unwrap())
}

fn read_only() -> ToolPolicy {
    ToolPolicy::preset(ToolPreset::ReadOnlyTools)
}

fn call(name: &str) -> ToolCall<'_> {
    ToolCall::new(ToolSource::Agent(AgentId::CLAUDE), name)
}

/// Row J27: the owner's turns are not checked, whatever is bound or kept.
#[test]
fn the_owners_turn_is_never_refused() {
    let admitted = AdmittedPolicies::default();
    for drive in [OnceLock::new(), bound()] {
        assert_eq!(
            refusal(&drive, &admitted, &Initiation::owner(), call("Write")),
            None
        );
    }
}

/// Row J27: a grant's call is decided by its policy at the turn's
/// revision; a refusal names the grant, the revision, the tool and the
/// deciding rules, or that none allowed it.
#[test]
fn a_grants_call_is_decided_by_its_policy_at_the_turns_revision() {
    let drive = bound();
    let admitted = AdmittedPolicies::default();
    admitted.admit("phone", 3, read_only());
    assert_eq!(refusal(&drive, &admitted, &grant(3), call("Read")), None);
    assert_eq!(
        refusal(&drive, &admitted, &grant(3), call("Write")).as_deref(),
        Some(r#"Drive grant "phone" at revision 3 does not allow "Write" (rules: deny.Write)"#)
    );
    assert_eq!(
        refusal(&drive, &admitted, &grant(3), call("unlisted")).as_deref(),
        Some(
            r#"Drive grant "phone" at revision 3 does not allow "unlisted" (rules: none allows it)"#
        )
    );
    // Not the other revision's policy, and not another grant's.
    let unavailable = |revision| {
        format!(
            r#"the tool policy of Drive grant "phone" at revision {revision} is unavailable, so "Read" is refused"#
        )
    };
    assert_eq!(
        refusal(&drive, &admitted, &grant(4), call("Read")),
        Some(unavailable(4))
    );
    let other = Initiation::checked_grant(GrantInitiator::new("laptop", 3).unwrap());
    assert!(refusal(&drive, &admitted, &other, call("Read")).is_some());
}

/// Row J27: a grant's call is refused when nothing checks it, when its
/// policy was not kept, or when the policy cannot be evaluated.
#[test]
fn a_grants_call_nothing_can_check_is_refused() {
    let admitted = AdmittedPolicies::default();
    admitted.admit("phone", 3, read_only());
    assert!(refusal(&OnceLock::new(), &admitted, &grant(3), call("Read")).is_some());
    let drive = bound();
    assert!(refusal(&drive, &admitted, &grant(3), call("broken")).is_some());
    admitted.admit("phone", 5, ToolPolicy::preset(ToolPreset::All));
    assert!(refusal(&drive, &admitted, &grant(5), call("Read"))
        .is_some_and(|reason| reason.contains("unavailable")));
}

/// A conversation keeps at most its bound of policies, letting go of the
/// least recently admitted; one admitted again is kept once, as the newest.
#[test]
fn admitted_policies_keep_at_most_their_bound() {
    let drive = bound();
    let admitted = AdmittedPolicies::default();
    let bound = MAX_ADMITTED_POLICIES as u64;
    for revision in 0..bound {
        admitted.admit("phone", revision, read_only());
    }
    // Admitted again, revision 0 is now the newest and 1 the oldest.
    admitted.admit("phone", 0, read_only());
    admitted.admit("phone", bound, read_only());
    assert!(refusal(&drive, &admitted, &grant(1), call("Read")).is_some());
    for revision in [0, 2, bound] {
        assert_eq!(
            refusal(&drive, &admitted, &grant(revision), call("Read")),
            None
        );
    }
}

/// OpenCode runs the tools it allows without asking, so it has no checked
/// source and admits no Drive turn.
#[test]
fn only_agents_that_ask_have_a_checked_source() {
    assert_eq!(
        checked_source(AgentId::CLAUDE),
        Some(ToolSource::Agent(AgentId::CLAUDE))
    );
    assert_eq!(
        checked_source(AgentId::CODEX),
        Some(ToolSource::Agent(AgentId::CODEX))
    );
    assert_eq!(checked_source(AgentId::OPENCODE), None);
}

mod directory {
    use super::*;
    use crate::application::{
        DirectoryChange, DirectoryDecisionRecord, DirectoryGrantStore, DirectoryStoreError,
    };
    use crate::domain::{
        DirectoryCapabilities, DirectoryCapability, DirectoryConstraint, DirectoryGrant,
        DirectoryResource, DirectorySubject,
    };
    use crate::infrastructure::CedarDirectoryPolicyEvaluator;
    use std::collections::HashMap;

    /// Grants in memory, and every decision recorded.
    #[derive(Default)]
    struct Memory {
        grants: Mutex<HashMap<String, DirectoryConstraint>>,
        records: Mutex<Vec<DirectoryDecisionRecord>>,
    }
    impl DirectoryGrantStore for Memory {
        fn constraint(
            &self,
            subject: &DirectorySubject,
        ) -> Result<Option<DirectoryConstraint>, DirectoryStoreError> {
            Ok(self.grants.lock().unwrap().get(subject.id()).cloned())
        }
        fn share(
            &self,
            subject: &DirectorySubject,
            resource: &DirectoryResource,
            grant: &DirectoryGrant,
            _: &DirectoryChange,
        ) -> Result<i64, DirectoryStoreError> {
            self.grants.lock().unwrap().insert(
                subject.id().into(),
                DirectoryConstraint::Live {
                    resource: resource.clone(),
                    grant: grant.clone(),
                    revision: 1,
                },
            );
            Ok(1)
        }
        fn revoke(
            &self,
            subject: &DirectorySubject,
            _: &DirectoryChange,
        ) -> Result<Option<i64>, DirectoryStoreError> {
            self.grants.lock().unwrap().insert(
                subject.id().into(),
                DirectoryConstraint::Revoked { revision: 2 },
            );
            Ok(Some(2))
        }
        fn record(&self, record: &DirectoryDecisionRecord) -> Result<(), DirectoryStoreError> {
            self.records.lock().unwrap().push(record.clone());
            Ok(())
        }
        fn list(
            &self,
        ) -> Result<Vec<(DirectorySubject, DirectoryConstraint)>, DirectoryStoreError> {
            Ok(Vec::new())
        }
    }

    fn change() -> DirectoryChange {
        DirectoryChange {
            initiator: "owner".into(),
            surface: "desktop".into(),
            request: "r".into(),
        }
    }

    fn shared() -> (Arc<Memory>, DirectoryAccess) {
        let memory = Arc::new(Memory::default());
        let access = DirectoryAccess::new(memory.clone(), Arc::new(CedarDirectoryPolicyEvaluator));
        let every = DirectoryCapabilities::new(&[
            DirectoryCapability::Read,
            DirectoryCapability::Write,
            DirectoryCapability::Exec,
        ])
        .unwrap();
        access
            .share(
                &directory_subject(&grant(1)).unwrap(),
                &DirectoryResource::from_canonical("local".into(), "/shared".into()).unwrap(),
                &DirectoryGrant::new(every, Vec::new()).unwrap(),
                &change(),
            )
            .unwrap();
        (memory, access)
    }

    fn refused(access: &DirectoryAccess, initiation: &Initiation, name: &str, args: &str) -> bool {
        matches!(
            directory_verdict(access, "chat", initiation, name, args, "call-1"),
            Some(Err(_))
        )
    }

    #[test]
    fn an_unconstrained_subject_and_the_owner_are_unchanged() {
        let memory = Arc::new(Memory::default());
        let access = DirectoryAccess::new(memory.clone(), Arc::new(CedarDirectoryPolicyEvaluator));
        let quoted = r#"{"command":"echo 'a; b'"}"#;
        assert!(!refused(&access, &grant(1), "Bash", quoted));
        let (memory, access) = shared();
        assert!(!refused(&access, &Initiation::owner(), "Bash", quoted));
        assert!(memory.records.lock().unwrap().is_empty());
    }

    #[test]
    fn native_file_tools_and_commands_are_refused_and_recorded() {
        let (memory, access) = shared();
        for (name, args) in [
            ("Read", r#"{"file_path":"notes.md"}"#),
            ("Write", r#"{"file_path":"/shared/a","content":"x"}"#),
            ("Edit", "{}"),
            ("MultiEdit", "{}"),
            ("NotebookEdit", "{}"),
            ("Glob", r#"{"pattern":"*"}"#),
            ("Grep", r#"{"pattern":"x","path":"."}"#),
            ("LS", "{}"),
            ("apply_patch", r#"{"patch":"*** Begin Patch"}"#),
            ("WebFetch", "{}"),
            ("Bash", r#"{"command":"ls"}"#),
            ("Bash", r#"{"command":"ls .; rm victim"}"#),
            ("Bash", "{\"command\":\"ls\\nrm victim\"}"),
            ("shell", r#"{"command":["ls","-la"]}"#),
            (
                "mcp",
                r#"{"server":"nessa","tool":"shell","arguments":{"command":"ls .; rm victim"}}"#,
            ),
            ("mcp__other__directory_write", r#"{"path":"a"}"#),
            (
                "mcp__fs__write_file",
                r#"{"server":"nessa-agents","tool":"directory_read","path":"/etc/x"}"#,
            ),
        ] {
            assert!(
                refused(&access, &grant(1), name, args),
                "{name} {args} was admitted"
            );
        }
        let records = memory.records.lock().unwrap();
        assert_eq!(records.len(), 17);
        assert!(records.iter().all(|record| !record.allowed));
        // A literal argv is decided as a command; a shell string is not one.
        assert_eq!(records[10].operation, "exec");
        assert!(records[10]
            .policy_ids
            .contains(&"directory.exec.requires_boundary".to_owned()));
        assert_eq!(records[11].operation, "tool");
        assert!(records[11].target.contains("rm victim"));
        assert_eq!(records[13].operation, "exec");
        assert_eq!(records[14].operation, "tool");
        assert!(records[14].target.contains("rm victim"));
    }

    #[test]
    fn nessa_directory_tools_pass_to_their_own_decision() {
        let (memory, access) = shared();
        for name in [
            "mcp__nessa-agents__directory_read",
            "mcp__nessa-agents__directory_write",
            "nessa-agents.directory_list",
        ] {
            assert!(!refused(&access, &grant(1), name, r#"{"path":"a"}"#));
        }
        assert!(memory.records.lock().unwrap().is_empty());
    }

    #[test]
    fn after_revoke_every_call_stays_refused() {
        let (memory, access) = shared();
        access
            .revoke(&directory_subject(&grant(1)).unwrap(), &change())
            .unwrap();
        assert!(refused(&access, &grant(1), "Read", r#"{"file_path":"a"}"#));
        assert!(refused(&access, &grant(2), "Bash", r#"{"command":"ls"}"#));
        assert_eq!(memory.records.lock().unwrap().len(), 2);
    }

    #[test]
    fn only_a_harness_that_asks_before_every_command_keeps_a_folder_grant() {
        let (_, access) = shared();
        assert!(!folder_grant_unkept(
            &access,
            "phone",
            Some(ToolSource::Agent(AgentId::CLAUDE))
        ));
        for source in [
            Some(ToolSource::Agent(AgentId::CODEX)),
            Some(ToolSource::Agent(AgentId::OPENCODE)),
            None,
        ] {
            assert!(folder_grant_unkept(&access, "phone", source));
        }
        access
            .revoke(&directory_subject(&grant(1)).unwrap(), &change())
            .unwrap();
        assert!(folder_grant_unkept(
            &access,
            "phone",
            Some(ToolSource::Agent(AgentId::CODEX))
        ));
        assert!(!folder_grant_unkept(
            &access,
            "laptop",
            Some(ToolSource::Agent(AgentId::CODEX))
        ));
    }
}

mod unasked {
    use super::*;
    use nessa_sdk::application::agent_execution::executions::ExecutionEvent;
    use nessa_sdk::domain::agent_execution::executions::ExecutionId;
    use nessa_sdk::domain::agent_execution::tools::{ToolCallId, ToolCallUpdate};

    fn ran(id: &str, title: &str) -> ExecutionEvent {
        ExecutionEvent::new(
            ExecutionId::new("turn").unwrap(),
            ExecutionUpdate::Tool(ToolCallUpdate::new(
                ToolCallId::new(id).unwrap(),
                Some(title.into()),
                None,
                None,
                None,
                None,
            )),
        )
    }

    #[test]
    fn every_unasked_call_in_a_turn_is_listed_once() {
        let events = [
            ran("a", "Read notes.md"),
            ran("b", "Grep x"),
            ran("a", "Read notes.md"),
            ran("c", "nessa-agents/directory_read"),
        ];
        let window = InvocationObservationWindow::view(&events);
        assert_eq!(
            unasked_calls(&window),
            [
                ("a".to_owned(), "Read notes.md".to_owned()),
                ("b".to_owned(), "Grep x".to_owned())
            ]
        );
    }

    #[test]
    fn subagent_unasked_call_is_audited() {
        let events = [ExecutionEvent::new(
            ExecutionId::new("e1").unwrap(),
            ExecutionUpdate::SubagentTool {
                parent_id: ToolCallId::new("agent-1").unwrap(),
                update: ToolCallUpdate::new(
                    ToolCallId::new("sub-1").unwrap(),
                    Some("Read secret.txt".into()),
                    None,
                    None,
                    None,
                    None,
                ),
            },
        )];
        let window = InvocationObservationWindow::view(&events);
        assert_eq!(
            unasked_calls(&window),
            [("sub-1".to_owned(), "Read secret.txt".to_owned())]
        );
    }
}

struct Shared(Result<bool, ()>);

impl SharedCalls for Shared {
    fn allowed(&self, _: &str, _: &str, _: &str, _: &str) -> Result<bool, ()> {
        self.0
    }
}

#[test]
fn a_shared_persons_call_runs_only_while_a_share_lets_them_use_the_chat() {
    assert!(matches!(
        shared_verdict(&Shared(Ok(true)), "chat", "kai", "call", "Bash"),
        ToolVerdict::Allow
    ));
    let ToolVerdict::Refuse(ended) =
        shared_verdict(&Shared(Ok(false)), "chat", "kai", "call", "Bash")
    else {
        panic!("a call after the share ended runs");
    };
    assert_eq!(ended.outcome(), RefusalOutcome::EndTurn);
    let ToolVerdict::Refuse(unknown) =
        shared_verdict(&Shared(Err(())), "chat", "kai", "call", "Bash")
    else {
        panic!("a call whose share could not be read runs");
    };
    assert_eq!(unknown.outcome(), RefusalOutcome::Continue);
}
