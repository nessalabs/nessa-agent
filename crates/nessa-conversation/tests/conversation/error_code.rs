use super::error_code;
use crate::application::{ConversationError, DeletionFailures, StopCause};
use nessa_agent_domain::common::value_objects::ImageMediaType;
use nessa_agent_ports::agent_execution::{
    agents::{
        AgentError, AgentStartupContext, AgentStartupPhase, AgentStartupStep,
        AttachmentFailureCode, AttachmentPhase,
    },
    providers::UserImageError,
    sessions::UnknownApp,
};
use nessa_agent_ports::agent_execution::{providers::ImageInputRefusal, sessions::StorageError};
use nessa_product_values::shapes::SessionErrorCode;

#[test]
fn configuration_mismatch_is_not_a_transient_outage() {
    for error in [
        ConversationError::Storage(StorageError::IdentityMismatch),
        ConversationError::not_started(&AgentError::Storage(StorageError::IdentityMismatch)),
    ] {
        assert_eq!(error_code(&error), SessionErrorCode::SessionSetupChanged);
    }
    assert_eq!(
        error_code(&ConversationError::Unavailable),
        SessionErrorCode::Busy
    );
}

#[test]
fn a_remote_hosts_refusals_are_unavailable_and_never_this_gateways_configuration() {
    use nessa_agent_domain::agent_execution::leases::LeaseRefusal;
    for (refusal, code) in [
        (
            LeaseRefusal::EnvironmentUnreachable,
            SessionErrorCode::EnvironmentUnavailable,
        ),
        (
            LeaseRefusal::EnvironmentBusy,
            SessionErrorCode::EnvironmentUnavailable,
        ),
        (
            LeaseRefusal::AgentUnavailable,
            SessionErrorCode::EnvironmentUnavailable,
        ),
        (
            LeaseRefusal::EnvironmentNotGranted,
            SessionErrorCode::EnvironmentUnavailable,
        ),
        (
            LeaseRefusal::EnvironmentVersionMismatch,
            SessionErrorCode::EnvironmentUnavailable,
        ),
        (
            LeaseRefusal::EnvironmentPlatformUnsupported,
            SessionErrorCode::EnvironmentUnavailable,
        ),
        (
            LeaseRefusal::EnvironmentInstallFailed,
            SessionErrorCode::EnvironmentUnavailable,
        ),
        (
            LeaseRefusal::SandboxUnavailable,
            SessionErrorCode::SandboxUnavailable,
        ),
    ] {
        assert_eq!(error_code(&ConversationError::LeaseRefused(refusal)), code);
    }
    assert_eq!(
        error_code(&ConversationError::EnvironmentNotConfigured),
        SessionErrorCode::EnvironmentNotConfigured
    );
    assert_eq!(
        error_code(&ConversationError::PlacementUnreadable),
        SessionErrorCode::SessionUnreadable
    );
}

#[test]
fn startup_deadline_is_distinguished_from_other_agent_failures() {
    for phase in [
        AgentStartupPhase::Initialize,
        AgentStartupPhase::Session,
        AgentStartupPhase::Configure,
    ] {
        for context in [AgentStartupContext::New, AgentStartupContext::Restored] {
            let code = error_code(&ConversationError::not_started(
                &AgentError::StartupDeadline(AgentStartupStep::new(phase, context)),
            ));
            assert_eq!(code, SessionErrorCode::AgentStartupDeadline);
            assert_eq!(code.as_str(), "agent_startup_deadline");
        }
    }
    assert_eq!(
        error_code(&ConversationError::not_started(&AgentError::Deadline)),
        SessionErrorCode::AgentOperationFailed
    );
}

#[test]
fn attachment_readiness_and_stale_internal_authority_have_stable_codes() {
    for error in [
        AgentError::AttachmentUnavailable(AttachmentPhase::Absent),
        AgentError::AttachmentUnavailable(AttachmentPhase::Failed(AttachmentFailureCode::Provider)),
    ] {
        assert_eq!(
            error_code(&ConversationError::not_started(&error)),
            SessionErrorCode::AgentOperationFailed
        );
    }
}

#[test]
fn every_refusal_this_gateway_states_is_understood_by_the_client() {
    let client =
        include_str!("../../../../packages/nessa-client/src/application/conversation-refusals.ts");
    for error in [
        ConversationError::AgentNotConfigured,
        ConversationError::AgentUnsupported,
        ConversationError::Deleted,
        ConversationError::ModelNotOfferedByProvider,
    ] {
        let code = error_code(&error).as_str();
        assert!(
            client.contains(&format!("{code}:")),
            "the client does not recognize {code:?}"
        );
    }
    assert!(client.contains("not_supported:"));
    assert!(client.contains("share_comment_only:"));
}

