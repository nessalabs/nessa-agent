use super::org_links::{linked_org, org_prefix};
use super::{failed, stored_time, time, unreadable, LocalConversationStore};
use crate::application::{
    ConversationError, ConversationFuture, ReceivedCursor, ResourceShare, ResourceShareChange,
    ResourceShareReceipt, ResourceShareTransition, ResourceShares, SharedTarget,
    MAX_RESOURCE_SHARES,
};
use nessa_auth_ports::domain::org_statement::is_org_qualified;
use nessa_auth_ports::{
    application::resource_shares::ShareRole, application::resource_shares::SharedKind,
};
use nessa_auth_ports::{
    domain::GroupId, domain::OrganizationId, domain::Owner, domain::OwnerRef, domain::PrincipalId,
};
use nessa_data::local::rusqlite::{
    params, Connection, OptionalExtension, Row, TransactionBehavior,
};

const COLUMNS: &str = "organization_id, resource_kind, resource_id, subject_kind, subject_id, \
     role, ends_at_ms, shared_by, shared_at_ms, revision";

type Held = (Option<String>, Option<i64>, Option<i64>);

fn share_of(row: &Row<'_>) -> nessa_data::local::rusqlite::Result<Option<ResourceShare>> {
    let organization: String = row.get(0)?;
    let kind: String = row.get(1)?;
    let id: String = row.get(2)?;
    let subject_kind: String = row.get(3)?;
    let subject_id: String = row.get(4)?;
    let role: String = row.get(5)?;
    let ends: Option<i64> = row.get(6)?;
    let shared_by: String = row.get(7)?;
    let shared_at: i64 = row.get(8)?;
    let revision: i64 = row.get(9)?;
    let ends_at_ms = match ends {
        Some(ends) => match time(ends) {
            Some(ends) => Some(ends),
            None => return Ok(None),
        },
        None => None,
    };
    Ok((|| {
        Some(ResourceShare {
            target: SharedTarget {
                organization: OrganizationId::new(&organization).ok()?,
                kind: SharedKind::parse(&kind)?,
                id,
            },
            subject: OwnerRef::parse(&subject_kind, &subject_id)?,
            role: ShareRole::parse(&role)?,
            ends_at_ms,
            shared_by: PrincipalId::new(&shared_by).ok()?,
            shared_at_ms: time(shared_at)?,
            revision: time(revision)?,
        })
    })())
}

fn collect(
    rows: impl Iterator<Item = nessa_data::local::rusqlite::Result<Option<ResourceShare>>>,
    table_row: &str,
) -> Result<Vec<ResourceShare>, ConversationError> {
    rows.map(|row| {
        row.map_err(failed)?
            .ok_or_else(|| unreadable("grants.resource_shares", table_row))
    })
    .collect()
}

fn journaled(
    connection: &Connection,
    target: &SharedTarget,
    initiator: &PrincipalId,
    request: &str,
) -> Result<Option<ResourceShareReceipt>, ConversationError> {
    connection
        .query_row(
            "SELECT applied, revision_after FROM grants.resource_share_changes \
             WHERE organization_id = ?1 AND resource_kind = ?2 AND resource_id = ?3 \
               AND initiator = ?4 AND request = ?5",
            params![
                target.organization.as_str(),
                target.kind.as_str(),
                target.id,
                initiator.as_str(),
                request
            ],
            |row| Ok((row.get::<_, bool>(0)?, row.get::<_, Option<i64>>(1)?)),
        )
        .optional()
        .map_err(failed)
        .map(|stored| {
            stored.map(|(applied, revision)| ResourceShareReceipt {
                applied,
                revision: revision.and_then(time),
            })
        })
}

