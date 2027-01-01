use nessa_agent_domain::agent_execution::leases::{
    EnvironmentRef, LeaseCleanup, LeaseEndCause, LeasePhase, LeaseRefusal, LeaseRevision,
    SandboxProfile,
};
use nessa_agent_ports::agent_execution::sessions::{CurrentLease, CurrentLeaseState, LeaseRecord};
use nessa_session_view::view::{
    ConversationLeaseCause, ConversationLeaseCleanup, ConversationLeaseEnvironment,
    ConversationLeaseRefusal, ConversationLeaseSandbox, ConversationLeaseState,
    ConversationLeaseView,
};

pub fn lease_view(current: &CurrentLease) -> ConversationLeaseView {
    let mut view = ConversationLeaseView {
        state: ConversationLeaseState::Unreadable,
        revision: None,
        environment: None,
        host: None,
        sandbox: None,
        cause: None,
        cleanup: None,
        refusal: None,
        dropped_events: 0,
        commands: None,
    };
    let terms = match current.state() {
        CurrentLeaseState::Unreadable { .. } => return view,
        CurrentLeaseState::Refused { refusal, .. } => {
            view.state = ConversationLeaseState::Refused;
            view.refusal = Some(match refusal {
                LeaseRefusal::SandboxUnavailable => ConversationLeaseRefusal::SandboxUnavailable,
                LeaseRefusal::EnvironmentUnreachable => {
                    ConversationLeaseRefusal::EnvironmentUnreachable
                }
                LeaseRefusal::EnvironmentVersionMismatch => {
                    ConversationLeaseRefusal::EnvironmentVersionMismatch
                }
                LeaseRefusal::EnvironmentBusy => ConversationLeaseRefusal::EnvironmentBusy,
                LeaseRefusal::AgentUnavailable | LeaseRefusal::EnvironmentNotGranted => {
                    ConversationLeaseRefusal::AgentUnavailable
                }
                LeaseRefusal::EnvironmentPlatformUnsupported => {
                    ConversationLeaseRefusal::EnvironmentPlatformUnsupported
                }
                LeaseRefusal::EnvironmentInstallFailed => {
                    ConversationLeaseRefusal::EnvironmentInstallFailed
                }
            });
            current.records().first().and_then(|record| match record {
                LeaseRecord::Refused { terms, .. } => Some(terms),
                _ => None,
            })
        }
        CurrentLeaseState::Held(lease) => {
            view.dropped_events = lease.dropped_events();
            view.commands = u64::try_from(lease.commands().len())
                .ok()
                .filter(|live| *live > 0);
            let (state, cause, cleanup) = match lease.phase() {
                LeasePhase::Live => (ConversationLeaseState::Live, None, None),
                LeasePhase::Ending { cause } => (ConversationLeaseState::Ending, Some(cause), None),
                LeasePhase::Ended { cause, cleanup } => {
                    (ConversationLeaseState::Ended, Some(cause), Some(cleanup))
                }
                LeasePhase::Interrupted {
                    cause,
                    late_cleanup,
                } => (
                    ConversationLeaseState::Interrupted,
                    Some(cause),
                    late_cleanup,
                ),
            };
            view.state = state;
            view.cause = cause.map(|cause| match cause {
                LeaseEndCause::Stopped => ConversationLeaseCause::Stopped,
                LeaseEndCause::Closed => ConversationLeaseCause::Closed,
                LeaseEndCause::Revoked => ConversationLeaseCause::Revoked,
                LeaseEndCause::Expired => ConversationLeaseCause::Expired,
                LeaseEndCause::Lost => ConversationLeaseCause::Lost,
                LeaseEndCause::Idle => ConversationLeaseCause::Idle,
            });
            view.cleanup = cleanup.map(|cleanup| match cleanup {
                LeaseCleanup::Confirmed { forced: false } => ConversationLeaseCleanup::Confirmed,
                LeaseCleanup::Confirmed { forced: true } => ConversationLeaseCleanup::Forced,
                LeaseCleanup::NotHeld => ConversationLeaseCleanup::NotHeld,
            });
            Some(lease.terms())
        }
    };
    view.revision = current.revision().map(LeaseRevision::get);
    if let Some(terms) = terms {
        view.environment = Some(match &terms.environment {
            EnvironmentRef::Here => ConversationLeaseEnvironment::Here,
            EnvironmentRef::Boat => ConversationLeaseEnvironment::Boat,
            EnvironmentRef::Ssh(host) => {
                view.host = Some(host.as_str().to_owned());
                ConversationLeaseEnvironment::Ssh
            }
            EnvironmentRef::Peer(peer) => {
                view.host = Some(peer.name());
                ConversationLeaseEnvironment::Peer
            }
            EnvironmentRef::OrgSandbox => ConversationLeaseEnvironment::OrgSandbox,
        });
        view.sandbox = Some(match terms.sandbox {
            SandboxProfile::HarnessDefault => ConversationLeaseSandbox::HarnessDefault,
            SandboxProfile::None => ConversationLeaseSandbox::None,
        });
    }
    view
}
