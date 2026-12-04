use super::{failed, stored_time, time, unreadable, LocalConversationStore};
use crate::application::{ConversationError, ConversationFuture, OrgLinkStore};
use nessa_auth::application::{
    org_link::{OrgLink, OrgLinkParts, OrgLinks},
    ports::{AccessError, PortFuture},
};
use nessa_auth::domain::{
    org_statement::ORG_SUBJECT_PREFIX, pairing::DeviceKey, OrganizationId, PrincipalId,
};
use nessa_local_database::rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

pub(super) fn linked_org(connection: &Connection) -> Result<Option<OrgLink>, ConversationError> {
    let row = connection
        .query_row(
            "SELECT organization_id, organization_name, keys, registration, \
               registration_issued_at_ms, registered_until_ms, relay \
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
                ))
            },
        )
        .optional()
        .map_err(failed)?;
    let Some((organization, name, keys, registration, issued, until, relay)) = row else {
        return Ok(None);
    };
    (|| {
        OrgLink::restore(OrgLinkParts {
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
        })
    })()
    .map(Some)
    .ok_or_else(|| unreadable("grants.org_links", "1"))
}

pub(super) fn org_prefix(organization: &OrganizationId) -> String {
    format!("{ORG_SUBJECT_PREFIX}{}/", organization.as_str())
}

impl OrgLinkStore for LocalConversationStore {
    fn org_link(&self) -> ConversationFuture<'_, Option<OrgLink>> {
        self.run(|connection| linked_org(connection))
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
            if let Some(held) = linked_org(&transaction)? {
                if held.organization() != link.organization() {
                    return Err(ConversationError::IdempotencyConflict);
                }
            }
            let parts = link.parts();
            let keys = parts
                .keys
                .iter()
                .map(DeviceKey::hex)
                .collect::<Vec<_>>()
                .join(" ");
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
                       'org.unlink:' || ?3 || ':' || subject_kind || ':' || subject_id, ?3 \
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
