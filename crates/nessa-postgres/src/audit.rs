use crate::{ensure_schema, DeploymentSchemas, Pool, PostgresError, SchemaComponent};
use async_trait::async_trait;
use nessa_deployment::application::{AuditEvent, AuditSink};
use nessa_deployment::DeploymentId;
use std::io;

const AUDIT: SchemaComponent = SchemaComponent {
    name: "audit_events",
    version: 1,
    create: "CREATE TABLE {schema}.audit_events(
               sequence bigserial PRIMARY KEY,
               at timestamptz NOT NULL DEFAULT clock_timestamp(),
               kind text NOT NULL,
               initiator text NOT NULL CHECK (initiator <> ''),
               database_user text NOT NULL DEFAULT session_user,
               client inet DEFAULT inet_client_addr(),
               fields jsonb NOT NULL);",
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredEvent {
    pub kind: String,
    pub initiator: String,
    pub database_user: String,
    pub fields: String,
}

pub struct PostgresAudit {
    pool: Pool,
    insert: String,
    read: String,
}

impl PostgresAudit {
    pub async fn open(pool: Pool, deployment: &DeploymentId) -> Result<Self, PostgresError> {
        let schema = DeploymentSchemas::audit(deployment);
        ensure_schema(&pool, &schema, AUDIT).await?;
        Ok(Self {
            pool,
            insert: format!(
                "INSERT INTO \"{schema}\".audit_events(kind, initiator, fields)
                 VALUES($1, $2, jsonb_object($3::text[], $4::text[]))"
            ),
            read: format!(
                "SELECT kind, initiator, database_user, fields::text
                   FROM \"{schema}\".audit_events ORDER BY sequence"
            ),
        })
    }

    pub async fn events(&self) -> Result<Vec<StoredEvent>, PostgresError> {
        let client = self.pool.get().await?;
        client
            .query(&self.read, &[])
            .await?
            .iter()
            .map(|row| {
                Ok(StoredEvent {
                    kind: row.try_get(0)?,
                    initiator: row.try_get(1)?,
                    database_user: row.try_get(2)?,
                    fields: row.try_get(3)?,
                })
            })
            .collect()
    }
}

#[async_trait]
impl AuditSink for PostgresAudit {
    async fn record(&self, event: &AuditEvent) -> io::Result<()> {
        let names: Vec<&str> = event.fields.iter().map(|(name, _)| *name).collect();
        let values: Vec<&str> = event
            .fields
            .iter()
            .map(|(_, value)| value.as_str())
            .collect();
        let client = self.pool.get().await.map_err(io::Error::other)?;
        client
            .execute(
                &self.insert,
                &[&event.kind, &event.initiator.as_str(), &names, &values],
            )
            .await
            .map(drop)
            .map_err(io::Error::other)
    }
}