impl ResourceShares for LocalConversationStore {
    fn replayed<'a>(
        &'a self,
        target: &'a SharedTarget,
        initiator: &'a PrincipalId,
        request: &'a str,
    ) -> ConversationFuture<'a, Option<ResourceShareReceipt>> {
        let (target, initiator, request) = (target.clone(), initiator.clone(), request.to_owned());
        self.run(move |connection| journaled(connection, &target, &initiator, &request))
    }

    fn change_share(
        &self,
        change: ResourceShareChange,
    ) -> ConversationFuture<'_, ResourceShareReceipt> {
        self.run(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            let target = &change.target;
            let at = stored_time(change.at_ms)?;
            if let Some(receipt) =
                journaled(&transaction, target, &change.initiator, &change.request)?
            {
                return Ok(receipt);
            }
            if let ResourceShareTransition::Grant {
                ends_at_ms: Some(ends),
                ..
            } = &change.transition
            {
                if *ends <= change.at_ms {
                    return Err(ConversationError::InvalidInput);
                }
            }
            if matches!(change.transition, ResourceShareTransition::Grant { .. })
                && is_org_qualified(change.subject.id())
                && !change.enterprise_subject
                && !linked_org(&transaction)?.is_some_and(|link| {
                    change
                        .subject
                        .id()
                        .starts_with(&org_prefix(link.organization()))
                })
            {
                return Err(ConversationError::InvalidInput);
            }
            let held: Option<(String, Option<i64>, i64)> = transaction
                .query_row(
                    "SELECT role, ends_at_ms, revision FROM grants.resource_shares \
                     WHERE organization_id = ?1 AND resource_kind = ?2 AND resource_id = ?3 \
                       AND subject_kind = ?4 AND subject_id = ?5",
                    params![
                        target.organization.as_str(),
                        target.kind.as_str(),
                        target.id,
                        change.subject.kind(),
                        change.subject.id()
                    ],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()
                .map_err(failed)?;
            if let Some(expected) = change.expected_revision {
                let current = held.as_ref().and_then(|(_, _, revision)| time(*revision));
                if current != Some(expected) {
                    return Err(ConversationError::ShareGrantChanged);
                }
            }
            let before: Held = match &held {
                Some((role, ends, revision)) => (Some(role.clone()), *ends, Some(*revision)),
                None => (None, None, None),
            };
            let after: (Option<&'static str>, Option<i64>) = match &change.transition {
                ResourceShareTransition::Grant { role, ends_at_ms } => (
                    Some(role.as_str()),
                    ends_at_ms.map(stored_time).transpose()?,
                ),
                ResourceShareTransition::Revoke => (None, None),
            };
            let applied = before.0.as_deref() != after.0 || before.1 != after.1;
            if applied && held.is_none() {
                let count: i64 = transaction
                    .query_row(
                        "SELECT COUNT(*) FROM grants.resource_shares \
                         WHERE organization_id = ?1 AND resource_kind = ?2 AND resource_id = ?3",
                        params![
                            target.organization.as_str(),
                            target.kind.as_str(),
                            target.id
                        ],
                        |row| row.get(0),
                    )
                    .map_err(failed)?;
                if count >= MAX_RESOURCE_SHARES {
                    return Err(ConversationError::Capacity);
                }
            }
            transaction
                .execute(
                    "INSERT INTO grants.resource_share_changes \
                     (organization_id, resource_kind, resource_id, subject_kind, subject_id, \
                      role_before, role_after, ends_before, ends_after, applied, initiator, \
                      request, changed_at_ms) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                    params![
                        target.organization.as_str(),
                        target.kind.as_str(),
                        target.id,
                        change.subject.kind(),
                        change.subject.id(),
                        before.0,
                        after.0,
                        before.1,
                        after.1,
                        applied,
                        change.initiator.as_str(),
                        change.request,
                        at
                    ],
                )
                .map_err(failed)?;
            let sequence = transaction.last_insert_rowid();
            let revision = match (after.0, applied) {
                (None, _) => None,
                (Some(_), true) => Some(sequence),
                (Some(_), false) => before.2,
            };
            transaction
                .execute(
                    "UPDATE grants.resource_share_changes SET revision_after = ?1 \
                     WHERE sequence = ?2",
                    params![revision, sequence],
                )
                .map_err(failed)?;
            if applied {
                match after.0 {
                    None => transaction.execute(
                        "DELETE FROM grants.resource_shares \
                         WHERE organization_id = ?1 AND resource_kind = ?2 AND resource_id = ?3 \
                           AND subject_kind = ?4 AND subject_id = ?5",
                        params![
                            target.organization.as_str(),
                            target.kind.as_str(),
                            target.id,
                            change.subject.kind(),
                            change.subject.id()
                        ],
                    ),
                    Some(role) => transaction.execute(
                        "INSERT INTO grants.resource_shares \
                         (organization_id, resource_kind, resource_id, subject_kind, subject_id, \
                          role, ends_at_ms, revision, shared_by, shared_at_ms) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
                         ON CONFLICT (organization_id, resource_kind, resource_id, subject_kind, \
                                      subject_id) \
                         DO UPDATE SET role = excluded.role, ends_at_ms = excluded.ends_at_ms, \
                           revision = excluded.revision, shared_by = excluded.shared_by, \
                           shared_at_ms = excluded.shared_at_ms",
                        params![
                            target.organization.as_str(),
                            target.kind.as_str(),
                            target.id,
                            change.subject.kind(),
                            change.subject.id(),
                            role,
                            after.1,
                            sequence,
                            change.initiator.as_str(),
                            at
                        ],
                    ),
                }
                .map_err(failed)?;
            }
            transaction.commit().map_err(failed)?;
            Ok(ResourceShareReceipt {
                applied,
                revision: revision.and_then(time),
            })
        })
    }

    fn shares_of<'a>(
        &'a self,
        target: &'a SharedTarget,
    ) -> ConversationFuture<'a, Vec<ResourceShare>> {
        let target = target.clone();
        self.run(move |connection| {
            let mut statement = connection
                .prepare_cached(&format!(
                    "SELECT {COLUMNS} FROM grants.resource_shares \
                     WHERE organization_id = ?1 AND resource_kind = ?2 AND resource_id = ?3 \
                     ORDER BY shared_at_ms, subject_kind, subject_id"
                ))
                .map_err(failed)?;
            let rows = statement
                .query_map(
                    params![
                        target.organization.as_str(),
                        target.kind.as_str(),
                        target.id
                    ],
                    share_of,
                )
                .map_err(failed)?;
            collect(rows, &target.id)
        })
    }

    fn shared_with<'a>(
        &'a self,
        organization: &'a OrganizationId,
        subjects: &'a [OwnerRef],
        after: Option<&'a ReceivedCursor>,
        limit: usize,
    ) -> ConversationFuture<'a, Vec<ResourceShare>> {
        let organization = organization.clone();
        let subjects = subjects
            .iter()
            .map(|subject| format!("{}:{}", subject.kind(), subject.id()))
            .collect::<Vec<_>>();
        let after = after.map(|cursor| {
            (
                cursor.kind.as_str(),
                cursor.id.clone(),
                cursor.subject.kind(),
                cursor.subject.id().to_owned(),
            )
        });
        self.run(move |connection| {
            let subjects =
                serde_json::to_string(&subjects).map_err(|_| ConversationError::Metadata)?;
            let limit = i64::try_from(limit).map_err(|_| ConversationError::InvalidInput)?;
            let (after_kind, after_id, after_subject_kind, after_subject_id) = match &after {
                Some((kind, id, subject_kind, subject_id)) => (
                    Some(*kind),
                    Some(id.as_str()),
                    Some(*subject_kind),
                    Some(subject_id.as_str()),
                ),
                None => (None, None, None, None),
            };
            let mut statement = connection
                .prepare_cached(&format!(
                    "SELECT {COLUMNS} FROM grants.resource_shares \
                     WHERE organization_id = ?1 \
                       AND subject_kind || ':' || subject_id IN (SELECT value FROM json_each(?2)) \
                       AND (?3 IS NULL OR (resource_kind, resource_id, subject_kind, subject_id) \
                            > (?3, ?4, ?5, ?6)) \
                     ORDER BY resource_kind, resource_id, subject_kind, subject_id \
                     LIMIT ?7"
                ))
                .map_err(failed)?;
            let rows = statement
                .query_map(
                    params![
                        organization.as_str(),
                        subjects,
                        after_kind,
                        after_id,
                        after_subject_kind,
                        after_subject_id,
                        limit
                    ],
                    share_of,
                )
                .map_err(failed)?;
            collect(rows, organization.as_str())
        })
    }

    fn live_org_qualified_subjects<'a>(
        &'a self,
        organization: &'a OrganizationId,
        now_ms: u64,
    ) -> ConversationFuture<'a, Vec<crate::application::OrgQualifiedShareSubject>> {
        let organization = organization.clone();
        self.run(move |connection| {
            let now = stored_time(now_ms)?;
            let mut statement = connection
                .prepare_cached(
                    "SELECT subject_kind, subject_id, \
                            MAX(seq) AS max_seq, \
                            MAX(is_live) AS has_live \
                     FROM ( \
                         SELECT rs.subject_kind, rs.subject_id, rs.revision AS seq, 1 AS is_live \
                         FROM grants.resource_shares rs \
                         WHERE rs.organization_id = ?1 \
                           AND rs.subject_id LIKE 'org:%' \
                           AND (rs.ends_at_ms IS NULL OR rs.ends_at_ms > ?2) \
                         UNION ALL \
                         SELECT c.subject_kind, c.subject_id, c.sequence AS seq, 0 AS is_live \
                         FROM grants.resource_share_changes c \
                         WHERE c.organization_id = ?1 \
                           AND c.subject_id LIKE 'org:%' \
                     ) \
                     GROUP BY subject_kind, subject_id \
                     ORDER BY subject_kind, subject_id",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map(params![organization.as_str(), now], |row| {
                    let kind: String = row.get(0)?;
                    let id: String = row.get(1)?;
                    let rev: i64 = row.get(2)?;
                    let live: i64 = row.get(3)?;
                    Ok((kind, id, rev, live != 0))
                })
                .map_err(failed)?;
            let mut out = Vec::new();
            for row in rows {
                let (kind, id, rev, live) = row.map_err(failed)?;
                let subject = OwnerRef::parse(&kind, &id)
                    .ok_or_else(|| unreadable("grants.resource_shares", &id))?;
                let max_sequence =
                    time(rev).ok_or_else(|| unreadable("grants.resource_shares", &id))?;
                out.push(crate::application::OrgQualifiedShareSubject {
                    subject,
                    max_sequence,
                    live,
                });
            }
            Ok(out)
        })
    }
}

pub(super) fn group_is_shared(
    connection: &nessa_data::local::rusqlite::Connection,
    owner: &Owner,
) -> nessa_data::local::rusqlite::Result<bool> {
    let OwnerRef::Group(group) = owner.subject() else {
        return Ok(false);
    };
    shared_with_group(connection, owner.organization(), group)
}

fn shared_with_group(
    connection: &nessa_data::local::rusqlite::Connection,
    organization: &OrganizationId,
    group: &GroupId,
) -> nessa_data::local::rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM grants.resource_shares \
         WHERE organization_id = ?1 AND subject_kind = 'group' AND subject_id = ?2)",
        params![organization.as_str(), group.as_str()],
        |row| row.get(0),
    )
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../tests/conversation/resource_share_store.rs"]
mod tests;
