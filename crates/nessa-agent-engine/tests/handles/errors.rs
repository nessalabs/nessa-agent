//! One old error, read as each operation's own. Every variant of both is reached.
use super::{
    aftermath, close_failure, question_failure, queue_failure, recovery_failure, review_failure,
    send_failure, settle_failure, start_failure, steer_failure, stop_failure, Lost, Refused,
};
use crate::agent_execution::{
    agents::{
        AgentError, AgentExit, AgentStartupContext, AgentStartupPhase, AgentStartupStep,
        AttachmentFailureCode, AttachmentPhase, MessageRecord, ProviderDiagnostic, RecoveryFailure,
        StopFailure, Stopped, UsageLimit as SavedLimit, UsageLimitKind, UsageLimitProvider,
    },
    hooks::{HookError, HookFailure},
    permissions::PermissionSelectionState,
    providers::{CloseOutcome, ImageInputRefusal, UserFileError, UserImageError},
    sessions::{SteeringFailure, StorageError, UnknownApp},
};
use crate::handles::*;
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, SchedulingError};

fn boxed(error: AgentError) -> Box<AgentError> {
    Box::new(error)
}
fn io() -> StorageError {
    StorageError::Io("disk".into())
}
fn step() -> AgentStartupStep {
    AgentStartupStep::new(AgentStartupPhase::Session, AgentStartupContext::Restored)
}
fn said(words: &str) -> Option<ProviderDiagnostic> {
    Some(ProviderDiagnostic::new(words))
}
fn hook(error: HookError) -> HookFailure {
    HookFailure { index: 0, error }
}
fn limit() -> SavedLimit {
    SavedLimit::timed_reset(
        UsageLimitProvider::of(nessa_types::agents::AgentId::CLAUDE),
        UsageLimitKind::FiveHour,
        7,
        said("come back"),
    )
}