#[test]
fn a_close_that_failed_twice_is_named_for_the_conversation_that_did_not_close() {
    let cleanup = || ConversationError::AttachmentCleanup {
        storage_failures: 1,
        audit_failures: 2,
    };
    for closed in [
        cleanup(),
        ConversationError::AttachmentRelease(Box::new(cleanup())),
    ] {
        assert_eq!(
            error_code(&closed),
            SessionErrorCode::AttachmentCleanupUnavailable
        );
    }
    for (agent, code) in [
        (
            ConversationError::Capacity,
            SessionErrorCode::SessionLimitReached,
        ),
        (
            ConversationError::AgentKept(StopCause::Unreleased.into()),
            SessionErrorCode::AgentOperationFailed,
        ),
    ] {
        let both = ConversationError::CloseIncomplete {
            agent: Box::new(agent),
            release: Box::new(cleanup()),
        };
        assert_eq!(error_code(&both), code);
    }
}

#[test]
fn an_image_message_refused_before_acceptance_says_which_kind_of_refusal_it_was() {
    for (error, code) in [
        (
            AgentError::ImageInputRefused(ImageInputRefusal::AgentDoesNotAccept),
            SessionErrorCode::ImageInputUnsupported,
        ),
        (
            AgentError::ImageInputRefused(ImageInputRefusal::NotOffered),
            SessionErrorCode::ImageInputUnsupported,
        ),
        (
            AgentError::ImageInputRefused(ImageInputRefusal::MediaType(ImageMediaType::Webp)),
            SessionErrorCode::InvalidRequest,
        ),
        (
            AgentError::ImageInputRefused(ImageInputRefusal::ImageTooLarge {
                size: 9,
                max_bytes: 6,
            }),
            SessionErrorCode::InvalidRequest,
        ),
        (
            AgentError::MessageTooLarge {
                encoded_bytes: 17,
                max_bytes: 16,
            },
            SessionErrorCode::InvalidRequest,
        ),
        (
            AgentError::UserImage(UserImageError::Missing),
            SessionErrorCode::AttachmentUnavailable,
        ),
    ] {
        assert_eq!(error_code(&ConversationError::not_started(&error)), code);
    }
    assert_eq!(
        error_code(&ConversationError::ImagesUnsupported),
        SessionErrorCode::ImageInputUnsupported
    );
}

#[test]
fn state_this_gateway_cannot_read_is_permanent_and_says_so_on_the_wire() {
    {
        let failure = AgentError::Storage(StorageError::Corrupt(
            "a saved message names a path no domain would accept".into(),
        ));
        assert_eq!(
            error_code(&ConversationError::not_started(&failure)),
            SessionErrorCode::SessionUnreadable
        );
    }

    for unreadable in [
        StorageError::Corrupt("a saved record is not this shape".into()),
        StorageError::AnotherVersion { found: None },
        StorageError::AnotherVersion { found: Some(2) },
    ] {
        assert_eq!(
            error_code(&ConversationError::Storage(unreadable.clone())),
            SessionErrorCode::SessionUnreadable
        );
        assert_eq!(
            error_code(&ConversationError::not_started(&AgentError::Storage(
                unreadable
            ))),
            SessionErrorCode::SessionUnreadable
        );
    }

    assert_eq!(
        error_code(&ConversationError::not_started(&AgentError::Storage(
            StorageError::IdentityMismatch
        ))),
        SessionErrorCode::SessionSetupChanged
    );

    for transient in [
        StorageError::Busy,
        StorageError::Io("the disk is full".into()),
        StorageError::Store("event identity points to a missing record".into()),
    ] {
        assert_eq!(
            error_code(&ConversationError::not_started(&AgentError::Storage(
                transient.clone()
            ))),
            SessionErrorCode::AgentOperationFailed
        );
        assert_eq!(
            error_code(&ConversationError::Storage(transient)),
            SessionErrorCode::Unavailable
        );
    }
}

