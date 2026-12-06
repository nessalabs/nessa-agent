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
               fields jsonb NOT NULL);",
};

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
                "INSERT INTO \"{schema}\".audit_events(kind, fields)
                 VALUES($1, jsonb_object($2::text[], $3::text[]))"
            ),
            read: format!(
                "SELECT kind, fields::text FROM \"{schema}\".audit_events ORDER BY sequence"
            ),
        })
    }

    pub async fn events(&self) -> Result<Vec<(String, String)>, PostgresError> {
        let client = self.pool.get().await?;
        client
            .query(&self.read, &[])
            .await?
            .iter()
            .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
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
            .execute(&self.insert, &[&event.kind, &names, &values])
            .await
            .map(drop)
            .map_err(io::Error::other)
    }
}