/// Every single failure, and what each operation calls it.
fn singles() -> Vec<(AgentError, Named)> {
    let lost = || ProviderFault::Lost("pipe".into());
    vec![
        (
            AgentError::AttachmentUnavailable(AttachmentPhase::Absent),
            Named::start(phase(AttachmentPhase::Absent)),
        ),
        (
            AgentError::AttachmentAuthorizationStale,
            Named::start(StartFault::Closed),
        ),
        (
            AgentError::OutputRetentionLimit,
            Named::turn(TurnFault::OutputLimit),
        ),
        (AgentError::DiagnosticLimit, Named::unresolved()),
        (
            AgentError::Configuration("mode".into()),
            Named::start(StartFault::Settings("mode".into())),
        ),
        (AgentError::SubmissionConflict, Named::Taken),
        (
            AgentError::Scheduling(SchedulingError::Duplicate),
            Named::Taken,
        ),
        (AgentError::Scheduling(SchedulingError::Full), Named::Full),
        (
            AgentError::Scheduling(SchedulingError::InvalidCapacity),
            Named::start(StartFault::Settings(
                SchedulingError::InvalidCapacity.to_string(),
            )),
        ),
        (AgentError::SubmissionUnresolved, Named::unresolved()),
        (AgentError::SteeringUnconfirmed, Named::unresolved()),
        (AgentError::Storage(io()), Named::Store),
        (
            AgentError::Unsupported("images".into()),
            Named::start(StartFault::Unsupported("images".into())),
        ),
        (
            AgentError::InvalidInput("empty".into()),
            Named::Input(InputRefusal::Invalid("empty".into())),
        ),
        (AgentError::RefusedAfterSave, Named::unresolved()),
        (AgentError::AfterSaveUnavailable, Named::unresolved()),
        (
            AgentError::UnknownApp(UnknownApp::NoMcpToolCall),
            Named::Input(InputRefusal::UnknownApp(UnknownApp::NoMcpToolCall)),
        ),
        (
            AgentError::UserImage(UserImageError::Missing),
            Named::Input(InputRefusal::ImageBytes(UserImageError::Missing)),
        ),
        (
            AgentError::UserFile(UserFileError::NotHeld),
            Named::Input(InputRefusal::File(UserFileError::NotHeld)),
        ),
        (
            AgentError::ImageInputRefused(ImageInputRefusal::NotOffered),
            Named::Input(InputRefusal::Image(ImageInputRefusal::NotOffered)),
        ),
        (
            AgentError::MessageTooLarge {
                encoded_bytes: 9,
                max_bytes: 8,
            },
            Named::Input(InputRefusal::TooLarge { bytes: 9, limit: 8 }),
        ),
        (AgentError::Busy, Named::unresolved()),
        (
            AgentError::ApprovalModeChanged,
            Named::Input(InputRefusal::AccessChanged),
        ),
        (AgentError::Closed, Named::Closed),
        (AgentError::StalePermission, Named::unresolved()),
        (
            AgentError::Protocol("json".into()),
            Named::Provider(ProviderFault::BrokeProtocol("json".into())),
        ),
        (
            AgentError::AgentUnavailable,
            Named::start(StartFault::NotOffered),
        ),
        (
            AgentError::AuthenticationRequired {
                diagnostic: said("log in"),
            },
            Named::Provider(ProviderFault::SignIn {
                said: Some("log in".into()),
            }),
        ),
        (
            AgentError::ContextNotRestored { diagnostic: None },
            Named::start(StartFault::ContextNotRestored { said: None }),
        ),
        (
            AgentError::Provider {
                code: -3,
                diagnostic: None,
            },
            Named::Provider(ProviderFault::Refused {
                code: -3,
                said: None,
            }),
        ),
        (
            AgentError::Transport("pipe".into()),
            Named::Provider(lost()),
        ),
        (
            AgentError::AgentExited(AgentExit {
                code: Some(2),
                signal: None,
            }),
            Named::Provider(ProviderFault::Exited(AgentExit {
                code: Some(2),
                signal: None,
            })),
        ),
        (AgentError::Deadline, Named::Provider(ProviderFault::Silent)),
        (
            AgentError::StartupDeadline(step()),
            Named::start(StartFault::TookTooLong(step())),
        ),
        (
            AgentError::Backpressure,
            Named::Provider(ProviderFault::Overran),
        ),
        (AgentError::CleanupUncertain, Named::unresolved()),
        (AgentError::AuditFailure, Named::Audit),
        (
            AgentError::BeforeInvocationHook(hook(HookError::Failed("no".into()))),
            Named::turn(TurnFault::HookRefused("a hook refused the turn: no".into())),
        ),
    ]
}

fn phase(phase: AttachmentPhase) -> StartFault {
    match start_failure(&AgentError::AttachmentUnavailable(phase), None) {
        StartError::Failed { why, .. } => why,
        StartError::Left { .. } => panic!("nothing is left"),
    }
}

/// What the operations say of one failure.
#[derive(Debug)]
enum Named {
    Closed,
    Full,
    Taken,
    Store,
    Audit,
    Input(InputRefusal),
    Provider(ProviderFault),
    Start(StartFault),
    /// Only a turn has a name for it; a send cannot tell.
    Turn(TurnFault),
}

impl Named {
    fn start(why: StartFault) -> Self {
        Self::Start(why)
    }
    fn turn(why: TurnFault) -> Self {
        Self::Turn(why)
    }
    fn unresolved() -> Self {
        Self::Turn(TurnFault::Interrupted)
    }
}

fn sent(error: &AgentError) -> SendError {
    let refused = Refused {
        start: None,
        held: false,
        stopped: Some(Stopped::ByCaller),
    };
    send_failure(error, refused)
}

