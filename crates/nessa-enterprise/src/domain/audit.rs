use super::change::{Actor, Change, Permission, Refusal};
use super::values::{EnterpriseId, Revision};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuditOutcome {
    Founded {
        revision: Revision,
    },
    Committed {
        revision: Revision,
        retired: Option<EnterpriseId>,
        created: Option<EnterpriseId>,
    },
    Refused(Refusal),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuditCause {
    Founding,
    Request {
        before: Revision,
        change: Box<Change>,
        permission: Permission,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuditEntry {
    enterprise: EnterpriseId,
    actor: Actor,
    at_ms: u64,
    cause: AuditCause,
    outcome: AuditOutcome,
}

impl AuditEntry {
    pub fn founded(enterprise: EnterpriseId, revision: Revision, actor: Actor, at_ms: u64) -> Self {
        Self {
            enterprise,
            actor,
            at_ms,
            cause: AuditCause::Founding,
            outcome: AuditOutcome::Founded { revision },
        }
    }

    pub fn requested(
        enterprise: EnterpriseId,
        before: Revision,
        actor: Actor,
        change: Change,
        permission: Permission,
        at_ms: u64,
        outcome: AuditOutcome,
    ) -> Self {
        Self {
            enterprise,
            actor,
            at_ms,
            cause: AuditCause::Request {
                before,
                change: Box::new(change),
                permission,
            },
            outcome,
        }
    }

    pub fn enterprise(&self) -> &EnterpriseId {
        &self.enterprise
    }

    pub fn actor(&self) -> &Actor {
        &self.actor
    }

    pub fn at_ms(&self) -> u64 {
        self.at_ms
    }

    pub fn cause(&self) -> &AuditCause {
        &self.cause
    }

    pub fn outcome(&self) -> &AuditOutcome {
        &self.outcome
    }
}
