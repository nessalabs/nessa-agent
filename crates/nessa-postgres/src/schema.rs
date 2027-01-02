use crate::{DeploymentRole, Fence, Pool, PostgresError};
use nessa_deployment::{CellId, DeploymentId, Epoch, Fenced};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug)]
pub struct SchemaComponent {
    pub name: &'static str,
    pub version: i32,
    pub create: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct SchemaStep {
    pub from: i32,
    pub statements: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeploymentSchemas {
    pub deployment: String,
    pub records: String,
}

impl DeploymentSchemas {
    pub fn for_deployment(id: &DeploymentId) -> Self {
        Self {
            deployment: name("d", id.as_str()),
            records: name("r", id.as_str()),
        }
    }

    pub fn audit(id: &DeploymentId) -> String {
        name("a", id.as_str())
    }

    pub fn usage(id: &DeploymentId) -> String {
        name("u", id.as_str())
    }

    pub fn role(id: &DeploymentId) -> String {
        name("nd", id.as_str())
    }

    pub fn cell(id: &CellId) -> String {
        name("c", id.as_str())
    }

    pub fn belongs(id: &DeploymentId, schema: &str) -> bool {
        let Some((prefix, _)) = schema.split_once('_') else {
            return false;
        };
        let kind = |prefix: &str| {
            matches!(prefix, "d" | "r" | "u")
                || prefix
                    .strip_prefix('s')
                    .is_some_and(|store| Self::store(id, store).is_ok())
        };
        [Some(prefix), prefix.strip_suffix('h')]
            .into_iter()
            .flatten()
            .any(|prefix| kind(prefix) && schema == name(prefix, id.as_str()))
    }

    pub fn store(id: &DeploymentId, store: &str) -> Result<String, PostgresError> {
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
        if store.is_empty() || !store.bytes().all(plain) || store.len() > 24 || store.ends_with('h')
        {
            return Err(PostgresError::Invalid(format!("store name {store:?}")));
        }
        Ok(name(&format!("s{store}"), id.as_str()))
    }
}

const MAX_NAME: usize = 63;

fn name(prefix: &str, id: &str) -> String {
    let label = id.replace('-', "_");
    if prefix.len() + 1 + label.len() <= MAX_NAME {
        return format!("{prefix}_{label}");
    }
    let digest: String = Sha256::digest(id.as_bytes())[..16]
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
    let create = prepared(pool, schema).await?;
    let mut client = pool.get().await?;
    let transaction = client.transaction().await?;
    ensure_in(&transaction, schema, component, &[], create).await?;
    transaction.commit().await?;
    Ok(())
}

pub async fn ensure_fenced_schema(
    pool: &Pool,
    schema: &str,
    (table, fence): (SchemaComponent, &Fence),
    epoch: Epoch,
    component: SchemaComponent,
    steps: &[SchemaStep],
) -> Result<Fenced, PostgresError> {
    let create = prepared(pool, schema).await?;
    let mut client = pool.get().await?;
    let transaction = client.transaction().await?;
    ensure_in(&transaction, schema, table, &[], create).await?;
    transaction
        .batch_execute(&format!("SET LOCAL search_path TO \"{schema}\""))
        .await?;
    standing(&transaction, schema, component, steps).await?;
    if fence.raise(&transaction, epoch).await? == Fenced::Deposed {
        return Ok(Fenced::Deposed);
    }
    ensure_in(&transaction, schema, component, steps, false).await?;
    transaction.commit().await?;
    Ok(Fenced::Holds)
}

async fn prepared(pool: &Pool, schema: &str) -> Result<bool, PostgresError> {
    if !valid_identifier(schema) {
        return Err(PostgresError::Invalid(format!("schema name {schema:?}")));
    }
    let lock = format!("nessa-schema:{schema}");
    let locked = "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))";
    match pool.role() {
        None => Ok(true),
        Some(role) => {
            assign_schema(pool, role, schema, locked, &lock).await?;
            Ok(false)
        }
    }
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
    steps: &[SchemaStep],
    create: bool,
) -> Result<(), PostgresError> {
    lock(transaction, schema).await?;
    let create = if create {
        format!("CREATE SCHEMA IF NOT EXISTS \"{schema}\";")
    } else {
        String::new()
    };
    transaction
        .batch_execute(&format!(
            "{create}
             CREATE TABLE IF NOT EXISTS \"{schema}\".{VERSIONS}(
               component text PRIMARY KEY, version integer NOT NULL);"
        ))
        .await?;
    match standing(transaction, schema, component, steps).await? {
        Standing::Current => {}
        Standing::Older(found) => {
            upgrade(transaction, schema, component, steps, found).await?;
        }
        Standing::Absent => {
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

enum Standing {
    Absent,
    Current,
    Older(i32),
}

pub(crate) fn can_upgrade(steps: &[SchemaStep], found: i32, expected: i32) -> bool {
    if found >= expected {
        return false;
    }
    let mut reached = found;
    for step in steps.iter().skip_while(|step| step.from != found) {
        if step.from != reached {
            break;
        }
        let Some(next) = reached.checked_add(1) else {
            return false;
        };
        reached = next;
    }
    reached == expected
}

async fn standing(
    transaction: &tokio_postgres::Transaction<'_>,
    schema: &str,
    component: SchemaComponent,
    steps: &[SchemaStep],
) -> Result<Standing, PostgresError> {
    let found: Option<i32> = transaction
        .query_opt(
            &format!("SELECT version FROM \"{schema}\".{VERSIONS} WHERE component=$1"),
            &[&component.name],
        )
        .await?
        .map(|row| row.get(0));
    let version = nessa_deployment::application::SchemaVersion {
        schema: schema.into(),
        component: component.name,
        found,
        expected: component.version,
        upgradable: found.is_some_and(|found| can_upgrade(steps, found, component.version)),
    };
    match found {
        None => Ok(Standing::Absent),
        Some(_) if version.matches() => Ok(Standing::Current),
        Some(found) if version.needs_upgrade() => Ok(Standing::Older(found)),
        Some(found) => Err(PostgresError::SchemaMismatch {
            schema: schema.into(),
            component: component.name,
            found,
            expected: component.version,
        }),
    }
}

async fn upgrade(
    transaction: &tokio_postgres::Transaction<'_>,
    schema: &str,
    component: SchemaComponent,
    steps: &[SchemaStep],
    found: i32,
) -> Result<(), PostgresError> {
    transaction
        .batch_execute(&format!("SET LOCAL search_path TO \"{schema}\""))
        .await?;
    let mut reached = found;
    for step in steps.iter().skip_while(|step| step.from != found) {
        if step.from != reached {
            break;
        }
        transaction
            .batch_execute(
                &step
                    .statements
                    .replace("{schema}", &format!("\"{schema}\"")),
            )
            .await
            .map_err(|error| PostgresError::from_step(schema, component.name, step.from, error))?;
        reached += 1;
    }
    if reached != component.version {
        return Err(PostgresError::SchemaMismatch {
            schema: schema.into(),
            component: component.name,
            found,
            expected: component.version,
        });
    }
    transaction
        .execute(
            &format!("UPDATE \"{schema}\".{VERSIONS} SET version=$2 WHERE component=$1"),
            &[&component.name, &component.version],
        )
        .await?;
    Ok(())
}

async fn assign_schema(
    pool: &Pool,
    role: &DeploymentRole,
    schema: &str,
    locked: &str,
    lock: &str,
) -> Result<(), PostgresError> {
    if !DeploymentSchemas::belongs(role.deployment(), schema) {
        return Err(PostgresError::Invalid(format!(
            "schema {schema} is not one of {}'s",
            role.deployment().as_str()
        )));
    }
    let mut client = pool.cell().get().await?;
    let transaction = client.transaction().await?;
    transaction.execute(locked, &[&lock]).await?;
    transaction
        .batch_execute(&format!(
            "CREATE SCHEMA IF NOT EXISTS \"{schema}\" AUTHORIZATION \"{}\"",
            role.name()
        ))
        .await?;
    let owner: String = transaction
        .query_one(
            "SELECT pg_get_userbyid(nspowner)::text FROM pg_namespace WHERE nspname=$1",
            &[&schema],
        )
        .await?
        .get(0);
    if owner != role.name() {
        return Err(PostgresError::Invalid(format!(
            "schema {schema} belongs to {owner}, not to {}",
            role.name()
        )));
    }
    transaction.commit().await?;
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
    fn role_and_cell_names_are_valid_and_apart_from_schemas() {
        for length in [1, 30, 60, 61, 62, 63] {
            let id = DeploymentId::new("a".repeat(length)).unwrap();
            let role = DeploymentSchemas::role(&id);
            let cell = DeploymentSchemas::cell(&CellId::new("a".repeat(length)).unwrap());
            let schemas = DeploymentSchemas::for_deployment(&id);
            assert!(
                valid_identifier(&role) && valid_identifier(&cell),
                "{role} {cell}"
            );
            let names = [
                role,
                cell,
                schemas.deployment,
                schemas.records,
                DeploymentSchemas::usage(&id),
            ];
            for (index, name) in names.iter().enumerate() {
                assert!(!names[..index].contains(name), "{names:?}");
            }
        }
        assert_eq!(
            DeploymentSchemas::role(&DeploymentId::new("acme-eu").unwrap()),
            "nd_acme_eu"
        );
        assert_eq!(
            DeploymentSchemas::cell(&CellId::new("eu-1").unwrap()),
            "c_eu_1"
        );
    }

    #[test]
    fn a_schema_belongs_to_the_deployment_it_is_named_for() {
        let long = DeploymentId::new("a".repeat(63)).unwrap();
        let near = DeploymentId::new(format!("{}b", "a".repeat(62))).unwrap();
        let short = DeploymentId::new("acme").unwrap();
        let other = DeploymentId::new("acme-eu").unwrap();
        for id in [&long, &near, &short, &other] {
            let schemas = DeploymentSchemas::for_deployment(id);
            let own = [
                schemas.deployment,
                schemas.records,
                DeploymentSchemas::usage(id),
                DeploymentSchemas::store(id, "webhooks").unwrap(),
            ];
            for schema in &own {
                assert!(DeploymentSchemas::belongs(id, schema), "{schema}");
                for stranger in [&long, &near, &short, &other] {
                    assert_eq!(
                        DeploymentSchemas::belongs(stranger, schema),
                        stranger == id,
                        "{schema} for {}",
                        stranger.as_str()
                    );
                }
            }
            assert!(!DeploymentSchemas::belongs(
                id,
                &DeploymentSchemas::role(id)
            ));
        }
        for foreign in [
            "public",
            "c_acme",
            "x_acme",
            "acme",
            "d_",
            "s_acme",
            "sBad_acme",
        ] {
            assert!(!DeploymentSchemas::belongs(&short, foreign), "{foreign}");
        }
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
