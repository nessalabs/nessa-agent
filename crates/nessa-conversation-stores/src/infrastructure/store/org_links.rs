use super::{failed, stored_time, time, unreadable, LocalConversationStore};
use crate::application::{
    ConversationError, ConversationFuture, HeldOrgLink, OrgLinkShares, OrgLinkStore,
};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_auth_ports::{
    application::org_link::OrgLink, application::org_link::OrgLinkParts,
    application::org_link::OrgLinks, application::ports::AccessError,
    application::ports::PortFuture,
};
use nessa_auth_ports::{
    domain::org_statement::ORG_SUBJECT_PREFIX, domain::OrganizationId, domain::OwnerRef,
    domain::PrincipalId,
};
use nessa_data::local::rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

pub(super) fn linked_org(connection: &Connection) -> Result<Option<OrgLink>, ConversationError> {
    Ok(held_org_link(connection)?.map(|held| held.link))
}

fn held_org_link(connection: &Connection) -> Result<Option<HeldOrgLink>, ConversationError> {
    let row = connection
        .query_row(
            "SELECT organization_id, organization_name, keys, registration, \
               registration_issued_at_ms, registered_until_ms, relay, linked_by \
             FROM grants.org_links WHERE slot = 1",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, String>(7)?,
                ))
            },
        )
        .optional()
        .map_err(failed)?;
    let Some((organization, name, keys, registration, issued, until, relay, linked_by)) = row
    else {
        return Ok(None);
    };
    (|| {
        let link = OrgLink::restore(OrgLinkParts {
            organization: OrganizationId::new(organization).ok()?,
            organization_name: name,
            keys: keys
                .split(' ')
                .map(DeviceKey::from_hex)
                .collect::<Option<_>>()?,
            registration,
            registration_issued_at_ms: time(issued)?,
            registered_until_ms: time(until)?,
            relay,
        })?;
        Some(HeldOrgLink {
            link,
            linked_by: PrincipalId::new(linked_by).ok()?,
        })
    })()
    .map(Some)
    .ok_or_else(|| unreadable("grants.org_links", "1"))
}

pub(super) fn org_prefix(organization: &OrganizationId) -> String {
    format!("{ORG_SUBJECT_PREFIX}{}/", organization.as_str())
}

fn joined_keys(keys: &[DeviceKey]) -> String {
    keys.iter()
        .map(DeviceKey::hex)
        .collect::<Vec<_>>()
        .join(" ")
}

struct Change<'a> {
    organization: &'a str,
    change: &'static str,
    before: Option<&'a OrgLink>,
    after: Option<&'a OrgLink>,
    shares_removed: usize,
    initiator: &'a str,
    at_ms: u64,
}

fn record(connection: &Connection, change: &Change<'_>) -> Result<(), ConversationError> {
    let issued = |link: Option<&OrgLink>| {
        link.map(|link| stored_time(link.registration_issued_at_ms()))
            .transpose()
    };
    connection
        .execute(
            "INSERT INTO grants.org_link_changes \
             (organization_id, change, keys_before, keys_after, \
              registration_issued_before_ms, registration_issued_after_ms, \
              registered_until_after_ms, shares_removed, initiator, changed_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                change.organization,
                change.change,
                change.before.map(|link| joined_keys(link.keys())),
                change.after.map(|link| joined_keys(link.keys())),
                issued(change.before)?,
                issued(change.after)?,
                change
                    .after
                    .map(|link| stored_time(link.registered_until_ms()))
                    .transpose()?,
                i64::try_from(change.shares_removed).map_err(|_| ConversationError::Metadata)?,
                change.initiator,
                stored_time(change.at_ms)?
            ],
        )
        .map_err(failed)?;
    Ok(())
}