#[test]
fn spec_embed_005_every_failure_has_a_name_in_each_operation() {
    for (error, named) in singles() {
        let send = sent(&error);
        let turn = TurnError::new(&error, None);
        let start = start_failure(&error, None);
        match &named {
            Named::Closed => {
                assert!(matches!(send, SendError::Closed));
                assert_eq!(turn.why(), &TurnFault::Closed);
                assert_eq!(start.why(), &StartFault::Closed);
            }
            Named::Full => {
                assert!(matches!(send, SendError::Full));
                assert_eq!(turn.why(), &TurnFault::Interrupted);
            }
            Named::Taken => {
                assert!(matches!(send, SendError::IdTaken));
                assert_eq!(turn.why(), &TurnFault::Interrupted);
            }
            Named::Store => {
                assert!(matches!(&send, SendError::NotSaved { why, .. } if *why == io()));
                assert_eq!(turn.why(), &TurnFault::Unsaved(io()));
                assert_eq!(start.why(), &StartFault::Store(io()));
            }
            Named::Audit => {
                let missing = StartFault::Unrecorded(EvidenceFault::Audit);
                assert!(matches!(&send, SendError::NotReady(why) if *why == missing));
                assert_eq!(turn.why(), &TurnFault::Unrecorded);
                assert_eq!(start.why(), &missing);
            }
            Named::Input(why) => {
                assert!(matches!(&send, SendError::Refused(got) if got == why));
                assert_eq!(turn.why(), &TurnFault::Refused(why.clone()));
                assert_eq!(start.why(), &StartFault::Input(why.clone()));
            }
            Named::Provider(why) => {
                let fault = StartFault::Provider(why.clone());
                assert!(matches!(&send, SendError::NotReady(got) if *got == fault));
                assert_eq!(turn.why(), &TurnFault::Provider(why.clone()));
                assert_eq!(start.why(), &fault);
            }
            Named::Start(why) => {
                assert!(matches!(&send, SendError::NotReady(got) if got == why));
                assert_eq!(turn.why(), &TurnFault::NotStarted(why.clone()));
                assert_eq!(start.why(), why);
            }
            Named::Turn(why) => {
                assert_eq!(turn.why(), why, "{error:?}");
                let left = matches!(error, AgentError::CleanupUncertain);
                let unknown = matches!(
                    send,
                    SendError::Unresolved
                        | SendError::HostRefused
                        | SendError::HostUnavailable
                        | SendError::Unanswered
                );
                assert_eq!(unknown, !left, "{error:?}");
            }
        }
        let interrupted = turn.why() == &TurnFault::Interrupted;
        assert_eq!(turn.also().is_empty(), !interrupted, "{error:?}");
        for sentence in [send.to_string(), turn.to_string(), start.to_string()] {
            assert!(
                !sentence.contains("::") && !sentence.contains("{"),
                "{sentence}"
            );
        }
        assert_eq!(aftermath(&error).iter().count(), 1);
    }
}

#[test]
fn spec_embed_005_usage_limit_keeps_what_lifts_it() {
    let turn = TurnError::new(&AgentError::UsageLimitReached(limit()), None);
    let found = turn.usage_limit().expect("the turn hit a limit");
    assert_eq!(found.resets_at_ms(), Some(7));
    assert!(!found.needs_a_person());
    assert_eq!(found.said(), Some("come back"));
    assert!(turn.waits_before_resume());
    assert_eq!(
        turn.why(),
        &TurnFault::Provider(ProviderFault::UsageLimit(found.clone()))
    );

    let person = SavedLimit::user_action(
        UsageLimitProvider::of(nessa_types::agents::AgentId::CLAUDE),
        UsageLimitKind::Overage,
        None,
    );
    let turn = TurnError::new(&AgentError::UsageLimitReached(person), None);
    assert!(turn.usage_limit().expect("a limit").needs_a_person());
}

