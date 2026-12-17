use super::change::{Actor, Change, Commit, Permission, Refusal};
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
    SplitFrom {
        enterprise: EnterpriseId,
        revision: Revision,
    },
    RetiredInto {
        enterprise: EnterpriseId,
        revision: Revision,
    },
    Refused(Refusal),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuditCause {
    Founding,
    Request {
        enterprise: EnterpriseId,
        before: Revision,
        change: Box<Change>,
        permission: Permission,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuditEntry {
    pub(crate) enterprise: EnterpriseId,
    pub(crate) actor: Actor,
    pub(crate) at_ms: u64,
    pub(crate) cause: AuditCause,
    pub(crate) outcome: AuditOutcome,
}

pub struct AuditedRequest<'a> {
    pub enterprise: &'a EnterpriseId,
    pub before: Revision,
    pub actor: &'a Actor,
    pub change: &'a Change,
    pub permission: Permission,
    pub at_ms: u64,
}

impl AuditedRequest<'_> {
    fn entry(&self, enterprise: EnterpriseId, outcome: AuditOutcome) -> AuditEntry {
        AuditEntry {
            enterprise,
            actor: self.actor.clone(),
            at_ms: self.at_ms,
            cause: AuditCause::Request {
                enterprise: self.enterprise.clone(),
                before: self.before,
                change: Box::new(self.change.clone()),
                permission: self.permission,
            },
            outcome,
        }
    }

    pub fn refused(&self, refusal: Refusal) -> AuditEntry {
        self.entry(self.enterprise.clone(), AuditOutcome::Refused(refusal))
    }

    pub fn committed(&self, commit: &Commit) -> Vec<AuditEntry> {
        let revision = commit.record.revision();
        let mut entries = vec![self.entry(
            commit.record.id().clone(),
            AuditOutcome::Committed {
                revision,
                retired: commit.retire.clone(),
                created: commit.create.as_ref().map(|created| created.id().clone()),
            },
        )];
        if let Some(retired) = &commit.retire {
            entries.push(self.entry(
                retired.clone(),
                AuditOutcome::RetiredInto {
                    enterprise: commit.record.id().clone(),
                    revision,
                },
            ));
        }
        if let Some(created) = &commit.create {
            entries.push(self.entry(
                created.id().clone(),
                AuditOutcome::SplitFrom {
                    enterprise: commit.record.id().clone(),
                    revision: created.revision(),
                },
            ));
        }
        entries
    }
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
