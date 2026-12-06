use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use nessa_deployment::application::Scheduler;
use nessa_deployment::Epoch;
use nessa_gateway::cli::entrypoint::EGRESS_HELP;
use nessa_gateway::conversation::application::model_accounts::ModelAccountStore;
use nessa_gateway::env::{self as gateway_env, Environment};
use nessa_gateway::product::{BudgetRoutes, ModelAccountRoutes};
use nessa_model_egress::application::reconcile::FINAL_AFTER_MS;
use nessa_model_egress::application::{
    AccountsAt, CostLimitStore, DayRecorded, EgressStoreError, LimitApplied, PayerDays,
    ProviderDays, ProviderUsageReport, Reconciler, RowPage, RowQuery, UsageGrouping, UsageQuery,
    UsageRead, UsageTotals, UsageWindow,
};
use nessa_model_egress::application::{
    Egress, EgressParts, EgressStore, EpochView, Held, ModelGateway, ModelKeys, TokenVerifier,
};
use nessa_model_egress::domain::{
    BudgetScope, CostLimit, CostMicros, LimitPeriod, LimitsAt, PriceTable, UtcDay,
};
use nessa_model_egress::infrastructure::anthropic::{self, AnthropicGateway};
use nessa_model_egress::infrastructure::openai::{self, OpenaiGateway};
use nessa_model_egress::infrastructure::price_book;
use nessa_model_egress::infrastructure::route_term::CachedTerm;
use nessa_model_egress::infrastructure::signer::{Ed25519Check, SignerFiles};
use nessa_model_egress::infrastructure::usage_reports::{
    AnthropicCostReport, FileReportAccounts, OpenaiCostReport, ProviderReports,
};
use nessa_model_egress::infrastructure::{http, Ledger, SCHEMA};
use nessa_model_egress::LOCAL_DEPLOYMENT;
use nessa_sql::SqlStore;
use tokio::net::TcpListener;

use crate::core::RunError;

const HOLD_TTL_MS: u64 = 10_000;
const RENEW_EVERY: Duration = Duration::from_secs(3);
const BUSY_RETRY: Duration = Duration::from_secs(1);
const DRAIN_WITHIN: Duration = Duration::from_secs(30);
const GRACE: Duration = Duration::from_secs(90);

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
        let _ = std::io::stdout().write_all(EGRESS_HELP.as_bytes());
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
    let check = signer_check(place.signer_directory()).await?;
    let keys = model_keys(config).await?;
    take_hold(store.as_ref()).await?;
    let renewing = tokio::spawn(keep_hold(Arc::clone(&store)));
    serve_holding(&place, &listen, prices, store, check, keys, renewing).await
}

async fn serve_holding(
    place: &Place,
    listen: &str,
    prices: Arc<PriceTable>,
    store: Arc<dyn EgressStore>,
    check: Ed25519Check,
    keys: Arc<dyn ModelKeys>,
    mut renewing: tokio::task::JoinHandle<RunError>,
) -> Result<(), RunError> {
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
    let gateways = upstreams();
    let deployment = place.deployment_name();
    let peer = place.peer();
    let egress = Arc::new(Egress::new(EgressParts {
        deployment: deployment.clone(),
        term,
        verifier: Arc::new(TokenVerifier::new(Arc::new(check), &deployment)),
        store: Arc::clone(&store),
        keys,
        gateways,
        prices,
    }));
    let work = egress.work();
    let listener = TcpListener::bind(listen)
        .await
        .map_err(|error| RunError::Agent(format!("{listen}: cannot listen: {error}")))?;
    let address = listener.local_addr()?;
    if !address.ip().is_loopback() {
        return Err(RunError::Agent(format!(
            "nessa egress serve: {address} is not a loopback address; until the sandbox mTLS listener exists the egress takes every caller as the local workload"
        )));
    }
    let _ = writeln!(std::io::stderr(), "Model egress listening on {address}");
    let (stop, stopping) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        stopped().await;
        let _ = stop.send(true);
    });
    let graceful = {
        let mut stopping = stopping.clone();
        async move {
            let _ = stopping.wait_for(|stop| *stop).await;
        }
    };
    let bounded = {
        let mut stopping = stopping;
        async move {
            let _ = stopping.wait_for(|stop| *stop).await;
            nessa_timer::clock::sleep(GRACE).await;
        }
    };
    let ended = tokio::select! {
        served = http::serve(listener, egress, peer, graceful) => {
            served.map_err(|error| failed("serve")(&error))
        }
        () = bounded => Ok(()),
        lost = &mut renewing => Err(lost.unwrap_or_else(|error| failed("ledger hold")(&error))),
    };
    if !work.drained(DRAIN_WITHIN).await {
        tracing::warn!(
            open = work.open(),
            "the egress stopped with ledger rows unwritten; the next start forfeits their permits"
        );
    }
    renewing.abort();
    ended
}

