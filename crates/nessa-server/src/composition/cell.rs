use crate::core::RunError;
use nessa_deployment::application::{
    OrgTenancy, Revision, TenancyApplied, TenancyState, TenancyStore,
};
use nessa_deployment::{DeploymentId, Epoch};
use nessa_gateway::cell::child::{ChildFactory, ChildGateway, Timing};
use nessa_gateway::cell::front::{Front, FrontTiming};
use nessa_gateway::cell::infrastructure::{HttpProbe, ProcessSpawner};
use nessa_gateway::cell::launch::SettingsFiles;
use nessa_gateway::cell::DeploymentHost;
use nessa_gateway::cli::entrypoint::{CellCommand, CELL_HELP};
use nessa_gateway::env::{inherited_from_system, CellSettings, CellStore, CellTenancy};
use nessa_timer::clock;
use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

const OBSERVE_EVERY: Duration = Duration::from_secs(2);
const TENANCY_POOL: usize = 4;

fn refused(error: &dyn std::fmt::Display) -> RunError {
    RunError::Agent(format!("nessa cell: {error}"))
}

async fn tenancy(store: &CellStore) -> Result<Arc<dyn TenancyStore>, RunError> {
    match &store.tenancy {
        CellTenancy::File(file) => {
            let file = file.clone();
            let opened = tokio::task::spawn_blocking(move || nessa_sql::SqliteTenancy::open(&file))
                .await
                .map_err(|error| refused(&error))?
                .map_err(|error| refused(&error))?;
            Ok(Arc::new(opened))
        }
        CellTenancy::Postgres(url) => {
            let options = nessa_postgres::PoolOptions {
                size: TENANCY_POOL,
                ..nessa_postgres::PoolOptions::default()
            };
            let pool = nessa_postgres::Pool::new(url, options).map_err(|error| refused(&error))?;
            let opened = nessa_postgres::PostgresTenancy::open(pool, &store.cell)
                .await
                .map_err(|error| refused(&error))?;
            Ok(Arc::new(opened))
        }
    }
}

pub(crate) fn line(row: &OrgTenancy) -> String {
    format!(
        "{} organization={} state={} placement-epoch={} revision={}\n",
        row.deployment.as_str(),
        row.organization,
        row.state.as_str(),
        row.placement_epoch.get(),
        row.revision.get()
    )
}

pub(crate) async fn list(store: &dyn TenancyStore, out: &mut dyn Write) -> Result<(), RunError> {
    let rows = store.list().await.map_err(|error| refused(&error))?;
    let text: String = rows.iter().map(line).collect();
    let _ = out.write_all(text.as_bytes());
    Ok(())
}

pub(crate) struct Put {
    pub(crate) deployment: String,
    pub(crate) organization: String,
    pub(crate) state: String,
    pub(crate) placement_epoch: u64,
    pub(crate) expected_revision: Option<u64>,
}

pub(crate) async fn put(
    store: &dyn TenancyStore,
    put: Put,
    out: &mut dyn Write,
) -> Result<(), RunError> {
    let deployment =
        DeploymentId::new(put.deployment).map_err(|_| refused(&"DEPLOYMENT is not a valid id"))?;
    let state = TenancyState::parse(&put.state)
        .ok_or_else(|| refused(&"--state is serving, suspended or gone"))?;
    let placement_epoch = Epoch::new(put.placement_epoch)
        .map_err(|_| refused(&"--placement-epoch is out of range"))?;
    let next = OrgTenancy {
        deployment,
        organization: put.organization,
        state,
        placement_epoch,
        revision: Revision::new(1),
    };
    let applied = store
        .put(put.expected_revision.map(Revision::new), next)
        .await
        .map_err(|error| refused(&error))?;
    match applied {
        TenancyApplied::Committed(revision) => {
            let _ = writeln!(out, "revision={}", revision.get());
            Ok(())
        }
        other => Err(refused(&format!(
            "the row was not written: {}",
            other.refusal().unwrap_or("refused")
        ))),
    }
}

async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let (Ok(mut interrupt), Ok(mut terminate)) = (
            signal(SignalKind::interrupt()),
            signal(SignalKind::terminate()),
        ) else {
            tracing::error!("signals cannot stop nessa cell serve; it stops when killed");
            return std::future::pending().await;
        };
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    if tokio::signal::ctrl_c().await.is_err() {
        tracing::error!("Ctrl-C cannot stop nessa cell serve; it stops when killed");
        std::future::pending::<()>().await;
    }
}