#[test]
fn a_deleted_conversation_and_an_unfinished_deletion_have_their_own_codes() {
    assert_eq!(
        error_code(&ConversationError::Deleted),
        SessionErrorCode::SessionDeleted
    );
    let unfinished = |failures: DeletionFailures| {
        error_code(&ConversationError::DeletionIncomplete(Box::new(failures)))
    };
    let lost_evidence = || ConversationError::AttachmentCleanup {
        storage_failures: 0,
        audit_failures: 1,
    };
    let kept_files = || ConversationError::AttachmentCleanup {
        storage_failures: 1,
        audit_failures: 0,
    };
    for failures in [
        DeletionFailures {
            stop: Some(crate::application::StopFailure::Failed(
                StopCause::Unreleased.into(),
            )),
            ..DeletionFailures::default()
        },
        DeletionFailures {
            history: Some(ConversationError::Storage(StorageError::Busy)),
            ..DeletionFailures::default()
        },
        DeletionFailures {
            history_leased_elsewhere: true,
            ..DeletionFailures::default()
        },
        DeletionFailures {
            history_leased_elsewhere: true,
            attachments: Some(lost_evidence()),
            ..DeletionFailures::default()
        },
        DeletionFailures {
            summary: Some(ConversationError::Metadata),
            ..DeletionFailures::default()
        },
        DeletionFailures {
            attachments: Some(kept_files()),
            ..DeletionFailures::default()
        },
        DeletionFailures {
            history: Some(ConversationError::Storage(StorageError::Busy)),
            attachments: Some(lost_evidence()),
            ..DeletionFailures::default()
        },
        DeletionFailures {
            provider: Some(ConversationError::not_started(&AgentError::Deadline)),
            ..DeletionFailures::default()
        },
        DeletionFailures {
            provider: Some(ConversationError::not_started(&AgentError::Deadline)),
            attachments: Some(lost_evidence()),
            ..DeletionFailures::default()
        },
        DeletionFailures {
            another_attempt: true,
            ..DeletionFailures::default()
        },
        DeletionFailures {
            interrupted: true,
            attachments: Some(lost_evidence()),
            ..DeletionFailures::default()
        },
        DeletionFailures {
            tombstone: Some(ConversationError::Metadata),
            attachments: Some(lost_evidence()),
            ..DeletionFailures::default()
        },
    ] {
        assert_eq!(
            unfinished(failures.clone()),
            SessionErrorCode::SessionEraseIncomplete,
            "{failures:?}"
        );
    }
    for failures in [
        DeletionFailures {
            audit: Some(ConversationError::Audit),
            ..DeletionFailures::default()
        },
        DeletionFailures {
            audit: Some(ConversationError::Audit),
            attachments: Some(kept_files()),
            ..DeletionFailures::default()
        },
        DeletionFailures {
            attachments: Some(lost_evidence()),
            ..DeletionFailures::default()
        },
    ] {
        assert_eq!(
            unfinished(failures.clone()),
            SessionErrorCode::AuditUnavailable,
            "{failures:?}"
        );
    }
}

#[test]
fn each_app_refusal_is_on_the_wire_by_the_code_audit_names_it_with() {
    use crate::application::McpAppError;
    for error in [
        McpAppError::AppUnknown,
        McpAppError::ServerMismatch,
        McpAppError::ToolNotForApp,
        McpAppError::RequestTooLarge,
        McpAppError::SessionUnavailable,
        McpAppError::ApprovalDenied,
        McpAppError::ApprovalExpired,
        McpAppError::Cancelled,
        McpAppError::ResultTooLarge,
        McpAppError::TimedOut,
        McpAppError::Remote(None),
        McpAppError::Remote(Some((-32602, "bad".into()))),
        McpAppError::Busy,
        McpAppError::Unreachable,
        McpAppError::Unauthorized,
        McpAppError::InsufficientScope,
    ] {
        let code = error.code();
        assert_eq!(
            error_code(&ConversationError::McpApp(error.clone())),
            code,
            "{error:?}"
        );
    }
}

#[test]
fn a_message_naming_an_app_the_session_never_saw_is_an_invalid_request() {
    for unknown in [UnknownApp::NoMcpToolCall, UnknownApp::DifferentMcpTool] {
        assert_eq!(
            error_code(&ConversationError::not_started(&AgentError::UnknownApp(
                unknown
            ))),
            SessionErrorCode::InvalidRequest
        );
    }
}

#[test]
fn spec_agent_031_an_agent_no_longer_offered_is_agent_unavailable_wherever_it_was_noticed() {
    for error in [
        ConversationError::AgentUnavailable,
        ConversationError::not_started(&AgentError::AgentUnavailable),
        ConversationError::not_started(&AgentError::AttachmentUnavailable(
            AttachmentPhase::Failed(AttachmentFailureCode::AgentUnavailable),
        )),
    ] {
        assert_eq!(error_code(&error), SessionErrorCode::AgentUnavailable);
    }
    assert_eq!(
        error_code(&ConversationError::AgentNotConfigured),
        SessionErrorCode::AgentNotConfigured
    );
    assert_eq!(
        error_code(&ConversationError::not_started(
            &AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
                AttachmentFailureCode::Provider,
            ),)
        )),
        SessionErrorCode::AgentOperationFailed
    );
}
