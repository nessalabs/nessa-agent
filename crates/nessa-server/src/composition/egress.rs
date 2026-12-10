use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use super::stores::secrets::{ReadSandboxSecrets, StoredModelKeys, StoredTurnTokenCheck};
use nessa_deployment::application::Scheduler;
use nessa_deployment::DeploymentId;
use nessa_deployment::Epoch;
use nessa_gateway::cli::entrypoint::EGRESS_HELP;
use nessa_gateway::conversation::application::model_accounts::ModelAccountStore;
use nessa_gateway::env::{self as gateway_env, Environment};
use nessa_gateway::product::{BudgetRoutes, ModelAccountRoutes};
use nessa_model_egress::application::local_workload;
use nessa_model_egress::application::reconcile::FINAL_AFTER_MS;
use nessa_model_egress::application::{
    AccountsAt, CostLimitStore, DayRecorded, EgressStoreError, LimitApplied, PayerDays,
    ProviderDays, ProviderUsageReport, Reconciler, RowPage, RowQuery, UsageGrouping, UsageQuery,
    UsageRead, UsageTotals, UsageWindow,
};
use nessa_model_egress::application::{
    BudgetRefusal, BudgetRefusalWatch, NoRefusalWatch, TurnRevocations,
};
use nessa_model_egress::application::{
    Egress, EgressParts, EgressStore, EpochView, Held, ModelGateway, ModelKeys, TokenVerifier,
};
use nessa_model_egress::domain::{
    BudgetScope, CostLimit, CostMicros, LimitPeriod, LimitsAt, PriceTable, RunRef, UtcDay,
};
use nessa_model_egress::infrastructure::anthropic::{self, AnthropicGateway};
use nessa_model_egress::infrastructure::openai::{self, OpenaiGateway};
use nessa_model_egress::infrastructure::price_book;
use nessa_model_egress::infrastructure::route_term::CachedTerm;
use nessa_model_egress::infrastructure::usage_reports::{
    AnthropicCostReport, FileReportAccounts, OpenaiCostReport, ProviderReports,
};
use nessa_model_egress::infrastructure::workload_tls::{
    IssueServer, ServerCertificate, WorkloadListener,
};
use nessa_model_egress::infrastructure::{http, Ledger, SCHEMA};
use nessa_model_egress::LOCAL_DEPLOYMENT;
use nessa_sandbox::application::SandboxSecrets;
use nessa_sandbox::infrastructure::issue_egress_server;
use nessa_sql::SqlStore;
use tokio::net::TcpListener;

use crate::core::RunError;

const HOLD_TTL_MS: u64 = 10_000;
const RENEW_EVERY: Duration = Duration::from_secs(3);
const BUSY_RETRY: Duration = Duration::from_secs(1);
const DRAIN_WITHIN: Duration = Duration::from_secs(30);
const GRACE: Duration = Duration::from_secs(90);
const SERVER_CERTIFICATE_TTL: Duration = Duration::from_secs(24 * 60 * 60);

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
    let certificate_ttl = server_certificate_ttl(variable("NESSA_EGRESS_CERTIFICATE_TTL_SECS"))?;
    let config = Environment::from_system()?;
    let place = Place::of(&config)?;
    let ledger = place.ledger().await?;
    let store: Arc<dyn EgressStore> = Arc::new(ledger);
    let (check, keys, sandboxes) = secrets(config).await?;
    let workloads = match variable("NESSA_EGRESS_WORKLOAD_LISTEN") {
        Some(address) => Some((
            workload_listener(&place, sandboxes, certificate_ttl)?,
            address,
        )),
        None => None,
    };
    take_hold(store.as_ref()).await?;
    let renewing = tokio::spawn(keep_hold(Arc::clone(&store)));
    let listener = TcpListener::bind(&listen)
        .await
        .map_err(|error| RunError::Agent(format!("{listen}: cannot listen: {error}")))?;
    let held = Serving {
        place: &place,
        listener,
        workloads,
        refusals: Arc::new(NoRefusalWatch),
    };
    serve_holding(held, prices, store, check, keys, renewing, stopped()).await
}

struct Serving<'a> {
    place: &'a Place,
    listener: TcpListener,
    workloads: Option<(WorkloadListener, String)>,
    refusals: Arc<dyn BudgetRefusalWatch>,
}

#[cfg(unix)]
pub(super) struct LocalEgress {
    pub(super) base_url: String,
}