fn org_link_shares(
    connection: &mut Connection,
    at_ms: u64,
    most: usize,
) -> Result<Option<OrgLinkShares>, ConversationError> {
    let transaction = connection.transaction().map_err(failed)?;
    let Some(link) = linked_org(&transaction)? else {
        return Ok(None);
    };
    let prefix = org_prefix(link.organization());
    let limit = i64::try_from(most.saturating_add(1)).map_err(|_| ConversationError::Metadata)?;
    let mut statement = transaction
        .prepare(
            "SELECT DISTINCT subject_kind, subject_id FROM grants.resource_shares \
             WHERE substr(subject_id, 1, length(?1)) = ?1 \
               AND (ends_at_ms IS NULL OR ends_at_ms > ?2) \
             ORDER BY subject_kind, subject_id LIMIT ?3",
        )
        .map_err(failed)?;
    let rows = statement
        .query_map(params![prefix, stored_time(at_ms)?, limit], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(failed)?;
    let mut shared_with = Vec::new();
    for row in rows {
        let (kind, id) = row.map_err(failed)?;
        let subject = id
            .strip_prefix(prefix.as_str())
            .and_then(|id| OwnerRef::parse(&kind, id))
            .ok_or_else(|| unreadable("grants.resource_shares", &id))?;
        shared_with.push(subject);
    }
    drop(statement);
    let complete = shared_with.len() <= most;
    shared_with.truncate(most);
    Ok(Some(OrgLinkShares {
        link,
        shared_with,
        complete,
    }))
}

impl OrgLinkStore for LocalConversationStore {
    fn held_org_link(&self) -> ConversationFuture<'_, Option<HeldOrgLink>> {
        self.run(|connection| held_org_link(connection))
    }

    fn org_link_shares(
        &self,
        at_ms: u64,
        most: usize,
    ) -> ConversationFuture<'_, Option<OrgLinkShares>> {
        self.run(move |connection| org_link_shares(connection, at_ms, most))
    }

    fn link_org<'a>(
        &'a self,
        link: OrgLink,
        by: &'a PrincipalId,
        at_ms: u64,
    ) -> ConversationFuture<'a, ()> {
        let by = by.clone();
        self.run(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            let held = linked_org(&transaction)?;
            if let Some(held) = &held {
                if held.organization() != link.organization() {
                    return Err(ConversationError::IdempotencyConflict);
                }
                if held.registration_issued_at_ms() >= link.registration_issued_at_ms() {
                    return Err(ConversationError::OrgLinkStale);
                }
            }
            let parts = link.parts();
            let keys = joined_keys(&parts.keys);
            record(
                &transaction,
                &Change {
                    organization: parts.organization.as_str(),
                    change: if held.is_some() { "replace" } else { "link" },
                    before: held.as_ref(),
                    after: Some(&link),
                    shares_removed: 0,
                    initiator: by.as_str(),
                    at_ms,
                },
            )?;
            transaction
                .execute(
                    "INSERT INTO grants.org_links \
                     (slot, organization_id, organization_name, keys, registration, \
                      registration_issued_at_ms, registered_until_ms, relay, linked_by, \
                      linked_at_ms) \
                     VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
                     ON CONFLICT (slot) DO UPDATE SET \
                       organization_name = excluded.organization_name, keys = excluded.keys, \
                       registration = excluded.registration, \
                       registration_issued_at_ms = excluded.registration_issued_at_ms, \
                       registered_until_ms = excluded.registered_until_ms, \
                       relay = excluded.relay, linked_by = excluded.linked_by, \
                       linked_at_ms = excluded.linked_at_ms",
                    params![
                        parts.organization.as_str(),
                        parts.organization_name,
                        keys,
                        parts.registration,
                        stored_time(parts.registration_issued_at_ms)?,
                        stored_time(parts.registered_until_ms)?,
                        parts.relay,
                        by.as_str(),
                        stored_time(at_ms)?
                    ],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)
        })
    }

    fn unlink_org<'a>(&'a self, by: &'a PrincipalId, at_ms: u64) -> ConversationFuture<'a, usize> {
        let by = by.clone();
        self.run(move |connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            let Some(held) = linked_org(&transaction)? else {
                return Ok(0);
            };
            let prefix = org_prefix(held.organization());
            let at = stored_time(at_ms)?;
            transaction
                .execute(
                    "INSERT INTO grants.resource_share_changes \
                     (organization_id, resource_kind, resource_id, subject_kind, subject_id, \
                      role_before, role_after, ends_before, ends_after, applied, initiator, \
                      request, changed_at_ms) \
                     SELECT organization_id, resource_kind, resource_id, subject_kind, \
                       subject_id, role, NULL, ends_at_ms, NULL, 1, ?2, \
                       'organization.unlink:' || ?3 || ':' || subject_kind || ':' || subject_id, ?3 \
                     FROM grants.resource_shares \
                     WHERE substr(subject_id, 1, length(?1)) = ?1",
                    params![prefix, by.as_str(), at],
                )
                .map_err(failed)?;
            let removed = transaction
                .execute(
                    "DELETE FROM grants.resource_shares \
                     WHERE substr(subject_id, 1, length(?1)) = ?1",
                    params![prefix],
                )
                .map_err(failed)?;
            transaction
                .execute("DELETE FROM grants.org_links WHERE slot = 1", [])
                .map_err(failed)?;
            record(
                &transaction,
                &Change {
                    organization: held.organization().as_str(),
                    change: "unlink",
                    before: Some(&held),
                    after: None,
                    shares_removed: removed,
                    initiator: by.as_str(),
                    at_ms,
                },
            )?;
            transaction.commit().map_err(failed)?;
            Ok(removed)
        })
    }
}

impl OrgLinks for LocalConversationStore {
    fn current(&self) -> PortFuture<'_, Option<OrgLink>, AccessError> {
        Box::pin(async move {
            OrgLinkStore::org_link(self)
                .await
                .map_err(|_| AccessError::Unavailable)
        })
    }
}
