use super::*;
use crate::agent_execution::executions::ExecutionRequest;
use crate::agent_execution::sessions::{CommittedCompleteness, CommittedFreshness};
use nessa_agent_domain::agent_execution::executions::GrantInitiator;
use nessa_agent_domain::agent_execution::prompts::{ProjectRuleContext, PromptText, UserMessage};
#[test]
fn typed_shutdown_tree_limits_and_iterative_rejection() {
    let aggregate = |read, runtime| {
        StorageShutdownFailure::new(read, runtime)
            .map(|failure| StorageError::ShutdownFailures(Box::new(failure)))
    };
    let mut exact_depth = StorageError::ReadWorkerPanicked;
    for _ in 1..DiagnosticTreeLimits::DEPTH {
        exact_depth = aggregate(exact_depth, StorageError::Unresolved).unwrap();
    }
    assert_eq!(
        exact_depth.retained_usage().unwrap().depth,
        DiagnosticTreeLimits::DEPTH
    );
    assert_eq!(
        aggregate(exact_depth, StorageError::Closed),
        Err(StorageError::DiagnosticLimit)
    );
    fn tree(level: usize) -> StorageError {
        if level == 0 {
            StorageError::Closed
        } else {
            StorageError::ShutdownFailures(Box::new(
                StorageShutdownFailure::new(tree(level - 1), tree(level - 1)).unwrap(),
            ))
        }
    }
    let exact_nodes = tree(6);
    let exact_agent_nodes = AgentError::ExecutionObservation {
        error: Box::new(AgentError::Storage(exact_nodes.clone())),
        execution_result: None,
    };
    assert!(exact_agent_nodes.validate_retained_size().is_ok());
    let over_agent_nodes = AgentError::ExecutionObservation {
        error: Box::new(exact_agent_nodes),
        execution_result: None,
    };
    assert!(over_agent_nodes.validate_retained_size().is_err());
    assert_eq!(
        exact_nodes.retained_usage().unwrap().nodes,
        DiagnosticTreeLimits::NODES - 1
    );
    assert_eq!(
        aggregate(exact_nodes, StorageError::Closed),
        Err(StorageError::DiagnosticLimit)
    );
    let exact_text = aggregate(
        StorageError::Io("x".repeat(StorageError::DIAGNOSTIC_BYTES)),
        StorageError::Unresolved,
    )
    .unwrap();
    assert!(exact_text.validate_retained_size().is_ok());
    assert_eq!(
        aggregate(
            StorageError::Io("x".repeat(StorageError::DIAGNOSTIC_BYTES + 1)),
            StorageError::Unresolved
        ),
        Err(StorageError::DiagnosticLimit)
    );
    let mut hostile = StorageError::Closed;
    for _ in 0..100_000 {
        hostile = StorageError::ShutdownFailures(Box::new(StorageShutdownFailure {
            read: hostile,
            runtime: StorageError::Unresolved,
        }));
    }
    assert_eq!(
        aggregate(hostile, StorageError::Closed),
        Err(StorageError::DiagnosticLimit)
    );
}
#[test]
fn shutdown_failure_allocation_accounting_agrees_across_wrappers() {
    let mut read = String::with_capacity(1024 * 1024);
    read.push_str(&"r".repeat(2048));
    let mut runtime = String::with_capacity(1024 * 1024);
    runtime.push_str(&"c".repeat(2048));
    let failure = StorageError::ShutdownFailures(Box::new(
        StorageShutdownFailure::new(StorageError::Io(read), StorageError::Corrupt(runtime))
            .unwrap(),
    ));
    let allocated = mem::size_of::<StorageShutdownFailure>() + 4096;
    assert_eq!(failure.allocation_bytes(), allocated);
    assert!(failure.validate_retained_size().is_ok());
    let wrapped = AgentError::Storage(failure.clone());
    assert_eq!(
        wrapped.retained_size().unwrap(),
        mem::size_of::<AgentError>() + allocated
    );
    let mut snapshot = SessionSnapshot {
        model_change: None,
        current_configuration: None,
        id: SessionId::new("session").unwrap(),
        provider: ProviderIdentity::new("provider", "model", "workspace").unwrap(),
        provider_context: ProviderContext::Absent,
        invocations: vec![super::super::queued_turn::waiting(InvocationRecord {
            decline: None,
            cancellation_delivery: None,
            resumed_from: None,
            request: ExecutionRequest {
                execution_id: ExecutionId::new("execution").unwrap(),
                user_message: UserMessage::text_only(PromptText::new("message").unwrap()),
                estimated_input_tokens: 1,
                reserved_output_tokens: 1,
            },
            submission: SubmissionMode::Queued,
            target_event_offset: None,
            actor: ActionContext::new("user", "surface", "request").unwrap(),
            initiation: Initiation::owner(),
            host_facts: None,
            notes: Vec::new(),
            handoff: None,
            acknowledgement: SubmissionAcknowledgement::Pending,
            events: Vec::new(),
            scheduling: Vec::new(),
            local_cancellation: None,
            stop_asked: None,
            provider_report: None,
            result: None,
            local_outcome: None,
        })],
        queue_history: Vec::new(),
        lease: None,
        handoffs: Vec::new(),
        plan: None,
        earlier_plans: Vec::new(),
        views: Vec::new(),
        turn_outcomes: Vec::new(),
        posts: None,
        notes: Vec::new(),
    };
    let before = super::super::retained::snapshot(&snapshot);
    snapshot.invocations[0].acknowledgement = SubmissionAcknowledgement::Failed {
        audit: None,
        storage: Some(failure),
    };
    assert_eq!(
        super::super::retained::snapshot(&snapshot) - before,
        allocated
    );
    let before = super::super::retained::snapshot(&snapshot);
    snapshot.invocations[0].initiation =
        Initiation::grant(GrantInitiator::new("share-grant", 3).unwrap());
    assert_eq!(
        super::super::retained::snapshot(&snapshot) - before,
        "share-grant".len()
    );
    let before = super::super::retained::snapshot(&snapshot);
    let message = &mut snapshot.invocations[0].request.user_message;
    *message = message
        .clone()
        .with_project_rules(vec![
            ProjectRuleContext::new("rule-1", 1, "Use tabs.").unwrap()
        ])
        .unwrap();
    assert_eq!(
        super::super::retained::snapshot(&snapshot) - before,
        mem::size_of::<ProjectRuleContext>() + "rule-1".len() + "Use tabs.".len()
    );
    let mut diagnostic = String::with_capacity(8192);
    diagnostic.push('x');
    let capacity = diagnostic.capacity();
    assert_eq!(StorageError::Io(diagnostic).allocation_bytes(), capacity);
}
fn empty() -> CommittedStatus {
    CommittedStatus::new(
        CommittedCompleteness::CompleteEmpty,
        CommittedFreshness::Current,
    )
}
#[test]
fn committed_constructor_validates_positions_head_status_and_incarnation_bytes() {
    let id = SessionId::new("session").unwrap();
    for incarnation in ["x".repeat(128), "é".repeat(64)] {
        let mut external = String::with_capacity(8 * 1024 * 1024);
        external.push_str(&incarnation);
        let view = CommittedSession::new(id.clone(), external, 0, 0, 0, None, empty()).unwrap();
        assert_eq!(view.incarnation(), incarnation);
        assert_eq!(view.clone().incarnation(), incarnation);
    }
    for incarnation in ["x".repeat(129), "é".repeat(65), " ".repeat(128)] {
        assert!(matches!(
            CommittedSession::new(id.clone(), incarnation, 0, 0, 0, None, empty()),
            Err(StorageError::Corrupt(_))
        ));
    }
    for (a, d, head) in [(2, 1, 1), (1, 1, 0), (1, 1, 2)] {
        assert!(matches!(
            CommittedSession::new(id.clone(), "incarnation".into(), a, d, head, None, empty()),
            Err(StorageError::Corrupt(_))
        ));
    }
    let stale = CommittedStatus::new(
        CommittedCompleteness::CompleteEmpty,
        CommittedFreshness::Stale,
    );
    assert!(CommittedSession::new(id.clone(), "incarnation".into(), 1, 1, 2, None, stale).is_ok());
    let contradictory =
        CommittedStatus::new(CommittedCompleteness::Complete, CommittedFreshness::Current);
    assert!(matches!(
        CommittedSession::new(id, "incarnation".into(), 0, 0, 0, None, contradictory),
        Err(StorageError::Corrupt(_))
    ));
}
