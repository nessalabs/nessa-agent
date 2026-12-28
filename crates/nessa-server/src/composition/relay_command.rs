use crate::{
    cli::entrypoint::RelayOrg,
    core::RunError,
    relay::{
        application::{Relay, RelayLimits},
        infrastructure::{serve_tcp, Ed25519Proofs, OrgStatements, OsRelayEntropy},
    },
    timer::{Timer, TokioTimer},
};
use nessa_auth::domain::OrganizationId;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use std::{
    io::{self, Write},
    sync::Arc,
};
use tokio::net::TcpListener;

pub(super) async fn execute(listen: &str, org: Option<RelayOrg>) -> Result<(), RunError> {
    let org = org.map(statements).transpose()?;
    let listener = TcpListener::bind(listen)
        .await
        .map_err(|error| RunError::Agent(format!("{listen}: cannot listen: {error}")))?;
    let address = listener.local_addr()?;
    let timer: Arc<dyn Timer> = Arc::new(TokioTimer::new());
    let relay = match org {
        Some(org) => Relay::for_org(
            timer.clone(),
            Arc::new(OsRelayEntropy),
            Arc::new(Ed25519Proofs),
            Arc::new(org),
            RelayLimits::default(),
        ),
        None => Relay::new(
            timer.clone(),
            Arc::new(OsRelayEntropy),
            Arc::new(Ed25519Proofs),
            RelayLimits::default(),
        ),
    };
    let _ = writeln!(io::stderr(), "Relay listening on {address}");
    serve_tcp(listener, relay, timer, stopped()).await;
    Ok(())
}

fn statements(org: RelayOrg) -> Result<OrgStatements, RunError> {
    let organization = OrganizationId::new(&org.organization)
        .map_err(|_| RunError::Agent(format!("{}: not an organization id", org.organization)))?;
    let keys = org
        .keys
        .iter()
        .map(|key| {
            DeviceKey::from_hex(key)
                .ok_or_else(|| RunError::Agent(format!("{key}: not a 64-digit hex key")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(OrgStatements::new(
        organization,
        keys,
        Arc::new(super::local_auth::SystemClock),
    ))
}

async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let (Ok(mut interrupt), Ok(mut terminate)) = (
            signal(SignalKind::interrupt()),
            signal(SignalKind::terminate()),
        ) else {
            tracing::error!("signals cannot stop nessa relay serve; it stops when killed");
            return std::future::pending().await;
        };
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    if tokio::signal::ctrl_c().await.is_err() {
        tracing::error!("Ctrl-C cannot stop nessa relay serve; it stops when killed");
        std::future::pending::<()>().await;
    }
}