#[cfg(unix)]
pub(super) fn serve_local(
    config: &Environment,
    scheduler: &dyn Scheduler,
    refusals: Arc<dyn BudgetRefusalWatch>,
) -> Result<Option<LocalEgress>, RunError> {
    if config.shared_deployment().is_some() {
        return Ok(None);
    }
    let place = Place::of(config)?;
    let listener = place.bind_local()?;
    let address = listener.local_addr()?;
    let config = config.clone();
    scheduler.spawn(
        "serve_local_egress",
        Box::pin(async move {
            if let Err(error) = serve_in_process(config, place, listener, refusals).await {
                tracing::error!(%error, "the local model egress stopped; team chats cannot reach their models until the gateway restarts");
            }
        }),
    );
    Ok(Some(LocalEgress {
        base_url: format!("http://{address}"),
    }))
}

#[cfg(unix)]
async fn serve_in_process(
    config: Environment,
    place: Place,
    listener: std::net::TcpListener,
    refusals: Arc<dyn BudgetRefusalWatch>,
) -> Result<(), RunError> {
    let prices = Arc::new(prices()?);
    let ledger = place.ledger().await?;
    let store: Arc<dyn EgressStore> = Arc::new(ledger);
    let (check, keys, _) = secrets(config).await?;
    take_hold(store.as_ref()).await?;
    let renewing = tokio::spawn(keep_hold(Arc::clone(&store)));
    listener.set_nonblocking(true)?;
    let held = Serving {
        place: &place,
        listener: TcpListener::from_std(listener)?,
        workloads: None,
        refusals,
    };
    serve_holding(
        held,
        prices,
        store,
        check,
        keys,
        renewing,
        std::future::pending(),
    )
    .await
}

fn server_certificate_ttl(setting: Option<String>) -> Result<Duration, RunError> {
    let Some(text) = setting else {
        return Ok(SERVER_CERTIFICATE_TTL);
    };
    match text.trim().parse::<u64>() {
        Ok(seconds) if (60..=7 * 24 * 60 * 60).contains(&seconds) => {
            Ok(Duration::from_secs(seconds))
        }
        _ => Err(RunError::Agent(
            "nessa egress serve: NESSA_EGRESS_CERTIFICATE_TTL_SECS must be between 60 and 604800"
                .into(),
        )),
    }
}

fn workload_listener(
    place: &Place,
    sandboxes: Arc<dyn SandboxSecrets>,
    ttl: Duration,
) -> Result<WorkloadListener, RunError> {
    let deployment =
        DeploymentId::new(place.deployment_name()).map_err(|error| failed("deployment")(&error))?;
    let first = issue_egress_server(sandboxes.as_ref(), &deployment, ttl)
        .map_err(|error| failed("egress certificate")(&format!("{error:?}")))?;
    let root = first.workload_root_pem.clone();
    let issue: IssueServer = Arc::new(move || {
        issue_egress_server(sandboxes.as_ref(), &deployment, ttl)
            .map(|issued| ServerCertificate {
                chain_pem: issued.certificate.chain_pem,
                key_pem: issued.certificate.key_pem,
                not_after_ms: issued.certificate.not_after_ms,
            })
            .map_err(|error| std::io::Error::other(format!("{error:?}")))
    });
    WorkloadListener::new(issue, &root, &place.deployment_name())
        .map_err(|error| failed("workload listener")(&error))
}

async fn serve_holding(
    held: Serving<'_>,
    prices: Arc<PriceTable>,
    store: Arc<dyn EgressStore>,
    check: StoredTurnTokenCheck,
    keys: Arc<dyn ModelKeys>,
    mut renewing: tokio::task::JoinHandle<RunError>,
    stop: impl std::future::Future<Output = ()> + Send + 'static,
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
    let Serving {
        place,
        listener,
        workloads,
        refusals,
    } = held;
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
        refusals,
    }));
    let work = egress.work();
    let address = listener.local_addr()?;
    if !address.ip().is_loopback() {
        return Err(RunError::Agent(format!(
            "nessa egress serve: {address} is not a loopback address; NESSA_EGRESS_LISTEN takes every caller as the local workload, and sandboxes reach the egress on NESSA_EGRESS_WORKLOAD_LISTEN"
        )));
    }
    let _ = writeln!(std::io::stderr(), "Model egress listening on {address}");
    let (stop_sender, stopping) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        stop.await;
        let _ = stop_sender.send(true);
    });
    let stopping_workloads = stopping.clone();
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
    let workloads = match workloads {
        Some((listening, address)) => {
            let bound = TcpListener::bind(&address)
                .await
                .map_err(|error| RunError::Agent(format!("{address}: cannot listen: {error}")))?;
            let _ = writeln!(
                std::io::stderr(),
                "Model egress listening for sandbox workloads on {}",
                bound.local_addr()?
            );
            let mut stopping = stopping_workloads;
            let shutdown = async move {
                let _ = stopping.wait_for(|stop| *stop).await;
            };
            let egress = Arc::clone(&egress);
            Some(tokio::spawn(async move {
                listening.serve(bound, egress, shutdown).await
            }))
        }
        None => None,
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
    if let Some(workloads) = workloads {
        workloads.abort();
    }
    ended
}