#[test]
fn spec_embed_005_first_failure_is_the_reason_and_the_rest_follow() {
    let pipe = || boxed(AgentError::Transport("pipe".into()));
    let lost = || TurnFault::Provider(ProviderFault::Lost("pipe".into()));
    let cases = [
        (
            AgentError::ExecutionObservation {
                error: boxed(AgentError::AuditFailure),
                execution_result: Some(Box::new(Err(*pipe()))),
            },
            1,
        ),
        (
            AgentError::ExecutionObservation {
                error: pipe(),
                execution_result: Some(Box::new(Err(*pipe()))),
            },
            0,
        ),
        (
            AgentError::ExecutionObservation {
                error: pipe(),
                execution_result: None,
            },
            0,
        ),
        (
            AgentError::MultipleOperationFailures {
                first_error: pipe(),
                subsequent_error: boxed(AgentError::Storage(io())),
            },
            1,
        ),
        (
            AgentError::OperationAndCleanupFailure {
                operation_error: pipe(),
                cleanup_error: boxed(AgentError::CleanupUncertain),
            },
            1,
        ),
        (
            AgentError::StorageAfterExecution {
                error: io(),
                execution_result: Box::new(Err(*pipe())),
            },
            1,
        ),
        (
            AgentError::PermissionAnswerDeliveryAndAuditFailure {
                delivery_error: pipe(),
                cleanup_error: Some(boxed(AgentError::CleanupUncertain)),
            },
            2,
        ),
        (
            AgentError::AfterInvocationHooks {
                failures: vec![hook(HookError::Panicked)],
                execution_result: Box::new(Err(*pipe())),
            },
            1,
        ),
    ];
    for (error, more) in cases {
        let turn = TurnError::new(&error, None);
        assert_eq!(turn.why(), &lost(), "{error:?}");
        assert_eq!(turn.also().iter().count(), more, "{error:?}");
        assert!(turn.to_string().len() > turn.why().to_string().len() || more == 0);
    }
}

#[test]
fn spec_embed_005_a_known_outcome_is_kept() {
    let done = || Box::new(Ok(ExecutionOutcome::Completed));
    for error in [
        AgentError::StorageAfterExecution {
            error: io(),
            execution_result: done(),
        },
        AgentError::ExecutionObservation {
            error: boxed(AgentError::AuditFailure),
            execution_result: Some(done()),
        },
        AgentError::AfterInvocationHooks {
            failures: vec![hook(HookError::Failed("late".into()))],
            execution_result: done(),
        },
    ] {
        let turn = TurnError::new(&error, None);
        assert_eq!(
            turn.why(),
            &TurnFault::AfterEnd(ExecutionOutcome::Completed)
        );
        assert_eq!(turn.also().iter().count(), 1);
    }
}

#[test]
fn spec_embed_005_start_says_whether_the_program_may_still_run() {
    for (error, more) in [
        (
            AgentError::StorageInitialization {
                error: io(),
                cleanup_result: Box::new(Err(AgentError::CleanupUncertain)),
            },
            1,
        ),
        (
            AgentError::StorageDuringClose {
                error: io(),
                cleanup_result: Box::new(Ok(CloseOutcome { forced: false })),
            },
            0,
        ),
    ] {
        let start = start_failure(&error, None);
        let StartError::Failed { why, also } = &start else {
            panic!("nothing is left");
        };
        assert_eq!(why, &StartFault::Store(io()));
        assert_eq!(also.iter().count(), more);
        assert_eq!(start.applied(), Applied::No);
    }
    for (code, fault) in [
        (
            AttachmentFailureCode::Audit,
            StartFault::Unrecorded(EvidenceFault::Audit),
        ),
        (
            AttachmentFailureCode::Storage,
            StartFault::Unrecorded(EvidenceFault::Store),
        ),
        (AttachmentFailureCode::Provider, StartFault::Interrupted),
        (AttachmentFailureCode::Cleanup, StartFault::Interrupted),
        (
            AttachmentFailureCode::AgentUnavailable,
            StartFault::NotOffered,
        ),
        (
            AttachmentFailureCode::ContextNotRestored,
            StartFault::ContextNotRestored { said: None },
        ),
        (
            AttachmentFailureCode::AgentExited(AgentExit::default()),
            StartFault::Provider(ProviderFault::Exited(AgentExit::default())),
        ),
    ] {
        assert_eq!(phase(AttachmentPhase::Failed(code)), fault);
    }
}

#[test]
fn spec_embed_006_send_says_whether_the_message_may_be_there() {
    let unsaved = |held| {
        let refused = Refused {
            start: None,
            held,
            stopped: None,
        };
        send_failure(&AgentError::Storage(io()), refused).applied()
    };
    assert_eq!(unsaved(false), Applied::No);
    assert_eq!(unsaved(true), Applied::Unknown);
    let not_ready = send_failure(
        &AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
            AttachmentFailureCode::Provider,
        )),
        Refused {
            start: Some(AgentError::Transport("pipe".into())),
            held: false,
            stopped: None,
        },
    );
    assert!(matches!(
        &not_ready,
        SendError::NotReady(StartFault::Provider(ProviderFault::Lost(why))) if why == "pipe"
    ));
    for (error, applied) in [
        (AgentError::Closed, Applied::No),
        (AgentError::Scheduling(SchedulingError::Full), Applied::No),
        (AgentError::InvalidInput("empty".into()), Applied::No),
        (AgentError::SubmissionConflict, Applied::Unknown),
        (AgentError::SubmissionUnresolved, Applied::Unknown),
    ] {
        assert_eq!(sent(&error).applied(), applied, "{error:?}");
    }
    assert_eq!(not_ready.applied(), Applied::No);
}

