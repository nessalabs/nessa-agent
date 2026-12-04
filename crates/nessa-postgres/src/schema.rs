use crate::{Pool, PostgresError};
use nessa_deployment::DeploymentId;
use sha2::{Digest, Sha256};

/// One versioned piece of a deployment's schema, such as the lease tables.
#[derive(Clone, Copy, Debug)]
pub struct SchemaComponent {
    pub name: &'static str,
    pub version: i32,
    /// Statements that create the component in an empty schema. `{schema}`
    /// stands for the quoted schema name.
    pub create: &'static str,
}

/// The Postgres schemas of one deployment: `deployment` for Nessa's own
/// tables, `records` for the shared record store (event-stream keeps its own
/// tables and versions there).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeploymentSchemas {
    pub deployment: String,
    pub records: String,
}

impl DeploymentSchemas {
    /// Schema names from the deployment id: `d_`/`r_` then the id with `-`
    /// as `_` when it fits a Postgres name, else `dh_`/`rh_` then 128 bits of
    /// the id's digest and as much of the id as fits. A literal name's second
    /// character is `_` and a shortened one's is `h`, so no short id can name
    /// a long id's schema (deployment ids have no `_` of their own).
    pub fn for_deployment(id: &DeploymentId) -> Self {
        Self {
            deployment: name('d', id),
            records: name('r', id),
        }
    }
}

const MAX_NAME: usize = 63;

fn name(kind: char, id: &DeploymentId) -> String {
    let label = id.as_str().replace('-', "_");
    if 2 + label.len() <= MAX_NAME {
        return format!("{kind}_{label}");
    }
    let digest: String = Sha256::digest(id.as_str().as_bytes())[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let keep = MAX_NAME - 3 - digest.len() - 1;
    format!("{kind}h_{digest}_{}", &label[..keep])
}

/// Make `component` present at its version in `schema`, or refuse.
///
/// An empty schema gets the component created and its version recorded, in
/// one transaction under an advisory lock, so two replicas starting together
/// create it once. A schema holding another version is refused (contract 9):
/// hosted stores never migrate or recreate on their own.
pub async fn ensure_schema(
    pool: &Pool,
    schema: &str,
    component: SchemaComponent,
) -> Result<(), PostgresError> {
    if !valid_identifier(schema) {
        return Err(PostgresError::Invalid(format!("schema name {schema:?}")));
    }
    let mut client = pool.get().await?;
    let transaction = client.transaction().await?;
    transaction
        .execute(
            "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
            &[&format!("nessa-schema:{schema}")],
        )
        .await?;
    transaction
        .batch_execute(&format!(
            "CREATE SCHEMA IF NOT EXISTS \"{schema}\";
             CREATE TABLE IF NOT EXISTS \"{schema}\".nessa_schema_versions(
               component text PRIMARY KEY, version integer NOT NULL);"
        ))
        .await?;
    let found: Option<i32> = transaction
        .query_opt(
            &format!("SELECT version FROM \"{schema}\".nessa_schema_versions WHERE component=$1"),
            &[&component.name],
        )
        .await?
        .map(|row| row.get(0));
    match found {
        Some(version) if version == component.version => {}
        Some(found) => {
            return Err(PostgresError::SchemaMismatch {
                schema: schema.into(),
                component: component.name,
                found,
                expected: component.version,
            })
        }
        None => {
            transaction
                .batch_execute(
                    &component
                        .create
                        .replace("{schema}", &format!("\"{schema}\"")),
                )
                .await?;
            transaction
                .execute(
                    &format!(
                        "INSERT INTO \"{schema}\".nessa_schema_versions(component,version) VALUES($1,$2)"
                    ),
                    &[&component.name, &component.version],
                )
                .await?;
        }
    }
    transaction.commit().await?;
    Ok(())
}

pub(crate) fn valid_identifier(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= MAX_NAME
        && (bytes[0].is_ascii_lowercase() || bytes[0] == b'_')
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_valid_and_distinct_for_every_id_length() {
        for length in 1..=63 {
            let id = DeploymentId::new("a".repeat(length)).unwrap();
            let schemas = DeploymentSchemas::for_deployment(&id);
            assert!(valid_identifier(&schemas.deployment), "{schemas:?}");
            assert!(valid_identifier(&schemas.records), "{schemas:?}");
            assert_ne!(schemas.deployment, schemas.records);
        }
        let a = DeploymentSchemas::for_deployment(&DeploymentId::new("a".repeat(63)).unwrap());
        let b = DeploymentSchemas::for_deployment(
            &DeploymentId::new(format!("{}b", "a".repeat(62))).unwrap(),
        );
        assert_ne!(a, b, "long ids that share a prefix keep apart");
        // A long id and a short one never share a schema, whatever the
        // short one spells: every long id's names begin with `dh_`/`rh_`,
        // which no literal `d_`/`r_` name can.
        let long = DeploymentSchemas::for_deployment(&DeploymentId::new("a".repeat(62)).unwrap());
        for length in 1..=61 {
            let short =
                DeploymentSchemas::for_deployment(&DeploymentId::new("a".repeat(length)).unwrap());
            assert!(short.deployment.starts_with("d_") && short.records.starts_with("r_"));
            assert_ne!(short.deployment, long.deployment);
        }
        assert!(long.deployment.starts_with("dh_") && long.records.starts_with("rh_"));
        let spelled = DeploymentSchemas::for_deployment(
            &DeploymentId::new(format!("{}-{}", "a".repeat(52), &long.deployment[3..11])).unwrap(),
        );
        assert_ne!(spelled.deployment, long.deployment);
        assert_eq!(
            DeploymentSchemas::for_deployment(&DeploymentId::new("acme-eu").unwrap()).deployment,
            "d_acme_eu"
        );
    }
}
