use super::{failed, stored_owner, unreadable, LocalConversationStore};
use crate::application::{
    ConversationCreations, ConversationError, ConversationFuture, CreationCount,
};
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_data::local::rusqlite::params;
use nessa_types::app_identity::DEFAULT_APP_NAMESPACE;

impl ConversationCreations for LocalConversationStore {
    fn creations(
        &self,
        organization: &OrganizationId,
        from_ms: u64,
        to_ms: u64,
    ) -> ConversationFuture<'_, Vec<CreationCount>> {
        let organization = organization.as_str().to_owned();
        self.run(move |connection| {
            let bound = |at: u64| i64::try_from(at).unwrap_or(i64::MAX);
            let mut statement = connection
                .prepare_cached(&format!(
                    "SELECT creation_owner_kind, creation_owner_id, creator_id, COUNT(*)
                     FROM conversations
                     WHERE organization_id = ?1 AND app_namespace = '{DEFAULT_APP_NAMESPACE}' AND role = 'standard' AND side_of IS NULL
                       AND creation_requested_at_ms >= ?2 AND creation_requested_at_ms < ?3
                     GROUP BY creation_owner_kind, creation_owner_id, creator_id
                     ORDER BY creation_owner_kind, creation_owner_id, creator_id"
                ))
                .map_err(failed)?;
            let found = statement
                .query_map(params![organization, bound(from_ms), bound(to_ms)], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                    ))
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            found
                .into_iter()
                .map(|(kind, owner, creator, count)| {
                    let damaged = || unreadable("conversations", &owner);
                    Ok::<_, ConversationError>(CreationCount {
                        owner: stored_owner(organization.clone(), &kind, &owner)
                            .ok_or_else(damaged)?,
                        creator: PrincipalId::new(creator).map_err(|_| damaged())?,
                        count: u32::try_from(count).map_err(|_| damaged())?,
                    })
                })
                .collect()
        })
    }
}