#[test]
fn spec_embed_006_turn_reads_applied_from_the_record() {
    for (record, applied, owed) in [
        (None, Applied::Unknown, true),
        (Some((Applied::No, false)), Applied::No, false),
        (Some((Applied::Unknown, true)), Applied::Unknown, true),
    ] {
        let record = record.map(|(applied, owed)| MessageRecord {
            applied,
            owed,
            ran: true,
            ending: None,
        });
        let turn = TurnError::new(&AgentError::Closed, record);
        assert_eq!((turn.applied(), turn.owed()), (applied, owed));
    }
}

#[test]
fn spec_embed_005_send_says_how_the_agent_stopped() {
    for (stopped, named) in [
        (Some(Stopped::ByCaller), "is closed"),
        (Some(Stopped::NeedsClose), "has to be closed"),
        (Some(Stopped::Recovering), "recovers"),
        (None, "recovers"),
    ] {
        let refused = Refused {
            start: None,
            held: false,
            stopped,
        };
        let failure = send_failure(&AgentError::Closed, refused);
        assert!(failure.to_string().contains(named), "{failure}");
        assert_eq!(failure.applied(), Applied::No);
    }
}

#[test]
fn spec_embed_005_a_turn_that_was_never_given_did_not_start() {
    let record = |ran| MessageRecord {
        applied: Applied::Unknown,
        owed: true,
        ran,
        ending: None,
    };
    let lost = AgentError::Transport("pipe".into());
    let why = |ran| TurnError::new(&lost, Some(record(ran))).why().clone();
    let fault = ProviderFault::Lost("pipe".into());
    assert_eq!(
        why(false),
        TurnFault::NotStarted(StartFault::Provider(fault.clone()))
    );
    assert_eq!(why(true), TurnFault::Provider(fault));
}

#[test]
fn spec_embed_005_review_says_whether_it_still_waits() {
    use PermissionSelectionState::{Consumed, Pending, Unknown};
    let answer = |error: AgentError, selection| review_failure(&error, selection);
    for gone in [
        AgentError::StalePermission,
        AgentError::Closed,
        AgentError::AttachmentUnavailable(AttachmentPhase::Absent),
    ] {
        let failure = answer(gone, Pending);
        assert_eq!(failure, ReviewError::NotWaiting);
        assert_eq!(failure.applied(), Applied::No);
    }
    let invalid = answer(AgentError::InvalidInput("no".into()), Pending);
    assert_eq!(invalid, ReviewError::Invalid("no".into()));
    let unrecorded = answer(AgentError::AuditFailure, Consumed);
    let selection = Consumed;
    assert_eq!(unrecorded, ReviewError::Unrecorded { selection });
    assert_eq!(unrecorded.applied(), Applied::Unknown);
    let waits = answer(AgentError::AuditFailure, Pending);
    assert_eq!(waits.applied(), Applied::No);
    for (selection, applied) in [
        (Pending, Applied::No),
        (Consumed, Applied::Unknown),
        (Unknown, Applied::Unknown),
    ] {
        let failure = answer(AgentError::Transport("pipe".into()), selection);
        assert!(matches!(&failure, ReviewError::Undelivered { because, .. }
            if because.iter().count() == 1));
        assert_eq!(failure.applied(), applied);
        assert!(failure.to_string().ends_with("pipe"));
    }

    let asked = question_failure(&AgentError::InvalidInput("gone".into()), Unknown);
    assert_eq!(asked, ReviewError::NotWaiting);
    let lost = question_failure(&AgentError::Transport("pipe".into()), Unknown);
    assert_eq!(lost.applied(), Applied::Unknown);
    let closed = question_failure(&AgentError::Closed, Pending);
    assert_eq!(closed, ReviewError::NotWaiting);
    let unread = ReviewError::Unreadable("why".into());
    assert_eq!(unread.applied(), Applied::No);
    assert!(unread.to_string().ends_with("why"));
}