type Secrets = (
    StoredTurnTokenCheck,
    Arc<dyn ModelKeys>,
    Arc<dyn SandboxSecrets>,
);

async fn secrets(config: Environment) -> Result<Secrets, RunError> {
    let reader = tokio::task::spawn_blocking(move || super::stores::secrets::reader(&config))
        .await
        .map_err(|error| failed("deployment secrets")(&error))??;
    Ok((
        StoredTurnTokenCheck::new(reader.clone()),
        Arc::new(StoredModelKeys(reader.clone())),
        Arc::new(ReadSandboxSecrets(reader)),
    ))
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
            Err(error) if nessa_timer::clock::now() - renewed >= ttl => {
                return failed("ledger hold")(&error)
            }
            Err(error) => tracing::warn!(%error, "the egress could not renew its ledger hold"),
        }
    }
}

fn prices() -> Result<PriceTable, RunError> {
    let Some(path) = variable("NESSA_EGRESS_PRICE_BOOK") else {
        use nessa_catalog::application::CatalogInputs;
        let members = nessa_catalog::infrastructure::CompiledBaseline::load()
            .map_err(|error| failed("catalog")(&error))?
            .members(None)
            .map_err(|error| failed("catalog")(&error))?;
        return Ok(members.prices().table().as_ref().clone());
    };
    let text = std::fs::read_to_string(&path).map_err(|error| failed(&path)(&error))?;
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
        local_workload(LOCAL_DEPLOYMENT)
    }

    #[cfg(unix)]
    fn bind_local(&self) -> Result<std::net::TcpListener, RunError> {
        let record = gateway_env::egress_listen(&self.namespace);
        let kept = std::fs::read_to_string(&record)
            .ok()
            .and_then(|text| text.trim().parse::<std::net::SocketAddr>().ok())
            .filter(|address| address.ip().is_loopback());
        if let Some(listener) = kept.and_then(|address| std::net::TcpListener::bind(address).ok()) {
            return Ok(listener);
        }
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
        let address = listener.local_addr()?;
        let directory = record.parent().unwrap_or_else(|| Path::new("."));
        nessa_local_storage::create_directory(directory)
            .map_err(|error| failed("egress address")(&error))?;
        std::fs::write(&record, address.to_string())?;
        Ok(listener)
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
    pub(super) revocations: Arc<dyn TurnRevocations>,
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
        days: ledger.clone(),
        revocations: ledger,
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
impl TurnRevocations for LedgerOnUse {
    async fn revoke(&self, run: &RunRef) -> Result<(), EgressStoreError> {
        self.ledger().await?.revoke(run).await
    }

    async fn refusal(
        &self,
        store: &nessa_deployment::StoreIncarnation,
        conversation: &str,
        turn: &str,
    ) -> Result<Option<BudgetRefusal>, EgressStoreError> {
        self.ledger()
            .await?
            .refusal(store, conversation, turn)
            .await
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_egress_certificate_lasts_a_day_unless_a_setting_names_another_length() {
        assert_eq!(
            server_certificate_ttl(None).unwrap(),
            SERVER_CERTIFICATE_TTL
        );
        assert_eq!(
            server_certificate_ttl(Some("90".into())).unwrap(),
            Duration::from_secs(90)
        );
        for refused in ["0", "59", "604801", "a day"] {
            assert!(
                server_certificate_ttl(Some(refused.into())).is_err(),
                "{refused}"
            );
        }
    }
}
