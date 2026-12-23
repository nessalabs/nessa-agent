use nessa_conversation::mcp_apps_wire::remote_details;
use nessa_conversation::mcp_servers::application::{
    EditProblem, InspectFailure, McpServerSettingsError, ServerProblem,
};
use nessa_gateway_frame::Refused;
use nessa_product_values::ErrorCode;
use nessa_protocol::product::generated::{
    McpServerProblemCode, McpServersAuditUnavailableDetails, McpServersAuthorizationHeldDetails,
    McpServersInvalidDetails, McpServersRevisionConflictDetails,
    McpServersStorageUnavailableDetails,
};
use nessa_protocol::product::methods::{
    McpServersAuthorizeError, McpServersInspectError, McpServersListError, McpServersRemoveError,
    McpServersRevokeError, McpServersSaveError,
};
use serde_json::Value;

pub(super) trait FromSettings: ErrorCode + Sized {
    fn of(error: McpServerSettingsError) -> Self;
}

pub(super) fn refused<E: FromSettings>(error: McpServerSettingsError) -> Refused<E> {
    if may_have_happened(&error) {
        Refused::Unknown(E::of(error))
    } else {
        Refused::Because(E::of(error))
    }
}

fn may_have_happened(error: &McpServerSettingsError) -> bool {
    match error {
        McpServerSettingsError::StorageUnavailable { applied } => *applied,
        McpServerSettingsError::AuditUnavailable { applied, cause } => {
            *applied || cause.as_deref().is_some_and(may_have_happened)
        }
        McpServerSettingsError::AuthorizationHeld => true,
        McpServerSettingsError::Inspect(failure) => {
            failure.started()
                || matches!(
                    failure,
                    InspectFailure::Unreachable | InspectFailure::SessionCollision
                )
        }
        McpServerSettingsError::Invalid(_)
        | McpServerSettingsError::ReservedName
        | McpServerSettingsError::NotFound
        | McpServerSettingsError::RevisionConflict { .. }
        | McpServerSettingsError::Busy
        | McpServerSettingsError::ConfigInvalid
        | McpServerSettingsError::ConfigTooLarge
        | McpServerSettingsError::Stopping => false,
    }
}

fn unstored(applied: bool) -> McpServersStorageUnavailableDetails {
    McpServersStorageUnavailableDetails { applied }
}

pub(super) fn moved(revision: String) -> McpServersRevisionConflictDetails {
    McpServersRevisionConflictDetails { revision }
}

fn unrecorded<E: FromSettings>(
    applied: bool,
    cause: Option<Box<McpServerSettingsError>>,
) -> McpServersAuditUnavailableDetails {
    let code = cause.map(|cause| Value::from(E::of(*cause).code()));
    McpServersAuditUnavailableDetails {
        applied,
        code: code.and_then(|code| serde_json::from_value(code).ok()),
    }
}

macro_rules! from_settings {
    ($($error:ident { $($pattern:pat => $because:expr,)* } never { $never:pat })*) => {$(
        impl FromSettings for $error {
            fn of(error: McpServerSettingsError) -> Self {
                use McpServerSettingsError as Why;
                let happened = may_have_happened(&error);
                match error {
                    Why::ConfigInvalid => Self::McpServersConfigInvalid,
                    Why::StorageUnavailable { applied } => {
                        Self::McpServersStorageUnavailable(unstored(applied))
                    }
                    $($pattern => $because,)*
                    $never => Self::McpServersStorageUnavailable(unstored(happened)),
                }
            }
        }
    )*};
}

