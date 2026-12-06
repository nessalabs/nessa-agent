use crate::{DeploymentSchemas, Pool, PostgresError};
use nessa_deployment::DeploymentId;

const ROLES_LOCK: &str = "nessa-roles";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeploymentRole {
    deployment: DeploymentId,
    name: String,
}

impl DeploymentRole {
    pub async fn ensure(cell: &Pool, deployment: &DeploymentId) -> Result<Self, PostgresError> {
        cell.require_cell("making a deployment role")?;
        let name = DeploymentSchemas::role(deployment);
        let mut client = cell.get().await?;
        let transaction = client.transaction().await?;
        transaction
            .execute(
                "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
                &[&ROLES_LOCK],
            )
            .await?;
        let exists = transaction
            .query_opt("SELECT 1 FROM pg_roles WHERE rolname=$1", &[&name])
            .await?
            .is_some();
        if !exists {
            transaction
                .batch_execute(&format!("CREATE ROLE \"{name}\" NOLOGIN NOINHERIT"))
                .await?;
        }
        transaction
            .batch_execute(&format!(
                "GRANT \"{name}\" TO CURRENT_USER WITH INHERIT FALSE, SET TRUE"
            ))
            .await?;
        let plain: bool = transaction
            .query_one(
                "SELECT NOT (rolcanlogin OR rolsuper OR rolcreaterole OR rolcreatedb
                             OR rolreplication OR rolbypassrls)
                        AND NOT EXISTS (SELECT 1 FROM pg_auth_members WHERE member = oid)
                        AND NOT has_database_privilege(oid, current_database(), 'CREATE')
                 FROM pg_roles WHERE rolname=$1",
                &[&name],
            )
            .await?
            .get(0);
        if !plain {
            return Err(PostgresError::Invalid(format!(
                "role {name} exists and can do more than a deployment role may"
            )));
        }
        transaction.commit().await?;
        Ok(Self {
            deployment: deployment.clone(),
            name,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn deployment(&self) -> &DeploymentId {
        &self.deployment
    }

    pub fn pool(&self, cell: &Pool, quota: usize) -> Result<Pool, PostgresError> {
        cell.as_role(self, Some(quota))
    }
}
