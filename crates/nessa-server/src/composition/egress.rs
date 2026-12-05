use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use nessa_deployment::{DeploymentId, Epoch};
use nessa_gateway::env::Environment;
use nessa_model_egress::application::{
    Egress, EgressParts, EgressStore, EpochView, ModelGateway, TokenVerifier,
};
use nessa_model_egress::domain::PriceTable;
use nessa_model_egress::infrastructure::anthropic::{self, AnthropicGateway};
use nessa_model_egress::infrastructure::keys_file::FileModelKeys;
use nessa_model_egress::infrastructure::openai::{self, OpenaiGateway};
use nessa_model_egress::infrastructure::route_term::CachedTerm;
use nessa_model_egress::infrastructure::signer::SignerFiles;
use nessa_model_egress::infrastructure::{http, Ledger, SCHEMA};
use nessa_model_egress::LOCAL_DEPLOYMENT;
use tokio::net::TcpListener;

use crate::core::RunError;

const SHIPPED_PRICES: &str = include_str!("../../../../protocol/defaults/model-prices.json");

fn variable(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
}

fn failed(what: &str) -> impl Fn(&dyn std::fmt::Display) -> RunError + '_ {
    move |error| RunError::Agent(format!("nessa egress serve: {what}: {error}"))
}

pub(super) async fn execute(help: bool) -> Result<(), RunError> {
    if help {
        let _ = std::io::stdout().write_all(nessa_gateway::cli::entrypoint::EGRESS_HELP.as_bytes());
        return Ok(());
    }
    let listen = variable("NESSA_EGRESS_LISTEN").ok_or_else(|| {
        RunError::Agent("nessa egress serve: NESSA_EGRESS_LISTEN is not set".into())
    })?;
    let prices = Arc::new(prices()?);
    let config = Environment::from_system()?;
    let place = Place::of(&config)?;
    let ledger = place.ledger().await?;
    let store: Arc<dyn EgressStore> = Arc::new(ledger);
    let forfeited = store
        .reconcile()
        .await
        .map_err(|error| failed("ledger")(&error))?;
    if forfeited > 0 {
        tracing::warn!(
            forfeited,
            "the egress forfeited permits an earlier run left open"
        );
    }
    let term = place.term();
    let signer = place.signer_directory();
    let check = tokio::task::spawn_blocking(move || {
        let files = SignerFiles::in_directory(&signer);
        files.check().or_else(|_| {
            files.signer().map(|signer| {
                nessa_model_egress::infrastructure::signer::Ed25519Check::new(signer.public_key())
            })
        })
    })
    .await
    .map_err(|error| failed("turn signer")(&error))?
    .map_err(|error| failed("turn signer")(&error))?;
    let keys =
        variable("NESSA_EGRESS_MODEL_KEYS").map_or_else(|| place.model_keys(), PathBuf::from);
    let gateways: Vec<Arc<dyn ModelGateway>> = vec![
        Arc::new(AnthropicGateway::new(
            variable("NESSA_EGRESS_ANTHROPIC_URL")
                .unwrap_or_else(|| anthropic::DEFAULT_BASE.into()),
        )),
        Arc::new(OpenaiGateway::new(
            variable("NESSA_EGRESS_OPENAI_URL").unwrap_or_else(|| openai::DEFAULT_BASE.into()),
        )),
    ];
    let deployment = place.deployment_name();
    let peer = place.peer();
    let egress = Arc::new(Egress::new(EgressParts {
        deployment: deployment.clone(),
        term,
        verifier: Arc::new(TokenVerifier::new(Arc::new(check), &deployment)),
        store,
        keys: Arc::new(FileModelKeys::new(keys)),
        gateways,
        prices,
    }));
    let listener = TcpListener::bind(&listen)
        .await
        .map_err(|error| RunError::Agent(format!("{listen}: cannot listen: {error}")))?;
    let address = listener.local_addr()?;
    let _ = writeln!(std::io::stderr(), "Model egress listening on {address}");
    http::serve(listener, egress, peer, stopped())
        .await
        .map_err(|error| failed("serve")(&error))
}

