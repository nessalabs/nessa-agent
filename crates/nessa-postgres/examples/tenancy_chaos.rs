use nessa_deployment::application::{
    OrgTenancy, Revision, TenancyApplied, TenancyState, TenancyStore,
};
use nessa_deployment::{CellId, DeploymentId, Epoch};
use nessa_postgres::{
    ensure_schema, DeploymentRole, DeploymentSchemas, Pool, PoolOptions, PostgresError,
    PostgresTenancy, SchemaComponent,
};
use std::process::ExitCode;

const NOTES: SchemaComponent = SchemaComponent {
    name: "notes",
    version: 1,
    create: "CREATE TABLE {schema}.notes(body text NOT NULL);",
};

type Failure = Box<dyn std::error::Error + Send + Sync>;

fn sized(url: &str, size: usize) -> Result<Pool, PostgresError> {
    Pool::new(
        url,
        PoolOptions {
            size,
            ..PoolOptions::default()
        },
    )
}

struct Random(u64);

impl Random {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound
    }
}

fn number(value: Option<u64>) -> String {
    value.map_or_else(|| "null".to_owned(), |value| value.to_string())
}

async fn open(admin_url: &str, name: &str) -> Result<(), Failure> {
    let admin = sized(admin_url, 1)?;
    let client = admin.get().await?;
    for statement in [
        format!("CREATE ROLE \"{name}\" LOGIN CREATEROLE PASSWORD 'cell'"),
        format!("CREATE DATABASE \"{name}\" OWNER \"{name}\""),
    ] {
        client
            .batch_execute(&statement)
            .await
            .map_err(PostgresError::from)?;
    }
    let (_, rest) = admin_url.split_once("://").ok_or("no scheme")?;
    let host = rest.rsplit_once('@').map_or(rest, |(_, host)| host);
    let host = host.split_once('/').map_or(host, |(host, _)| host);
    println!("{{\"url\":\"postgres://{name}:cell@{host}/{name}\"}}");
    Ok(())
}

async fn close(admin_url: &str, name: &str, deployments: &[String]) -> Result<(), Failure> {
    let admin = sized(admin_url, 1)?;
    let client = admin.get().await?;
    let mut statements = format!("DROP DATABASE IF EXISTS \"{name}\" WITH (FORCE);");
    for deployment in deployments {
        let role = DeploymentSchemas::role(&DeploymentId::new(deployment.clone())?);
        statements.push_str(&format!("DROP ROLE IF EXISTS \"{role}\";"));
    }
    statements.push_str(&format!("DROP ROLE IF EXISTS \"{name}\";"));
    for statement in statements.split_inclusive(';') {
        client
            .batch_execute(statement)
            .await
            .map_err(PostgresError::from)?;
    }
    Ok(())
}

async fn write(arguments: &[String]) -> Result<(), Failure> {
    let [url, cell, deployment, organization, seed, steps] = arguments else {
        return Err("write <url> <cell> <deployment> <organization> <seed> <steps>".into());
    };
    let store = PostgresTenancy::open(sized(url, 2)?, &CellId::new(cell.clone())?).await?;
    let deployment = DeploymentId::new(deployment.clone())?;
    let mut random = Random(seed.parse::<u64>()?.max(1));
    let steps: u64 = steps.parse()?;
    for step in 0..steps {
        let stored = store
            .read(&deployment)
            .await
            .map_err(|error| format!("{error:?}"))?;
        let revision = stored.as_ref().map(|row| row.revision.get());
        let epoch = stored.as_ref().map_or(1, |row| row.placement_epoch.get());
        let expected = match random.below(8) {
            0 => revision.and_then(|revision| revision.checked_sub(1).filter(|at| *at > 0)),
            _ => revision,
        };
        let organization = match random.below(8) {
            0 => "org-intruder".to_owned(),
            _ => organization.clone(),
        };
        let state = match random.below(16) {
            0 if step * 4 > steps * 3 => TenancyState::Gone,
            pick if pick % 2 == 0 => TenancyState::Serving,
            _ => TenancyState::Suspended,
        };
        let epoch = match random.below(6) {
            0 => epoch.saturating_sub(1).max(1),
            1 | 2 => epoch + 1,
            _ => epoch,
        };
        let applied = store
            .put(
                expected.map(Revision::new),
                OrgTenancy {
                    deployment: deployment.clone(),
                    organization: organization.clone(),
                    state,
                    placement_epoch: Epoch::new(epoch)?,
                    revision: Revision::new(1),
                },
            )
            .await
            .map_err(|error| format!("{error:?}"))?;
        let (answer, committed) = match applied {
            TenancyApplied::Committed(revision) => ("committed", Some(revision.get())),
            other => (other.refusal().unwrap_or("committed"), None),
        };
        println!(
            "{{\"expected\":{},\"organization\":\"{organization}\",\"state\":\"{}\",\"epoch\":{epoch},\"answer\":\"{answer}\",\"revision\":{}}}",
            number(expected),
            state.as_str(),
            number(committed),
        );
    }
    Ok(())
}

