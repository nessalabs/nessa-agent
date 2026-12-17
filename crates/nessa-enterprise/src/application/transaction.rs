use super::ports::{StoreAnswer, StoreFacts, ViewAnswer};
use crate::domain::{
    decide, found, holder_among, not_modified, view_for, Actor, AuditEntry, AuditedRequest, Change,
    ChangeFacts, Decision, EnterpriseId, EnterpriseRecord, HeldMark, OrgHolder, Refusal, Revision,
};
use nessa_auth::domain::OrganizationId;
use std::cell::RefCell;
use std::collections::BTreeMap;

pub struct Writes<'a> {
    pub record: &'a EnterpriseRecord,
    pub before: Revision,
    pub retire: Option<(&'a EnterpriseId, Revision)>,
    pub create: Option<&'a EnterpriseRecord>,
}

pub trait StoreTransaction {
    type Error;

    fn current(
        &mut self,
        enterprise: &EnterpriseId,
    ) -> Result<Option<EnterpriseRecord>, Self::Error>;

    fn naming(
        &mut self,
        organization: &OrganizationId,
    ) -> Result<Vec<EnterpriseRecord>, Self::Error>;

    fn used(&mut self, enterprise: &EnterpriseId) -> Result<bool, Self::Error>;

    fn commit(&mut self, writes: Writes<'_>, entries: &[AuditEntry]) -> Result<(), Self::Error>;

    fn create(&mut self, record: &EnterpriseRecord, entry: &AuditEntry) -> Result<(), Self::Error>;

    fn append(&mut self, entries: &[AuditEntry]) -> Result<(), Self::Error>;
}

fn holder_in<T: StoreTransaction>(
    tx: &mut T,
    organization: &OrganizationId,
    seen: &mut BTreeMap<EnterpriseId, Revision>,
) -> Result<OrgHolder, T::Error> {
    let mut records = tx.naming(organization)?;
    records.sort_by(|left, right| left.id().cmp(right.id()));
    for record in &records {
        seen.insert(record.id().clone(), record.revision());
    }
    Ok(holder_among(organization, &records))
}

struct Asked<'t, T: StoreTransaction> {
    tx: RefCell<&'t mut T>,
    seen: RefCell<BTreeMap<EnterpriseId, Revision>>,
    failure: RefCell<Option<T::Error>>,
}

impl<'t, T: StoreTransaction> Asked<'t, T> {
    fn new(tx: &'t mut T) -> Self {
        Self {
            tx: RefCell::new(tx),
            seen: RefCell::new(BTreeMap::new()),
            failure: RefCell::new(None),
        }
    }

    fn holder(&self, organization: &OrganizationId) -> OrgHolder {
        let mut tx = self.tx.borrow_mut();
        match holder_in(&mut **tx, organization, &mut self.seen.borrow_mut()) {
            Ok(found) => found,
            Err(error) => {
                self.failure.borrow_mut().get_or_insert(error);
                OrgHolder::Unknown
            }
        }
    }

    fn finish(self) -> Result<(&'t mut T, BTreeMap<EnterpriseId, Revision>), T::Error> {
        match self.failure.into_inner() {
            Some(error) => Err(error),
            None => Ok((self.tx.into_inner(), self.seen.into_inner())),
        }
    }
}

pub fn apply_in<T: StoreTransaction>(
    tx: &mut T,
    enterprise: &EnterpriseId,
    expected: Revision,
    change: &Change,
    facts: &StoreFacts<'_>,
    max_age_ms: u64,
) -> Result<StoreAnswer, T::Error> {
    let Some(record) = tx.current(enterprise)? else {
        return Ok(StoreAnswer::UnknownEnterprise);
    };
    let asked = Asked::new(tx);
    let decision = decide(
        &record,
        expected,
        change,
        &ChangeFacts {
            actor: facts.actor,
            permission: facts.permission,
            now_ms: facts.now_ms,
            max_age_ms,
            holder: &|organization: &OrganizationId| asked.holder(organization),
        },
    );
    let (tx, seen) = asked.finish()?;
    let request = AuditedRequest {
        enterprise,
        before: record.revision(),
        actor: facts.actor,
        change,
        permission: facts.permission,
        at_ms: facts.now_ms,
    };
    let refusal = match decision {
        Decision::Committed(commit) => match &commit.create {
            Some(created) if tx.used(created.id())? => Refusal::EnterpriseIdTaken,
            _ => {
                let retire = match &commit.retire {
                    Some(retired) => {
                        let read = match seen.get(retired) {
                            Some(revision) => Some(*revision),
                            None => tx.current(retired)?.map(|found| found.revision()),
                        };
                        match read {
                            Some(revision) => Some((retired, revision)),
                            None => return Ok(StoreAnswer::Conflict),
                        }
                    }
                    None => None,
                };
                tx.commit(
                    Writes {
                        record: &commit.record,
                        before: record.revision(),
                        retire,
                        create: commit.create.as_ref(),
                    },
                    &request.committed(&commit),
                )?;
                return Ok(StoreAnswer::Committed(commit.record.revision()));
            }
        },
        Decision::Unchanged => return Ok(StoreAnswer::Unchanged),
        Decision::Conflict => return Ok(StoreAnswer::Conflict),
        Decision::Refused(refusal) => refusal,
    };
    tx.append(&[request.refused(refusal)])?;
    Ok(StoreAnswer::Refused(refusal))
}

pub fn found_in<T: StoreTransaction>(
    tx: &mut T,
    record: &EnterpriseRecord,
    actor: &Actor,
    now_ms: u64,
) -> Result<StoreAnswer, T::Error> {
    if tx.used(record.id())? {
        return Ok(StoreAnswer::Refused(Refusal::EnterpriseIdTaken));
    }
    let asked = Asked::new(tx);
    let checked = found(record, &|organization: &OrganizationId| {
        asked.holder(organization)
    });
    let (tx, _) = asked.finish()?;
    if let Err(refusal) = checked {
        return Ok(StoreAnswer::Refused(refusal));
    }
    let entry = AuditEntry::founded(
        record.id().clone(),
        record.revision(),
        actor.clone(),
        now_ms,
    );
    tx.create(record, &entry)?;
    Ok(StoreAnswer::Committed(record.revision()))
}

pub fn holder_of_in<T: StoreTransaction>(
    tx: &mut T,
    organization: &OrganizationId,
) -> Result<Option<EnterpriseId>, T::Error> {
    Ok(holder_in(tx, organization, &mut BTreeMap::new())?
        .enterprise()
        .cloned())
}

pub fn view_in<T: StoreTransaction>(
    tx: &mut T,
    organization: &OrganizationId,
    after: Option<&HeldMark>,
    now_ms: u64,
    max_age_ms: u64,
) -> Result<ViewAnswer, T::Error> {
    let mut records = tx.naming(organization)?;
    records.sort_by(|left, right| left.id().cmp(right.id()));
    let Some(enterprise) = holder_among(organization, &records).enterprise().cloned() else {
        return Ok(ViewAnswer::NotHeld);
    };
    let Some(record) = records.iter().find(|record| record.id() == &enterprise) else {
        return Ok(ViewAnswer::NotHeld);
    };
    if not_modified(after, record, now_ms, max_age_ms) {
        return Ok(ViewAnswer::NotModified);
    }
    Ok(match view_for(record, organization, now_ms, max_age_ms) {
        Some(view) => ViewAnswer::View(Box::new(view)),
        None => ViewAnswer::NotHeld,
    })
}
