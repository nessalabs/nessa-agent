use nessa_auth_ports::application::ports::AccessError;
use nessa_auth_ports::{
    application::resource_shares::ShareRole, application::resource_shares::ShareRow,
    application::resource_shares::ShareRows, application::resource_shares::SharedResource,
};
use nessa_auth_ports::{domain::OrganizationId, domain::OwnerRef};
use nessa_data::local::rusqlite::{params, Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

const BUSY: Duration = Duration::from_secs(5);

const REACHING: &str = "SELECT subject_kind, subject_id, role, ends_at_ms FROM resource_shares \
     WHERE organization_id = ?1 AND ( \
       (resource_kind = ?2 AND resource_id = ?3) \
       OR (?2 = 'conversation' AND resource_kind = 'channel' AND resource_id IN \
           (SELECT channel FROM channels.channel_conversations WHERE conversation = ?3)))";

pub struct LocalShareRows {
    grants: PathBuf,
    channels: PathBuf,
    connection: Mutex<Option<Connection>>,
}

impl LocalShareRows {
    pub fn new(grants: &Path, channels: &Path) -> Self {
        Self {
            grants: grants.to_owned(),
            channels: channels.to_owned(),
            connection: Mutex::new(None),
        }
    }

    fn connect(&self) -> Result<Connection, AccessError> {
        let connection = Connection::open_with_flags(
            &self.grants,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(unavailable)?;
        connection.busy_timeout(BUSY).map_err(unavailable)?;
        let channels = url::Url::from_file_path(&self.channels)
            .map_err(|()| AccessError::Unavailable)
            .map(|mut uri| {
                uri.set_query(Some("mode=ro"));
                uri
            })?;
        connection
            .execute("ATTACH DATABASE ?1 AS channels", [channels.as_str()])
            .map_err(unavailable)?;
        Ok(connection)
    }
}

fn unavailable(error: nessa_data::local::rusqlite::Error) -> AccessError {
    tracing::warn!(%error, "the share rows could not be read");
    AccessError::Unavailable
}

impl ShareRows for LocalShareRows {
    fn reaching(
        &self,
        organization: &OrganizationId,
        resource: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError> {
        let mut slot = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if slot.is_none() {
            *slot = Some(self.connect()?);
        }
        let connection = slot.as_ref().ok_or(AccessError::Unavailable)?;
        let read = || -> nessa_data::local::rusqlite::Result<Vec<Option<ShareRow>>> {
            let mut statement = connection.prepare_cached(REACHING)?;
            let rows = statement.query_map(
                params![organization.as_str(), resource.kind.as_str(), resource.id],
                |row| {
                    let kind: String = row.get(0)?;
                    let id: String = row.get(1)?;
                    let role: String = row.get(2)?;
                    let ends: Option<i64> = row.get(3)?;
                    Ok(row_of(&kind, &id, &role, ends))
                },
            )?;
            rows.collect()
        };
        match read() {
            Ok(rows) => rows
                .into_iter()
                .map(|row| row.ok_or(AccessError::Unavailable))
                .collect(),
            Err(error) => {
                *slot = None;
                Err(unavailable(error))
            }
        }
    }
}

fn row_of(kind: &str, id: &str, role: &str, ends: Option<i64>) -> Option<ShareRow> {
    Some(ShareRow {
        subject: OwnerRef::parse(kind, id)?,
        role: ShareRole::parse(role)?,
        ends_at_ms: match ends {
            Some(ends) => Some(u64::try_from(ends).ok()?),
            None => None,
        },
    })
}

#[derive(Default)]
pub struct LateShareRows {
    rows: OnceLock<std::sync::Arc<dyn ShareRows>>,
}

impl LateShareRows {
    pub fn bind(&self, rows: std::sync::Arc<dyn ShareRows>) {
        let _ = self.rows.set(rows);
    }
}

impl ShareRows for LateShareRows {
    fn reaching(
        &self,
        organization: &OrganizationId,
        resource: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError> {
        match self.rows.get() {
            Some(rows) => rows.reaching(organization, resource),
            None => Ok(Vec::new()),
        }
    }
}