async fn read(arguments: &[String]) -> Result<(), Failure> {
    let [url, cell, deployment] = arguments else {
        return Err("read <url> <cell> <deployment>".into());
    };
    let store = PostgresTenancy::open(sized(url, 1)?, &CellId::new(cell.clone())?).await?;
    let row = store
        .read(&DeploymentId::new(deployment.clone())?)
        .await
        .map_err(|error| format!("{error:?}"))?;
    match row {
        None => println!("null"),
        Some(row) => println!(
            "{{\"organization\":\"{}\",\"state\":\"{}\",\"epoch\":{},\"revision\":{}}}",
            row.organization,
            row.state.as_str(),
            row.placement_epoch.get(),
            row.revision.get(),
        ),
    }
    Ok(())
}

async fn tenant_pool(url: &str, deployment: &str) -> Result<(Pool, String, String), Failure> {
    let cell = sized(url, 4)?;
    let deployment = DeploymentId::new(deployment.to_owned())?;
    let role = DeploymentRole::ensure(&cell, &deployment).await?;
    let pool = role.pool(&cell, 2)?;
    let schema = DeploymentSchemas::for_deployment(&deployment).deployment;
    ensure_schema(&pool, &schema, NOTES).await?;
    Ok((pool, schema, role.name().to_owned()))
}

async fn schema(arguments: &[String]) -> Result<(), Failure> {
    let [url, deployment] = arguments else {
        return Err("schema <url> <deployment>".into());
    };
    let (_, schema, role) = tenant_pool(url, deployment).await?;
    println!("{{\"schema\":\"{schema}\",\"role\":\"{role}\"}}");
    Ok(())
}

async fn tenant(arguments: &[String]) -> Result<(), Failure> {
    let [url, deployment, other, steps] = arguments else {
        return Err("tenant <url> <deployment> <other> <steps>".into());
    };
    let (pool, own, role) = tenant_pool(url, deployment).await?;
    let foreign = DeploymentSchemas::for_deployment(&DeploymentId::new(other.clone())?).deployment;
    let steps: u64 = steps.parse()?;
    let workers = (0..4u64).map(|worker| {
        let pool = pool.clone();
        let own = own.clone();
        let foreign = foreign.clone();
        let role = role.clone();
        tokio::spawn(async move {
            let mut counts = [0u64; 4];
            for step in 0..steps {
                let client = pool.get().await?;
                let user: String = client
                    .query_one("SELECT current_user::text", &[])
                    .await
                    .map_err(PostgresError::from)?
                    .get(0);
                if user != role {
                    counts[3] += 1;
                }
                client
                    .batch_execute(&format!(
                        "INSERT INTO \"{own}\".notes(body) VALUES('{worker}-{step}')"
                    ))
                    .await
                    .map_err(PostgresError::from)?;
                counts[0] += 1;
                let reach = match (worker + step) % 3 {
                    0 => format!("SELECT body FROM \"{foreign}\".notes"),
                    1 => format!("INSERT INTO \"{foreign}\".notes(body) VALUES('theirs')"),
                    _ => format!("DROP TABLE \"{foreign}\".notes"),
                };
                match client
                    .batch_execute(&reach)
                    .await
                    .map_err(PostgresError::from)
                {
                    Err(PostgresError::Denied(_)) => counts[1] += 1,
                    Ok(()) => counts[2] += 1,
                    Err(error) => return Err(error),
                }
            }
            Ok::<_, PostgresError>(counts)
        })
    });
    let mut total = [0u64; 4];
    for worker in workers.collect::<Vec<_>>() {
        let counts = worker.await??;
        for (sum, count) in total.iter_mut().zip(counts) {
            *sum += count;
        }
    }
    let client = pool.get().await?;
    let rows: i64 = client
        .query_one(&format!("SELECT count(*) FROM \"{own}\".notes"), &[])
        .await
        .map_err(PostgresError::from)?
        .get(0);
    println!(
        "{{\"role\":\"{role}\",\"own\":{},\"denied\":{},\"leaked\":{},\"wrongUser\":{},\"rows\":{rows}}}",
        total[0], total[1], total[2], total[3],
    );
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let done = match arguments.split_first() {
        Some((command, rest)) => match (command.as_str(), rest) {
            ("open", [admin, name]) => open(admin, name).await,
            ("close", [admin, name, deployments @ ..]) => close(admin, name, deployments).await,
            ("write", rest) => write(rest).await,
            ("read", rest) => read(rest).await,
            ("schema", rest) => schema(rest).await,
            ("tenant", rest) => tenant(rest).await,
            _ => Err("open | close | write | read | schema | tenant".into()),
        },
        None => Err("open | close | write | read | schema | tenant".into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
