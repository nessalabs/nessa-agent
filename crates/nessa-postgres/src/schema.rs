use crate::{Pool, PostgresError};
use nessa_deployment::DeploymentId;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug)]
pub struct SchemaComponent {
    pub name: &'static str,
    pub version: i32,
    pub create: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeploymentSchemas {
    pub deployment: String,
    pub records: String,
}

impl DeploymentSchemas {
    pub fn for_deployment(id: &DeploymentId) -> Self {
        Self {
            deployment: name("d", id),
            records: name("r", id),
        }
    }

    pub fn audit(id: &DeploymentId) -> String {
        name("a", id)
    }

    pub fn usage(id: &DeploymentId) -> String {
        name("u", id)
    }

    pub fn store(id: &DeploymentId, store: &str) -> Result<String, PostgresError> {
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
        if store.is_empty() || !store.bytes().all(plain) || store.len() > 24 {
            return Err(PostgresError::Invalid(format!("store name {store:?}")));
        }
        Ok(name(&format!("s{store}"), id))
    }
}

const MAX_NAME: usize = 63;

fn name(prefix: &str, id: &DeploymentId) -> String {
    let label = id.as_str().replace('-', "_");
    if prefix.len() + 1 + label.len() <= MAX_NAME {
        return format!("{prefix}_{label}");
    }
    let digest: String = Sha256::digest(id.as_str().as_bytes())[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let keep = MAX_NAME.saturating_sub(prefix.len() + 2 + digest.len() + 1);
    format!("{prefix}h_{digest}_{}", &label[..keep.min(label.len())])
}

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
    ensure_in(&transaction, schema, component).await?;
    transaction.commit().await?;
    Ok(())
}

pub(crate) const VERSIONS: &str = "nessa_schema_versions";

pub(crate) async fn lock(
    transaction: &tokio_postgres::Transaction<'_>,
    schema: &str,
) -> Result<(), tokio_postgres::Error> {
    transaction
        .execute(
            "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
            &[&format!("nessa-schema:{schema}")],
        )
        .await
        .map(drop)
}

pub(crate) async fn versions_in(
    client: &impl tokio_postgres::GenericClient,
    schema: &str,
) -> Result<Vec<(String, i32)>, tokio_postgres::Error> {
    client
        .query(
            &format!("SELECT component, version FROM \"{schema}\".{VERSIONS} ORDER BY component"),
            &[],
        )
        .await?
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect()
}

pub(crate) async fn ensure_in(
    transaction: &tokio_postgres::Transaction<'_>,
    schema: &str,
    component: SchemaComponent,
) -> Result<(), PostgresError> {
    lock(transaction, schema).await?;
    transaction
        .batch_execute(&format!(
            "CREATE SCHEMA IF NOT EXISTS \"{schema}\";
             CREATE TABLE IF NOT EXISTS \"{schema}\".{VERSIONS}(
               component text PRIMARY KEY, version integer NOT NULL);"
        ))
        .await?;
    let found: Option<i32> = transaction
        .query_opt(
            &format!("SELECT version FROM \"{schema}\".{VERSIONS} WHERE component=$1"),
            &[&component.name],
        )
        .await?
        .map(|row| row.get(0));
    let standing = nessa_deployment::application::SchemaVersion {
        schema: schema.into(),
        component: component.name,
        found,
        expected: component.version,
    };
    match found {
        Some(_) if standing.matches() => {}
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
                .batch_execute(&format!("SET LOCAL search_path TO \"{schema}\""))
                .await?;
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
                        "INSERT INTO \"{schema}\".{VERSIONS}(component,version) VALUES($1,$2)"
                    ),
                    &[&component.name, &component.version],
                )
                .await?;
        }
    }
    Ok(())
}

pub fn valid_identifier(name: &str) -> bool {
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
    fn store_schemas_are_valid_and_apart_per_store_and_deployment() {
        let short = DeploymentId::new("acme-eu").unwrap();
        assert_eq!(
            DeploymentSchemas::store(&short, "webhooks").unwrap(),
            "swebhooks_acme_eu"
        );
        let long = DeploymentId::new("a".repeat(63)).unwrap();
        let other = DeploymentId::new(format!("{}b", "a".repeat(62))).unwrap();
        for store in ["browsersessions", "webhooks"] {
            let name = DeploymentSchemas::store(&long, store).unwrap();
            assert!(valid_identifier(&name), "{name}");
            assert_ne!(name, DeploymentSchemas::store(&other, store).unwrap());
        }
        assert_ne!(
            DeploymentSchemas::store(&long, "webhooks").unwrap(),
            DeploymentSchemas::store(&long, "browsersessions").unwrap()
        );
        assert!(DeploymentSchemas::store(&short, "Bad-Name").is_err());
        assert!(DeploymentSchemas::store(&short, "a_b").is_err());
        assert_ne!(
            DeploymentSchemas::store(&DeploymentId::new("b-c").unwrap(), "a").unwrap(),
            DeploymentSchemas::store(&DeploymentId::new("c").unwrap(), "ab").unwrap()
        );
    }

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