from_settings! {
    McpServersListError {
        Why::ConfigTooLarge => Self::McpServersConfigTooLarge(None),
    } never {
        Why::Invalid(_) | Why::ReservedName | Why::NotFound | Why::RevisionConflict { .. }
        | Why::Busy | Why::Stopping | Why::AuditUnavailable { .. } | Why::Inspect(_)
        | Why::AuthorizationHeld
    }
    McpServersSaveError {
        Why::Invalid(problem) => Self::McpServersInvalid(problem_details(problem)),
        Why::ReservedName => Self::McpServersReservedName,
        Why::NotFound => Self::McpServersNotFound,
        Why::RevisionConflict { revision } => Self::McpServersRevisionConflict(moved(revision)),
        Why::Busy => Self::McpServersBusy,
        Why::ConfigTooLarge => Self::McpServersConfigTooLarge(None),
        Why::Stopping => Self::McpServersStopping,
        Why::AuditUnavailable { applied, cause } => {
            Self::AuditUnavailable(unrecorded::<Self>(applied, cause))
        },
        Why::AuthorizationHeld => Self::McpServersAuthorizationHeld(
            McpServersAuthorizationHeldDetails { applied: true },
        ),
    } never { Why::Inspect(_) }
    McpServersRemoveError {
        Why::ReservedName => Self::McpServersReservedName,
        Why::NotFound => Self::McpServersNotFound,
        Why::RevisionConflict { revision } => Self::McpServersRevisionConflict(moved(revision)),
        Why::Busy => Self::McpServersBusy,
        Why::ConfigTooLarge => Self::McpServersConfigTooLarge(None),
        Why::Stopping => Self::McpServersStopping,
        Why::AuditUnavailable { applied, cause } => {
            Self::AuditUnavailable(unrecorded::<Self>(applied, cause))
        },
        Why::AuthorizationHeld => Self::McpServersAuthorizationHeld(
            McpServersAuthorizationHeldDetails { applied: true },
        ),
    } never { Why::Invalid(_) | Why::Inspect(_) }
    McpServersInspectError {
        Why::ReservedName => Self::McpServersReservedName,
        Why::NotFound => Self::McpServersNotFound,
        Why::Busy => Self::McpServersBusy,
        Why::ConfigTooLarge => Self::McpServersConfigTooLarge(None),
        Why::Stopping => Self::McpServersStopping,
        Why::AuditUnavailable { applied, cause } => {
            Self::AuditUnavailable(unrecorded::<Self>(applied, cause))
        },
        Why::Inspect(failure) => unread(failure),
    } never { Why::Invalid(_) | Why::RevisionConflict { .. } | Why::AuthorizationHeld }
    McpServersAuthorizeError {
        Why::ConfigTooLarge => Self::McpServersConfigTooLarge(None),
    } never {
        Why::Invalid(_) | Why::ReservedName | Why::NotFound | Why::RevisionConflict { .. }
        | Why::Busy | Why::Stopping | Why::AuditUnavailable { .. } | Why::Inspect(_)
        | Why::AuthorizationHeld
    }
    McpServersRevokeError {
        Why::ConfigTooLarge => Self::McpServersConfigTooLarge(None),
    } never {
        Why::Invalid(_) | Why::ReservedName | Why::NotFound | Why::RevisionConflict { .. }
        | Why::Busy | Why::Stopping | Why::AuditUnavailable { .. } | Why::Inspect(_)
        | Why::AuthorizationHeld
    }
}

fn unread(failure: InspectFailure) -> McpServersInspectError {
    use McpServersInspectError as Because;
    match failure {
        InspectFailure::Invalid(problem) => {
            Because::McpServersInvalid(problem_details(EditProblem::Server(problem)))
        }
        InspectFailure::Stopping => Because::McpServersStopping,
        InspectFailure::StartFailed => Because::McpServerStartFailed,
        InspectFailure::TimedOut => Because::McpServerTimedOut,
        InspectFailure::Gone => Because::McpServerGone,
        InspectFailure::Malformed => Because::McpServerMalformed,
        InspectFailure::RemoteError { code, message } => {
            Because::McpServerRemoteError(remote_details(code, &message))
        }
        InspectFailure::Unreachable => Because::McpServerUnreachable,
        InspectFailure::Unauthorized => Because::McpServerUnauthorized,
        InspectFailure::InsufficientScope => Because::McpServerInsufficientScope,
        InspectFailure::SessionCollision => Because::McpServerSessionCollision,
    }
}

fn problem_details(problem: EditProblem) -> McpServersInvalidDetails {
    use McpServerProblemCode as Code;
    let (problem, server, name) = match problem {
        EditProblem::Server(problem) => match problem {
            ServerProblem::TooMany => (Code::TooMany, None, None),
            ServerProblem::DuplicateName { server } => (Code::DuplicateName, Some(server), None),
            ServerProblem::Name { server } => (Code::Name, Some(server), None),
            ServerProblem::Command { server } => (Code::Command, Some(server), None),
            ServerProblem::Arguments { server } => (Code::Arguments, Some(server), None),
            ServerProblem::EnvironmentName { server, name } => {
                (Code::EnvironmentName, Some(server), Some(name))
            }
            ServerProblem::ReservedEnvironmentName { server, name } => {
                (Code::ReservedEnvironmentName, Some(server), Some(name))
            }
            ServerProblem::EnvironmentValue { server, name } => {
                (Code::EnvironmentValue, Some(server), Some(name))
            }
            ServerProblem::Url { server } => (Code::Url, Some(server), None),
            ServerProblem::DuplicateServerId { server } => {
                (Code::DuplicateServerId, Some(server), None)
            }
        },
        EditProblem::EnvironmentValueMissing { server, name } => {
            (Code::EnvironmentValueMissing, Some(server), Some(name))
        }
        EditProblem::EnvironmentNameRepeated { server, name } => {
            (Code::EnvironmentNameRepeated, Some(server), Some(name))
        }
    };
    McpServersInvalidDetails {
        problem,
        server,
        name,
    }
}