fn prices() -> Result<PriceTable, RunError> {
    let text = match variable("NESSA_EGRESS_PRICE_BOOK") {
        Some(path) => std::fs::read_to_string(&path).map_err(|error| failed(&path)(&error))?,
        None => SHIPPED_PRICES.to_owned(),
    };
    nessa_model_egress::infrastructure::price_book::load(&text)
        .map_err(|error| failed("price book")(&error))
}

struct Place {
    namespace: PathBuf,
}

impl Place {
    fn of(config: &Environment) -> Result<Self, RunError> {
        if config.shared_deployment().is_some() {
            return Err(RunError::Agent(
                "nessa egress serve: a shared deployment's egress needs the sandbox mTLS listener, which is not built yet"
                    .into(),
            ));
        }
        let namespace = config.namespace().ok_or_else(|| {
            RunError::Agent("nessa egress serve: no local namespace is configured".into())
        })?;
        Ok(Self {
            namespace: namespace.to_path_buf(),
        })
    }

    fn deployment_name(&self) -> String {
        LOCAL_DEPLOYMENT.to_owned()
    }

    fn peer(&self) -> String {
        format!("local:{LOCAL_DEPLOYMENT}")
    }

    fn signer_directory(&self) -> PathBuf {
        variable("NESSA_TURN_SIGNER_DIR").map_or_else(
            || nessa_gateway::env::turn_signer(&self.namespace),
            PathBuf::from,
        )
    }

    fn model_keys(&self) -> PathBuf {
        nessa_gateway::env::egress_model_keys(&self.namespace)
    }

    async fn ledger(&self) -> Result<Ledger, RunError> {
        let url = variable("NESSA_LEDGER_DATABASE_URL");
        let deployment = local_deployment()?;
        let path = nessa_gateway::env::egress_ledger(&self.namespace);
        tokio::task::spawn_blocking(move || -> Result<Ledger, RunError> {
            let store = match url {
                Some(url) => {
                    let database = nessa_postgres::BlockingDatabase::open(
                        &url,
                        nessa_postgres::PoolOptions::default(),
                    )
                    .map_err(|error| failed("ledger")(&error))?;
                    let target = nessa_sql::PostgresTarget {
                        database,
                        schema: nessa_postgres::DeploymentSchemas::usage(&deployment),
                    };
                    nessa_sql::SqlStore::postgres(&target, SCHEMA, Epoch::FIRST)
                }
                None => {
                    let directory = path.parent().unwrap_or_else(|| Path::new("."));
                    nessa_local_storage::create_directory(directory)
                        .map_err(|error| failed("ledger")(&error))?;
                    nessa_sql::SqlStore::sqlite(&path, SCHEMA, Epoch::FIRST)
                }
            };
            store
                .map(Ledger::over)
                .map_err(|error| failed("ledger")(&error))
        })
        .await
        .map_err(|error| failed("ledger")(&error))?
    }

    fn term(&self) -> Arc<dyn EpochView> {
        let namespace = self.namespace.clone();
        Arc::new(CachedTerm::local(move || {
            nessa_gateway::env::read_local_term(&namespace)
        }))
    }
}

fn local_deployment() -> Result<DeploymentId, RunError> {
    DeploymentId::new(LOCAL_DEPLOYMENT).map_err(|error| failed("local deployment")(&error))
}

async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let (Ok(mut interrupt), Ok(mut terminate)) = (
            signal(SignalKind::interrupt()),
            signal(SignalKind::terminate()),
        ) else {
            tracing::error!("signals cannot stop nessa egress serve; it stops when killed");
            return std::future::pending().await;
        };
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    if tokio::signal::ctrl_c().await.is_err() {
        tracing::error!("Ctrl-C cannot stop nessa egress serve; it stops when killed");
        std::future::pending::<()>().await;
    }
}