async fn model_keys(config: Environment) -> Result<Arc<dyn ModelKeys>, RunError> {
    let reader = tokio::task::spawn_blocking(move || super::stores::secrets::reader(&config))
        .await
        .map_err(|error| failed("model keys")(&error))??;
    Ok(Arc::new(super::stores::secrets::StoredModelKeys(reader)))
}

async fn signer_check(directory: PathBuf) -> Result<Ed25519Check, RunError> {
    tokio::task::spawn_blocking(move || {
        let files = SignerFiles::in_directory(&directory);
        match files.check() {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => files
                .signer()
                .map(|signer| Ed25519Check::new(signer.public_key())),
            found => found,
        }
    })
    .await
    .map_err(|error| failed("turn signer")(&error))?
    .map_err(|error| failed("turn signer")(&error))
}

async fn take_hold(store: &dyn EgressStore) -> Result<(), RunError> {
    let mut waited = false;
    loop {
        match store
            .hold(HOLD_TTL_MS)
            .await
            .map_err(|error| failed("ledger hold")(&error))?
        {
            Held::Holding { .. } => return Ok(()),
            Held::Busy { .. } | Held::Lapsed => {
                if !waited {
                    tracing::warn!("another egress process holds the ledger; waiting for it");
                    waited = true;
                }
                nessa_timer::clock::sleep(BUSY_RETRY).await;
            }
        }
    }
}

async fn keep_hold(store: Arc<dyn EgressStore>) -> RunError {
    let ttl = Duration::from_millis(HOLD_TTL_MS);
    let mut renewed = nessa_timer::clock::now();
    loop {
        nessa_timer::clock::sleep(RENEW_EVERY).await;
        match store.hold(HOLD_TTL_MS).await {
            Ok(Held::Holding { .. }) => renewed = nessa_timer::clock::now(),
            Ok(Held::Busy { .. }) => {
                return RunError::Agent(
                    "nessa egress serve: another egress process took the ledger".into(),
                )
            }
            Ok(Held::Lapsed) => {
                return RunError::Agent(
                    "nessa egress serve: the ledger hold ran out before it was renewed".into(),
                )
            }
            Err(error) if renewed.elapsed() >= ttl => return failed("ledger hold")(&error),
            Err(error) => tracing::warn!(%error, "the egress could not renew its ledger hold"),
        }
    }
}

