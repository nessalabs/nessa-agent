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
            deployment: name('d', id),
            records: name('r', id),
        }
    }
}

const MAX_NAME: usize = 63;

pub fn store_schema(id: &DeploymentId, store: &str) -> Result<String, PostgresError> {
    let plain_name = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    if store.is_empty() || !store.bytes().all(plain_name) || store.len() > 24 {
        return Err(PostgresError::Invalid(format!("store name {store:?}")));
    }
    let label = id.as_str().replace('-', "_");
    let plain = format!("s_{store}_{label}");
    if plain.len() <= MAX_NAME {
        return Ok(plain);
    }
    let digest: String = Sha256::digest(id.as_str().as_bytes())[..12]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(format!("sh_{store}_{digest}"))
}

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
    fn store_schemas_are_valid_and_apart_per_store_and_deployment() {
        let short = DeploymentId::new("acme-eu").unwrap();
        assert_eq!(
            store_schema(&short, "webhooks").unwrap(),
            "s_webhooks_acme_eu"
        );
        let long = DeploymentId::new("a".repeat(63)).unwrap();
        let other = DeploymentId::new(format!("{}b", "a".repeat(62))).unwrap();
        for store in ["browsersessions", "webhooks"] {
            let name = store_schema(&long, store).unwrap();
            assert!(valid_identifier(&name), "{name}");
            assert_ne!(name, store_schema(&other, store).unwrap());
        }
        assert_ne!(
            store_schema(&long, "webhooks").unwrap(),
            store_schema(&long, "browsersessions").unwrap()
        );
        assert!(store_schema(&short, "Bad-Name").is_err());
        assert!(store_schema(&short, "a_b").is_err());
        assert_ne!(
            store_schema(&DeploymentId::new("b-c").unwrap(), "a").unwrap(),
            store_schema(&DeploymentId::new("c").unwrap(), "ab").unwrap()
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