#[test]
fn spec_embed_023_a_stop_says_whether_it_may_have_reached_the_turn() {
    let lost = || AgentError::Transport("pipe".into());
    for (failure, applied, named) in [
        (StopFailure::Ended, Applied::No, "ended"),
        (StopFailure::Unsupported, Applied::No, "cannot stop"),
        (
            StopFailure::Asked(AgentError::Closed),
            Applied::Unknown,
            "may not",
        ),
        (StopFailure::Closing, Applied::No, "closing"),
        (StopFailure::Asked(lost()), Applied::Unknown, "pipe"),
        (
            StopFailure::Unsaved(AgentError::Storage(io())),
            Applied::Unknown,
            "is stopped",
        ),
    ] {
        let failure = stop_failure(failure);
        assert_eq!(failure.applied(), applied, "{failure}");
        assert!(failure.to_string().contains(named), "{failure}");
    }
}

#[test]
fn spec_embed_027_a_steer_says_whether_the_agent_may_have_it() {
    use SteeringFailure::{NotDelivered, Unconfirmed};
    let steer = |error: AgentError, lost: Option<(SteeringFailure, bool)>| {
        let refused = Refused {
            start: None,
            held: true,
            stopped: Some(Stopped::ByCaller),
        };
        let lost = lost.map(|(failure, cut)| Lost { failure, cut });
        steer_failure(&error, refused, lost)
    };
    let not = |cut| Some((NotDelivered, cut));
    let pipe = || AgentError::Transport("pipe".into());

    let busy = steer(AgentError::Busy, not(false));
    assert!(matches!(&busy, SendError::NotHandedOver(why) if why.iter().count() == 1));
    assert_eq!(busy.applied(), Applied::No);
    let gone = steer(pipe(), not(false));
    assert!(gone.to_string().ends_with("pipe"));
    let cut = steer(AgentError::Closed, not(true));
    assert!(matches!(cut, SendError::CutOff));
    assert_eq!(cut.applied(), Applied::Unknown);
    let silent = steer(pipe(), Some((Unconfirmed, true)));
    assert!(matches!(silent, SendError::Unanswered));
    assert_eq!(silent.applied(), Applied::Unknown);
    let refused = steer(AgentError::RefusedAfterSave, not(false));
    assert!(matches!(refused, SendError::HostRefused));
    assert_eq!(refused.applied(), Applied::No);
    let unable = steer(AgentError::AfterSaveUnavailable, not(false));
    assert!(matches!(unable, SendError::HostUnavailable));
    assert_eq!(unable.applied(), Applied::No);
    let mode = steer(AgentError::ApprovalModeChanged, not(false));
    assert!(matches!(
        mode,
        SendError::Refused(InputRefusal::AccessChanged)
    ));
    let taken = steer(AgentError::SubmissionConflict, not(false));
    assert!(matches!(taken, SendError::IdTaken));
    let unsaved = steer(AgentError::Storage(io()), None);
    assert!(matches!(unsaved, SendError::NotSaved { .. }));
}

