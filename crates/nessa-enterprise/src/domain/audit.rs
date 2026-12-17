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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ImpossibleAudit(pub &'static str);

impl AuditEntry {
    pub fn restored(
        enterprise: EnterpriseId,
        actor: Actor,
        at_ms: u64,
        cause: AuditCause,
        outcome: AuditOutcome,
    ) -> Result<Self, ImpossibleAudit> {
        let entry = Self {
            enterprise,
            actor,
            at_ms,
            cause,
            outcome,
        };
        entry.possible()?;
        Ok(entry)
    }

    pub(crate) fn possible(&self) -> Result<(), ImpossibleAudit> {
        let refuse = |why| Err(ImpossibleAudit(why));
        let AuditCause::Request {
            enterprise: asked,
            before,
            permission,
            ..
        } = &self.cause
        else {
            return match self.outcome {
                AuditOutcome::Founded { .. } => Ok(()),
                _ => refuse("only a founding founds, and a founding only founds"),
            };
        };
        if permission.checked_at != *before {
            return refuse("a request is decided on the revision its permission was checked at");
        }
        let next = before.next();
        match &self.outcome {
            AuditOutcome::Founded { .. } => refuse("a request never founds an enterprise"),
            AuditOutcome::Refused(refusal) => {
                if self.enterprise != *asked {
                    refuse("a refusal is recorded on the enterprise asked")
                } else if !permission.allowed && *refusal != Refusal::NotPermitted {
                    refuse("a request policy denied is refused as not permitted")
                } else {
                    Ok(())
                }
            }
            _ if !permission.allowed => refuse("a request policy denied changes nothing"),
            AuditOutcome::Committed {
                revision,
                retired,
                created,
            } => {
                if self.enterprise != *asked || Some(*revision) != next {
                    refuse("a commit is the next revision of the enterprise asked")
                } else if retired.as_ref() == Some(asked)
                    || created.as_ref() == Some(asked)
                    || (retired.is_some() && retired == created)
                {
                    refuse("a commit retires and creates enterprises other than its own")
                } else {
                    Ok(())
                }
            }
            AuditOutcome::RetiredInto {
                enterprise,
                revision,
            } => {
                if enterprise != asked || self.enterprise == *asked || Some(*revision) != next {
                    refuse("a retirement names the next revision of the enterprise asked")
                } else {
                    Ok(())
                }
            }
            AuditOutcome::SplitFrom { enterprise, .. } => {
                if enterprise != asked || self.enterprise == *asked {
                    refuse("a split names the enterprise asked as its source")
                } else {
                    Ok(())
                }
            }
        }
    }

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