async fn observe(host: DeploymentHost<ChildGateway>, files: Arc<SettingsFiles>) {
    loop {
        let reading = files.clone();
        match tokio::task::spawn_blocking(move || reading.refresh()).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::warn!(%error, "cell settings files could not be read"),
            Err(error) => tracing::warn!(%error, "cell settings files could not be read"),
        }
        if let Err(error) = host.observe().await {
            tracing::warn!(%error, "cell tenancy rows could not be read");
        }
        clock::sleep(OBSERVE_EVERY).await;
    }
}

async fn serve() -> Result<(), RunError> {
    let settings = CellSettings::from_system().map_err(|error| refused(&error))?;
    let store = tenancy(&settings.store).await?;
    let program = match settings.gateway.clone() {
        Some(program) => program,
        None => std::env::current_exe().map_err(|error| refused(&error))?,
    };
    let files = Arc::new(SettingsFiles::new(
        settings.deployments.clone(),
        program,
        settings.gateway_arguments.clone(),
        inherited_from_system(),
    ));
    files
        .refresh()
        .map_err(|error| refused(&format!("{}: {error}", settings.deployments.display())))?;
    let factory = Arc::new(ChildFactory::new(
        Arc::new(ProcessSpawner),
        Arc::new(HttpProbe),
        files.clone(),
        Timing::default(),
    ));
    let host = DeploymentHost::new(store, factory.clone());
    let losing = host.clone();
    factory.on_lost(Arc::new(move |deployment, runtime| {
        tracing::warn!(nessa.deployment = %deployment.as_str(), "a gateway process ended by itself");
        losing.lost(deployment, runtime);
    }));
    let listener = tokio::net::TcpListener::bind(settings.listen)
        .await
        .map_err(|source| RunError::Bind {
            addr: settings.listen.to_string(),
            source,
        })?;
    tracing::info!(
        nessa.cell = %settings.store.cell.as_str(),
        listen_addr = %settings.listen,
        "cell listening"
    );
    let front = Front::new(host.clone(), files.clone(), FrontTiming::default());
    let served = tokio::select! {
        served = front.serve(listener) => served.map_err(RunError::Serve),
        () = observe(host.clone(), files) => Ok(()),
        () = stopped() => Ok(()),
    };
    host.drain().await;
    served
}

pub(crate) async fn execute(command: CellCommand) -> Result<(), RunError> {
    let mut out = std::io::stdout();
    match command {
        CellCommand::Help => {
            let _ = out.write_all(CELL_HELP.as_bytes());
            Ok(())
        }
        CellCommand::Serve => serve().await,
        CellCommand::TenancyList => {
            let settings = CellStore::from_system().map_err(|error| refused(&error))?;
            list(tenancy(&settings).await?.as_ref(), &mut out).await
        }
        CellCommand::TenancyPut {
            deployment,
            organization,
            state,
            placement_epoch,
            expected_revision,
        } => {
            let settings = CellStore::from_system().map_err(|error| refused(&error))?;
            let row = Put {
                deployment,
                organization,
                state,
                placement_epoch,
                expected_revision,
            };
            put(tenancy(&settings).await?.as_ref(), row, &mut out).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_deployment::infrastructure::MemoryTenancy;

    fn row(state: &str, epoch: u64, expected: Option<u64>) -> Put {
        Put {
            deployment: "acme".into(),
            organization: "org_1".into(),
            state: state.into(),
            placement_epoch: epoch,
            expected_revision: expected,
        }
    }

    #[tokio::test]
    async fn spec_cellsettings_004_tenancy_put_writes_one_row_and_says_why_it_did_not() {
        let store = MemoryTenancy::new();
        let mut out = Vec::new();
        put(&store, row("serving", 3, None), &mut out)
            .await
            .unwrap();
        assert_eq!(out, b"revision=1\n");
        let conflict = put(&store, row("suspended", 3, None), &mut Vec::new()).await;
        assert!(format!("{conflict:?}").contains("conflict"), "{conflict:?}");
        let stale = put(&store, row("suspended", 2, Some(1)), &mut Vec::new()).await;
        assert!(format!("{stale:?}").contains("not written"), "{stale:?}");
        assert!(put(&store, row("paused", 3, Some(1)), &mut Vec::new())
            .await
            .is_err());
        assert!(put(&store, row("serving", 0, Some(1)), &mut Vec::new())
            .await
            .is_err());
        put(&store, row("suspended", 4, Some(1)), &mut Vec::new())
            .await
            .unwrap();
        let mut listed = Vec::new();
        list(&store, &mut listed).await.unwrap();
        assert_eq!(
            String::from_utf8(listed).unwrap(),
            "acme organization=org_1 state=suspended placement-epoch=4 revision=2\n"
        );
    }
}