#[test]
fn spec_embed_029_a_failed_recovery_says_whether_the_message_is_as_it_was() {
    use RecoveryFailure::{Exhausted, Failed, HeldBack, NotOwed};
    let absent = AgentError::AttachmentUnavailable(AttachmentPhase::Absent);
    for (failure, stopped, applied, named) in [
        (NotOwed, None, Applied::No, "not owed"),
        (HeldBack, None, Applied::No, "holds the message back"),
        (Exhausted, None, Applied::Unknown, "too often"),
        (
            Failed(AgentError::Closed),
            Some(Stopped::ByCaller),
            Applied::No,
            "is closed",
        ),
        (
            Failed(AgentError::Closed),
            Some(Stopped::Recovering),
            Applied::No,
            "",
        ),
        (Failed(absent), None, Applied::No, ""),
        (
            Failed(AgentError::Scheduling(SchedulingError::Full)),
            None,
            Applied::No,
            "wait already",
        ),
        (
            Failed(AgentError::ApprovalModeChanged),
            None,
            Applied::No,
            "",
        ),
        (
            Failed(AgentError::Storage(io())),
            None,
            Applied::Unknown,
            "disk",
        ),
        (
            Failed(AgentError::SubmissionConflict),
            None,
            Applied::Unknown,
            "next run",
        ),
        (
            Failed(AgentError::Deadline),
            None,
            Applied::Unknown,
            "audit",
        ),
    ] {
        let recovering = stopped == Some(Stopped::Recovering);
        let failure = recovery_failure(failure, stopped);
        assert_eq!(failure.applied(), applied, "{failure}");
        assert!(failure.to_string().contains(named), "{failure}");
        assert!(
            !recovering || matches!(&failure, RecoveryError::NotReady(StartFault::Interrupted))
        );
    }
    let unsaved = settle_failure(&AgentError::Storage(io()));
    assert!(matches!(unsaved, RecoveryError::NotSaved(why) if why == io()));
    let audit = settle_failure(&AgentError::AuditFailure);
    assert!(matches!(
        audit,
        RecoveryError::Unrecorded {
            turn: None,
            missing: EvidenceFault::Audit
        }
    ));
}

#[test]
fn spec_embed_024_a_change_of_the_queue_says_whether_it_was_made() {
    for (error, wanted) in [
        (AgentError::Closed, QueueError::Closed),
        (
            AgentError::InvalidInput("twice".into()),
            QueueError::Invalid("twice".into()),
        ),
        (
            AgentError::AuditFailure,
            QueueError::Unrecorded(EvidenceFault::Audit),
        ),
        (
            AgentError::Storage(io()),
            QueueError::Unrecorded(EvidenceFault::Store),
        ),
    ] {
        let unknown = !matches!(wanted, QueueError::Invalid(_));
        let failure = queue_failure(&error);
        assert_eq!(failure, wanted);
        assert_eq!(failure.applied() == Applied::Unknown, unknown);
        assert!(!failure.to_string().is_empty());
    }
    for failure in [
        QueueError::NotWaiting,
        QueueError::Changed,
        QueueError::SteeredFirst,
    ] {
        assert_eq!(failure.applied(), Applied::No, "{failure}");
    }
}

#[test]
fn spec_embed_005_close_says_what_is_left() {
    let kept = close_failure(
        &AgentError::AuditAndCleanupFailure,
        Some(Leftover::Program),
        true,
    );
    let CloseError::Kept { left, report } = &kept else {
        panic!("{kept:?}");
    };
    assert_eq!(*left, Leftover::Program);
    assert!(!report.released() && report.forced());
    assert_eq!(report.also().iter().count(), 2);

    for (error, missing) in [
        (AgentError::Storage(io()), EvidenceFault::Store),
        (AgentError::AuditFailure, EvidenceFault::Audit),
    ] {
        let failure = close_failure(&error, None, false);
        assert!(
            matches!(&failure, CloseError::Unrecorded { missing: got, report }
            if *got == missing && report.released())
        );
        assert_eq!(failure.applied(), Applied::Unknown);
    }
    let cut = close_failure(&AgentError::Closed, None, false);
    assert!(matches!(cut, CloseError::Interrupted { .. }));
    assert!(cut.report().released());
    for failure in [kept, cut] {
        assert!(failure.to_string().contains("clos"));
    }
}

#[test]
fn spec_embed_005_aftermath_is_bounded() {
    let mut error = AgentError::Protocol("0".into());
    for at in 1..100 {
        error = AgentError::MultipleOperationFailures {
            first_error: boxed(error),
            subsequent_error: boxed(AgentError::Protocol(at.to_string())),
        };
    }
    let turn = TurnError::new(&error, None);
    assert_eq!(turn.also().iter().count(), Aftermath::MOST);
    assert_eq!(
        turn.also().iter().last(),
        Some("more failed than is listed here")
    );
}
