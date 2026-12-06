use crate::{schema::valid_identifier, DeploymentSchemas, Pool, PostgresError};
use nessa_deployment::DeploymentId;

const ROLES_LOCK: &str = "nessa-roles";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeploymentRole {
    name: String,
}

impl DeploymentRole {
    pub async fn ensure(cell: &Pool, deployment: &DeploymentId) -> Result<Self, PostgresError> {
        if let Some(role) = cell.role() {
            return Err(PostgresError::Invalid(format!(
                "a deployment role is made by the cell's login role, not by {role}"
            )));
        }
        let name = DeploymentSchemas::role(deployment);
        if !valid_identifier(&name) {
            return Err(PostgresError::Invalid(format!("role name {name:?}")));
        }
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
        let row = transaction
            .query_one(
                "SELECT quote_ident(current_database()),
                        has_database_privilege($1, current_database(), 'CREATE')",
                &[&name],
            )
            .await?;
        let (database, creates): (String, bool) = (row.get(0), row.get(1));
        if !creates {
            transaction
                .batch_execute(&format!(
                    "GRANT CREATE ON DATABASE {database} TO \"{name}\""
                ))
                .await?;
        }
        transaction.commit().await?;
        Ok(Self { name })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn pool(&self, cell: &Pool, quota: usize) -> Result<Pool, PostgresError> {
        if quota == 0 {
            return Err(PostgresError::Invalid(
                "a deployment's connection quota must be at least 1".into(),
            ));
        }
        if let Some(role) = cell.role() {
            return Err(PostgresError::Invalid(format!(
                "a deployment's pool is cut from the cell's pool, not from {role}'s"
            )));
        }
        cell.as_role(&self.name, quota)
    }
}
