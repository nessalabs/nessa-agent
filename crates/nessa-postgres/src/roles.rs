use crate::{DeploymentSchemas, Pool, PostgresError};
use nessa_deployment::DeploymentId;

const ROLES_LOCK: &str = "nessa-roles";
const MADE_BY_A_CELL: &str = "nessa deployment role";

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
        let made: Option<Option<String>> = transaction
            .query_opt(
                "SELECT shobj_description(oid, 'pg_authid') FROM pg_roles WHERE rolname=$1",
                &[&name],
            )
            .await?
            .map(|row| row.get(0));
        match made {
            None => {
                transaction
                    .batch_execute(&format!(
                        "CREATE ROLE \"{name}\" NOLOGIN NOINHERIT;
                         COMMENT ON ROLE \"{name}\" IS '{MADE_BY_A_CELL}';"
                    ))
                    .await?;
            }
            Some(mark) if mark.as_deref() == Some(MADE_BY_A_CELL) => {}
            Some(_) => {
                return Err(PostgresError::Invalid(format!(
                    "role {name} exists and no cell made it"
                )))
            }
        }
        transaction
            .batch_execute(&format!(
                "GRANT \"{name}\" TO CURRENT_USER WITH INHERIT FALSE, SET TRUE"
            ))
            .await?;
        let plain: bool = transaction
            .query_one(
                "SELECT NOT (role.rolcanlogin OR role.rolsuper OR role.rolinherit
                             OR role.rolcreaterole OR role.rolcreatedb
                             OR role.rolreplication OR role.rolbypassrls)
                        AND NOT EXISTS (SELECT 1 FROM pg_auth_members held
                                        WHERE held.member = role.oid)
                        AND NOT EXISTS (SELECT 1 FROM pg_auth_members mine
                                        JOIN pg_roles login ON login.oid = mine.member
                                        WHERE mine.roleid = role.oid
                                          AND login.rolname = current_user
                                          AND mine.inherit_option)
                        AND NOT has_database_privilege(role.oid, current_database(), 'CREATE')
                 FROM pg_roles role WHERE role.rolname=$1",
                &[&name],
            )
            .await?
            .get(0);
        if !plain {
            return Err(PostgresError::Invalid(format!(
                "role {name} can do more than a deployment role may, or the login role inherits it"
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