fn prices() -> Result<PriceTable, RunError> {
    let text = match variable("NESSA_EGRESS_PRICE_BOOK") {
        Some(path) => std::fs::read_to_string(&path).map_err(|error| failed(&path)(&error))?,
        None => SHIPPED_PRICES.to_owned(),
    };
    price_book::load(&text).map_err(|error| failed("price book")(&error))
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
        if variable("NESSA_LEDGER_DATABASE_URL").is_some() {
            return Err(RunError::Agent(
                "NESSA_LEDGER_DATABASE_URL names a shared deployment's ledger; a local egress keeps its ledger in the namespace"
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
        variable("NESSA_TURN_SIGNER_DIR")
            .map_or_else(|| gateway_env::turn_signer(&self.namespace), PathBuf::from)
    }

    fn report_accounts(&self) -> PathBuf {
        variable("NESSA_EGRESS_REPORT_ACCOUNTS").map_or_else(
            || gateway_env::egress_report_accounts(&self.namespace),
            PathBuf::from,
        )
    }

    async fn ledger(&self) -> Result<Ledger, RunError> {
        let path = gateway_env::egress_ledger(&self.namespace);
        tokio::task::spawn_blocking(move || -> Result<Ledger, RunError> {
            let directory = path.parent().unwrap_or_else(|| Path::new("."));
            nessa_local_storage::create_directory(directory)
                .map_err(|error| failed("ledger")(&error))?;
            SqlStore::sqlite(&path, SCHEMA, Epoch::FIRST)
                .and_then(Ledger::retrofitted)
                .map_err(|error| failed("ledger")(&error))
        })
        .await
        .map_err(|error| failed("ledger")(&error))?
    }

    fn term(&self) -> Arc<dyn EpochView> {
        let namespace = self.namespace.clone();
        Arc::new(CachedTerm::local(move || {
            gateway_env::read_local_term(&namespace)
        }))
    }
}

fn upstreams() -> Vec<Arc<dyn ModelGateway>> {
    vec![
        Arc::new(AnthropicGateway::new(
            variable("NESSA_EGRESS_ANTHROPIC_URL")
                .unwrap_or_else(|| anthropic::DEFAULT_BASE.into()),
        )),
        Arc::new(OpenaiGateway::new(
            variable("NESSA_EGRESS_OPENAI_URL").unwrap_or_else(|| openai::DEFAULT_BASE.into()),
        )),
    ]
}

pub(super) fn model_account_routes(
    accounts: Arc<dyn ModelAccountStore>,
    secrets: Option<&super::stores::secrets::DeploymentSecrets>,
) -> Option<Arc<ModelAccountRoutes>> {
    let Some(secrets) = secrets else {
        tracing::warn!("no secrets store for model keys; model account methods answer model_account_store_unavailable");
        return None;
    };
    Some(Arc::new(ModelAccountRoutes::new(
        accounts,
        Arc::new(secrets.clone()),
        upstreams(),
    )))
}

pub(super) struct LedgerRoutes {
    pub(super) budgets: Arc<BudgetRoutes>,
    pub(super) usage: Arc<dyn UsageQuery>,
    reports: FileReportAccounts,
    days: Arc<dyn ProviderDays>,
}

const RECONCILE_EVERY: Duration = Duration::from_secs(60 * 60);
const RECONCILE_AT_LEAST_EVERY: Duration = Duration::from_millis(250);

impl LedgerRoutes {
    pub(super) fn reconcile(self, scheduler: &dyn Scheduler, organization: String) {
        let Self { reports, days, .. } = self;
        scheduler.spawn(
            "reconcile_provider_days",
            Box::pin(async move {
                let accounts = Arc::new(reports);
                let providers: Arc<dyn ProviderUsageReport> = Arc::new(ProviderReports {
                    anthropic: Arc::new(AnthropicCostReport::new(
                        variable("NESSA_EGRESS_ANTHROPIC_URL")
                            .unwrap_or_else(|| anthropic::DEFAULT_BASE.into()),
                    )),
                    openai: Arc::new(OpenaiCostReport::new(
                        variable("NESSA_EGRESS_OPENAI_URL")
                            .unwrap_or_else(|| openai::DEFAULT_BASE.into()),
                    )),
                });
                let mut every = RECONCILE_EVERY;
                loop {
                    let (schedule, any) = match accounts.read().await {
                        Ok(Some(file)) => (Some(file.schedule), !file.accounts.is_empty()),
                        Ok(None) => (None, false),
                        Err(error) => {
                            tracing::warn!(%error, "the report accounts file could not be read");
                            nessa_timer::clock::sleep(every).await;
                            continue;
                        }
                    };
                    every = schedule
                        .and_then(|schedule| schedule.every_ms)
                        .map_or(RECONCILE_EVERY, Duration::from_millis)
                        .max(RECONCILE_AT_LEAST_EVERY);
                    if let Some(schedule) = schedule.filter(|_| any) {
                        let now_ms = nessa_timer::clock::wall_now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |elapsed| {
                                u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
                            });
                        let done = Reconciler {
                            organization: organization.clone(),
                            accounts: accounts.clone(),
                            reports: providers.clone(),
                            days: days.clone(),
                            final_after_ms: schedule.final_after_ms.unwrap_or(FINAL_AFTER_MS),
                        }
                        .run(now_ms)
                        .await;
                        if done.failed > 0 {
                            tracing::warn!(?done, "a provider reconciliation run had failures");
                        }
                    }
                    nessa_timer::clock::sleep(every).await;
                }
            }),
        );
    }
}

pub(super) fn ledger_routes(config: &Environment) -> Option<LedgerRoutes> {
    if config.shared_deployment().is_some() {
        return None;
    }
    let place = match Place::of(config) {
        Ok(place) => place,
        Err(error) => {
            tracing::warn!(%error, "no local namespace for the egress ledger; budget and usage methods answer budget_store_unavailable");
            return None;
        }
    };
    let ledger = Arc::new(LedgerOnUse {
        place,
        opened: tokio::sync::Mutex::new(None),
    });
    Some(LedgerRoutes {
        budgets: Arc::new(BudgetRoutes {
            limits: ledger.clone(),
            usage: ledger.clone(),
        }),
        usage: ledger.clone(),
        reports: FileReportAccounts::new(ledger.place.report_accounts()),
        days: ledger,
    })
}

struct LedgerOnUse {
    place: Place,
    opened: tokio::sync::Mutex<Option<Arc<Ledger>>>,
}

impl LedgerOnUse {
    async fn ledger(&self) -> Result<Arc<Ledger>, EgressStoreError> {
        let mut opened = self.opened.lock().await;
        if let Some(ledger) = opened.as_ref() {
            return Ok(Arc::clone(ledger));
        }
        let ledger = Arc::new(
            self.place
                .ledger()
                .await
                .map_err(|error| EgressStoreError::Unavailable(error.to_string()))?,
        );
        *opened = Some(Arc::clone(&ledger));
        Ok(ledger)
    }
}

#[async_trait::async_trait]
impl CostLimitStore for LedgerOnUse {
    async fn list(&self) -> Result<LimitsAt, EgressStoreError> {
        self.ledger().await?.list().await
    }

    async fn put(
        &self,
        request: &str,
        expected: u64,
        limit: &CostLimit,
    ) -> Result<LimitApplied, EgressStoreError> {
        self.ledger().await?.put(request, expected, limit).await
    }

    async fn remove(
        &self,
        request: &str,
        expected: u64,
        scope: &BudgetScope,
        period: LimitPeriod,
        by: &str,
    ) -> Result<LimitApplied, EgressStoreError> {
        self.ledger()
            .await?
            .remove(request, expected, scope, period, by)
            .await
    }

    async fn replayed(
        &self,
        request: &str,
        fingerprint: &str,
    ) -> Result<Option<LimitApplied>, EgressStoreError> {
        self.ledger().await?.replayed(request, fingerprint).await
    }
}

#[async_trait::async_trait]
impl ProviderDays for LedgerOnUse {
    async fn last_day(&self, days: &PayerDays) -> Result<Option<UtcDay>, EgressStoreError> {
        self.ledger().await?.last_day(days).await
    }

    async fn first_day(
        &self,
        days: &PayerDays,
        proposed: UtcDay,
    ) -> Result<UtcDay, EgressStoreError> {
        self.ledger().await?.first_day(days, proposed).await
    }

    async fn record(
        &self,
        days: &PayerDays,
        day: UtcDay,
        provider: CostMicros,
    ) -> Result<DayRecorded, EgressStoreError> {
        self.ledger().await?.record(days, day, provider).await
    }
}

#[async_trait::async_trait]
impl UsageQuery for LedgerOnUse {
    async fn summary(
        &self,
        window: &UsageWindow,
        by: &UsageGrouping,
    ) -> Result<UsageTotals, EgressStoreError> {
        let reports = FileReportAccounts::new(self.place.report_accounts());
        let payers = match reports.read().await {
            Ok(file) => file.map_or_else(Vec::new, |file| file.accounts),
            Err(error) => {
                tracing::warn!(%error, "the report accounts file could not be read");
                Vec::new()
            }
        };
        let window = UsageWindow {
            payers: payers
                .into_iter()
                .map(|account| PayerDays {
                    organization: window.organization.clone(),
                    payer_kind: account.payer_kind,
                    payer_group: account.payer_group,
                    provider: account.access.provider,
                })
                .collect(),
            ..window.clone()
        };
        self.ledger().await?.summary(&window, by).await
    }
}

#[async_trait::async_trait]
impl UsageRead for LedgerOnUse {
    async fn rows(&self, query: &RowQuery) -> Result<RowPage, EgressStoreError> {
        self.ledger().await?.rows(query).await
    }

    async fn accounts(&self) -> Result<AccountsAt, EgressStoreError> {
        self.ledger().await?.accounts().await
    }

    async fn spend(&self) -> Result<AccountsAt, EgressStoreError> {
        self.ledger().await?.spend().await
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
