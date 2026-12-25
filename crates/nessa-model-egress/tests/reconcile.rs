use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Response, StatusCode, Uri};
use axum::routing::get;
use axum::Router;
use nessa_agent_launch::protocol::PayerKind;
use nessa_agent_launch::spec::EgressProvider;
use nessa_model_egress::application::{
    days_due, drift_alerts, first_open, DayRecord, DayRecorded, EgressStore, EgressStoreError,
    Held, PayerDays, ProviderDay, ProviderDays, ProviderKey, ProviderUsageReport, Reconciled,
    Reconciler, ReportAccess, ReportAccount, ReportAccounts, ReportError, UsageGrouping,
    UsageQuery, UsageWindow,
};
use nessa_model_egress::domain::{CostMicros, UtcDay};
use nessa_model_egress::infrastructure::usage_reports::{
    AnthropicCostReport, FakeUsageReport, FileReportAccounts, OpenaiCostReport, ProviderReports,
    ReportSchedule,
};
use nessa_model_egress::infrastructure::{Ledger, SCHEMA};

const DAY_MS: u64 = 86_400_000;
const ORG: &str = "org_acme";

#[derive(Default)]
struct Provider {
    answers: VecDeque<(u16, String)>,
    heard: Vec<(String, HeaderMap)>,
}

type Shared = Arc<Mutex<Provider>>;

async fn report(State(provider): State<Shared>, uri: Uri, headers: HeaderMap) -> Response<Body> {
    let mut provider = provider.lock().unwrap();
    provider
        .heard
        .push((uri.query().unwrap_or("").to_owned(), headers));
    let (status, body) = provider
        .answers
        .pop_front()
        .unwrap_or((500, "no answer left".into()));
    Response::builder()
        .status(StatusCode::from_u16(status).unwrap())
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap()
}

async fn provider(answers: &[(u16, &str)]) -> (String, Shared) {
    let shared: Shared = Arc::new(Mutex::new(Provider {
        answers: answers
            .iter()
            .map(|(status, body)| (*status, (*body).to_owned()))
            .collect(),
        heard: Vec::new(),
    }));
    let router = Router::new()
        .route("/v1/organizations/cost_report", get(report))
        .route("/v1/organization/costs", get(report))
        .with_state(shared.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (base, shared)
}

fn access(provider: EgressProvider, scope: &str) -> ReportAccess {
    ReportAccess {
        provider,
        key: ProviderKey::new("admin-key".into()),
        scope: scope.into(),
    }
}

fn day(text: &str) -> UtcDay {
    UtcDay::parse(text).unwrap()
}

fn cost(micros: i64) -> CostMicros {
    CostMicros::new(micros).unwrap()
}

fn query(heard: &str) -> Vec<(String, String)> {
    reqwest::Url::parse(&format!("http://provider/?{heard}"))
        .unwrap()
        .query_pairs()
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect()
}

#[tokio::test]
async fn spec_recon_003_the_anthropic_report_sums_one_workspace_over_every_page() {
    let (base, heard) = provider(&[
        (
            200,
            r#"{"data":[{"starting_at":"2025-12-06T00:00:00Z","ending_at":"2025-12-07T00:00:00Z","results":[
                {"amount":"123.45","currency":"USD","workspace_id":"wrkspc_nessa","description":null},
                {"amount":"900","currency":"USD","workspace_id":"wrkspc_other"},
                {"amount":"-3.45","currency":"USD","workspace_id":"wrkspc_nessa"},
                {"amount":"7","currency":"USD","workspace_id":null}]}],
              "has_more":true,"next_page":"page_2"}"#,
        ),
        (
            200,
            r#"{"data":[{"starting_at":"2025-12-06T00:00:00Z","ending_at":"2025-12-07T00:00:00Z","results":[
                {"amount":"0.00005","currency":"USD","workspace_id":"wrkspc_nessa"}]}],
              "has_more":false,"next_page":null}"#,
        ),
    ])
    .await;
    let report = AnthropicCostReport::new(base);
    let found = report
        .day(
            &access(EgressProvider::Anthropic, "wrkspc_nessa"),
            day("2025-12-06"),
        )
        .await
        .unwrap();
    assert_eq!(
        found,
        Some(ProviderDay {
            cost: cost(1_200_001)
        })
    );
    let heard = heard.lock().unwrap();
    assert_eq!(heard.heard.len(), 2);
    assert_eq!(
        query(&heard.heard[0].0),
        [
            ("starting_at", "2025-12-06T00:00:00Z"),
            ("ending_at", "2025-12-07T00:00:00Z"),
            ("bucket_width", "1d"),
            ("group_by[]", "workspace_id"),
            ("limit", "1"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
    );
    assert_eq!(
        query(&heard.heard[1].0).last().unwrap(),
        &("page".to_owned(), "page_2".to_owned())
    );
    assert_eq!(heard.heard[0].1["x-api-key"], "admin-key");
    assert!(heard.heard[0].1.contains_key("anthropic-version"));
}

#[tokio::test]
async fn spec_recon_003_the_anthropic_report_reads_the_default_workspace_and_days_not_there_yet() {
    let (base, _) = provider(&[
        (
            200,
            r#"{"data":[{"starting_at":"2025-12-06T00:00:00Z","results":[
                {"amount":"900","currency":"USD","workspace_id":"wrkspc_other"},
                {"amount":"7","currency":"USD","workspace_id":null}]}],"has_more":false,"next_page":null}"#,
        ),
        (200, r#"{"data":[],"has_more":false,"next_page":null}"#),
        (
            200,
            r#"{"data":[{"starting_at":"2025-12-06T00:00:00Z","results":[]}],"has_more":false,"next_page":null}"#,
        ),
    ])
    .await;
    let report = AnthropicCostReport::new(base);
    let default = access(EgressProvider::Anthropic, "");
    assert_eq!(
        report.day(&default, day("2025-12-06")).await.unwrap(),
        Some(ProviderDay { cost: cost(70_000) })
    );
    assert_eq!(report.day(&default, day("2025-12-06")).await.unwrap(), None);
    assert_eq!(
        report.day(&default, day("2025-12-06")).await.unwrap(),
        Some(ProviderDay {
            cost: CostMicros::ZERO
        })
    );
}

type Case = (u16, &'static str, fn(&ReportError) -> bool);

#[tokio::test]
async fn spec_recon_003_a_report_that_is_refused_down_or_malformed_is_an_error() {
    let cases: [Case; 9] = [
        (401, "{}", |error| *error == ReportError::Refused(401)),
        (404, "{}", |error| *error == ReportError::Refused(404)),
        (429, "{}", |error| {
            matches!(error, ReportError::Unavailable(_))
        }),
        (503, "{}", |error| {
            matches!(error, ReportError::Unavailable(_))
        }),
        (200, "not json", |error| {
            matches!(error, ReportError::Malformed(_))
        }),
        (
            200,
            r#"{"data":[{"starting_at":"2025-12-05T00:00:00Z","results":[]}],"has_more":false,"next_page":null}"#,
            |error| matches!(error, ReportError::Malformed(_)),
        ),
        (
            200,
            r#"{"data":[{"starting_at":"2025-12-06T00:00:00Z","results":[{"amount":"1","currency":"EUR","workspace_id":null}]}],"has_more":false,"next_page":null}"#,
            |error| matches!(error, ReportError::Malformed(_)),
        ),
        (
            200,
            r#"{"data":[{"starting_at":"2025-12-06T00:00:00Z","results":[{"amount":"--1","currency":"USD","workspace_id":null}]}],"has_more":false,"next_page":null}"#,
            |error| matches!(error, ReportError::Malformed(_)),
        ),
        (
            200,
            r#"{"data":[],"has_more":true,"next_page":null}"#,
            |error| matches!(error, ReportError::Malformed(_)),
        ),
    ];
    for (status, body, expected) in cases {
        let (base, _) = provider(&[(status, body)]).await;
        let error = AnthropicCostReport::new(base)
            .day(&access(EgressProvider::Anthropic, ""), day("2025-12-06"))
            .await
            .unwrap_err();
        assert!(expected(&error), "{status} {body}: {error:?}");
    }
    let unreachable = AnthropicCostReport::new("http://127.0.0.1:9")
        .day(&access(EgressProvider::Anthropic, ""), day("2025-12-06"))
        .await
        .unwrap_err();
    assert!(matches!(unreachable, ReportError::Unavailable(_)));
    let (base, _) = provider(&[(
        200,
        r#"{"data":[{"starting_at":"2025-12-06T00:00:00Z","results":[]}],"has_more":true,"next_page":"again"}"#,
    ); 40])
    .await;
    let endless = AnthropicCostReport::new(base)
        .day(&access(EgressProvider::Anthropic, ""), day("2025-12-06"))
        .await
        .unwrap_err();
    assert!(matches!(endless, ReportError::Malformed(_)));
}

#[tokio::test]
async fn spec_recon_003_the_openai_report_sums_a_project_in_dollars() {
    let start = day("2025-12-06").start_ms() / 1000;
    let body = format!(
        r#"{{"object":"page","data":[{{"object":"bucket","start_time":{start},"end_time":{},"results":[
            {{"object":"organization.costs.result","amount":{{"value":0.06,"currency":"usd"}},"project_id":"proj_nessa"}},
            {{"amount":{{"value":2.0000000000000000001,"currency":"usd"}}}},
            {{"amount":{{"value":6e-8,"currency":"USD"}}}},
            {{"amount":{{"value":-0.5,"currency":"usd"}}}}]}}],"has_more":false,"next_page":null}}"#,
        start + 86_400
    );
    let (base, heard) = provider(&[
        (200, &body),
        (200, r#"{"data":[],"has_more":false,"next_page":null}"#),
        (200, r#"{"data":[],"has_more":false,"next_page":null}"#),
    ])
    .await;
    let report = OpenaiCostReport::new(format!("{base}/v1"));
    let project = access(EgressProvider::Openai, "proj_nessa");
    assert_eq!(
        report.day(&project, day("2025-12-06")).await.unwrap(),
        Some(ProviderDay {
            cost: cost(1_560_002)
        })
    );
    assert_eq!(report.day(&project, day("2025-12-06")).await.unwrap(), None);
    report
        .day(&access(EgressProvider::Openai, ""), day("2025-12-06"))
        .await
        .unwrap();
    let heard = heard.lock().unwrap();
    assert_eq!(
        query(&heard.heard[0].0),
        [
            ("start_time", start.to_string()),
            ("end_time", (start + 86_400).to_string()),
            ("bucket_width", "1d".to_owned()),
            ("limit", "1".to_owned()),
            ("project_ids", "proj_nessa".to_owned()),
        ]
        .map(|(name, value)| (name.to_owned(), value))
    );
    assert_eq!(heard.heard[0].1["authorization"], "Bearer admin-key");
    assert!(!heard.heard[2].0.contains("project_ids"));
}

#[tokio::test]
async fn reports_are_asked_of_the_account_s_provider() {
    let anthropic = Arc::new(FakeUsageReport::default());
    let openai = Arc::new(FakeUsageReport::default());
    let both = ProviderReports {
        anthropic: anthropic.clone(),
        openai: openai.clone(),
    };
    both.day(&access(EgressProvider::Openai, "p"), day("2025-12-06"))
        .await
        .unwrap();
    assert!(anthropic.asked().is_empty());
    assert_eq!(openai.asked().len(), 1);
}

#[test]
fn spec_recon_002_the_days_due_follow_the_last_written_day_up_to_the_last_final_day() {
    let today = day("2025-12-10");
    let noon = today.start_ms() + DAY_MS / 2;
    let texts = |days: Vec<UtcDay>| days.iter().map(UtcDay::to_string).collect::<Vec<_>>();
    let next = day("2025-12-07");
    assert_eq!(
        texts(days_due(next, noon, 0)),
        ["2025-12-07", "2025-12-08", "2025-12-09"]
    );
    assert_eq!(texts(days_due(next, noon, 2 * DAY_MS)), ["2025-12-07"]);
    assert_eq!(
        texts(days_due(
            next,
            today.start_ms() + 2 * DAY_MS - 1,
            2 * DAY_MS
        )),
        ["2025-12-07", "2025-12-08"]
    );
    assert_eq!(texts(days_due(today, noon, 0)), [""; 0]);
    assert_eq!(texts(days_due(day("2026-01-10"), noon, 0)), [""; 0]);
    assert_eq!(first_open(noon, 0), today);
    assert_eq!(first_open(noon, 2 * DAY_MS), day("2025-12-08"));
    let behind = days_due(day("2025-01-02"), noon, 0);
    assert_eq!(behind.len(), 31);
    assert_eq!(behind[0].to_string(), "2025-01-02");
    assert_eq!(behind[30].to_string(), "2025-02-01");
    for final_after in [0, 1, DAY_MS - 1, DAY_MS, 3 * DAY_MS] {
        for at in [today.start_ms(), noon, today.end_ms() - 1] {
            for due in days_due(day("2025-12-01"), at, final_after) {
                assert!(due.end_ms() + final_after <= at, "{due} {at} {final_after}");
            }
        }
    }
    assert_eq!(first_open(0, 2 * DAY_MS), UtcDay::containing(0));
}

#[test]
fn spec_recon_004_drift_alerts_over_one_percent_or_one_dollar_whichever_is_more() {
    let record = |provider: i64, ledger: i64| DayRecord {
        provider: cost(provider),
        ledger: cost(ledger),
        unattributed: cost((provider - ledger).max(0)),
    };
    assert!(!drift_alerts(&record(1_000_000, 0)));
    assert!(drift_alerts(&record(1_000_001, 0)));
    assert!(drift_alerts(&record(0, 1_000_001)));
    assert!(!drift_alerts(&record(500_000_000, 495_000_000)));
    assert!(drift_alerts(&record(500_000_000, 494_999_999)));
    assert!(drift_alerts(&record(500_000_000, 505_000_001)));
}

struct Accounts(Vec<(PayerKind, &'static str, EgressProvider, &'static str)>);

#[async_trait::async_trait]
impl ReportAccounts for Accounts {
    async fn accounts(&self) -> Result<Vec<ReportAccount>, EgressStoreError> {
        Ok(self
            .0
            .iter()
            .map(|(kind, group, provider, scope)| ReportAccount {
                payer_kind: *kind,
                payer_group: (*group).to_owned(),
                access: access(*provider, scope),
            })
            .collect())
    }
}

struct NoAccounts;

#[async_trait::async_trait]
impl ReportAccounts for NoAccounts {
    async fn accounts(&self) -> Result<Vec<ReportAccount>, EgressStoreError> {
        Err(EgressStoreError::Unavailable("down".into()))
    }
}

fn ledger(directory: &tempfile::TempDir) -> Ledger {
    let path = directory.path().join("egress").join("ledger.sqlite");
    nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
    Ledger::over(
        nessa_data::SqlStore::sqlite(&path, SCHEMA, nessa_deployment_core::Epoch::FIRST).unwrap(),
    )
}

fn red(provider: EgressProvider) -> PayerDays {
    PayerDays {
        organization: ORG.into(),
        payer_kind: PayerKind::Team,
        payer_group: "grp_red".into(),
        provider,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_recon_002_a_run_writes_each_final_day_in_order_and_stops_where_a_report_is_missing() {
    let directory = tempfile::tempdir().unwrap();
    let ledger = ledger(&directory);
    let today = day("2025-12-10");
    let now = today.start_ms() + DAY_MS / 2;
    ledger.set_store_clock(Some(now));
    assert!(matches!(
        ledger.hold(60_000).await.unwrap(),
        Held::Holding { .. }
    ));
    let reports = Arc::new(FakeUsageReport::default());
    let reconciler = Reconciler {
        organization: ORG.into(),
        accounts: Arc::new(Accounts(vec![
            (
                PayerKind::Team,
                "grp_red",
                EgressProvider::Anthropic,
                "wrkspc",
            ),
            (PayerKind::Team, "grp_red", EgressProvider::Openai, "proj"),
        ])),
        reports: reports.clone(),
        days: Arc::new(ledger.clone()),
        final_after_ms: DAY_MS,
    };
    ledger
        .record(&red(EgressProvider::Anthropic), day("2025-12-05"), cost(0))
        .await
        .unwrap();
    ledger
        .record(&red(EgressProvider::Openai), day("2025-12-05"), cost(0))
        .await
        .unwrap();
    reports.set(
        EgressProvider::Anthropic,
        "wrkspc",
        day("2025-12-06"),
        Ok(cost(4)),
    );
    reports.set(
        EgressProvider::Anthropic,
        "wrkspc",
        day("2025-12-08"),
        Ok(cost(100)),
    );
    reports.set(
        EgressProvider::Openai,
        "proj",
        day("2025-12-06"),
        Ok(cost(2)),
    );
    reports.set(
        EgressProvider::Openai,
        "proj",
        day("2025-12-07"),
        Err(ReportError::Refused(401)),
    );
    assert_eq!(
        reconciler.run(now).await,
        Reconciled {
            written: 2,
            waiting: 1,
            failed: 1
        }
    );
    assert_eq!(
        reports.asked(),
        [
            (EgressProvider::Anthropic, "wrkspc", "2025-12-06"),
            (EgressProvider::Anthropic, "wrkspc", "2025-12-07"),
            (EgressProvider::Openai, "proj", "2025-12-06"),
            (EgressProvider::Openai, "proj", "2025-12-07"),
        ]
        .map(|(provider, scope, at)| (provider, scope.to_owned(), day(at)))
    );
    assert_eq!(
        ledger
            .last_day(&red(EgressProvider::Anthropic))
            .await
            .unwrap(),
        Some(day("2025-12-06"))
    );
    reports.set(
        EgressProvider::Anthropic,
        "wrkspc",
        day("2025-12-07"),
        Ok(cost(1)),
    );
    reports.set(
        EgressProvider::Openai,
        "proj",
        day("2025-12-07"),
        Ok(cost(0)),
    );
    assert_eq!(
        reconciler.run(now).await,
        Reconciled {
            written: 3,
            waiting: 1,
            failed: 0
        }
    );
    assert_eq!(
        ledger
            .last_day(&red(EgressProvider::Anthropic))
            .await
            .unwrap(),
        Some(day("2025-12-08"))
    );
    assert_eq!(
        reconciler.run(now).await,
        Reconciled {
            written: 0,
            waiting: 1,
            failed: 0
        }
    );
    let whole = ledger
        .summary(
            &UsageWindow {
                organization: ORG.into(),
                from_ms: day("2025-12-01").start_ms(),
                to_ms: today.end_ms(),
                payers: vec![red(EgressProvider::Anthropic), red(EgressProvider::Openai)],
            },
            &UsageGrouping::Organization,
        )
        .await
        .unwrap();
    assert_eq!(whole.unattributed, cost(107));
    assert_eq!(whole.reconciled_through, Some(day("2025-12-07")));
    let unread = Reconciler {
        accounts: Arc::new(NoAccounts),
        ..reconciler
    };
    assert_eq!(
        unread.run(now).await,
        Reconciled {
            written: 0,
            waiting: 0,
            failed: 1
        }
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_recon_002_a_new_account_keeps_its_first_day_until_it_is_written() {
    let directory = tempfile::tempdir().unwrap();
    let ledger = ledger(&directory);
    let now = day("2025-12-10").start_ms() + DAY_MS / 2;
    ledger.set_store_clock(Some(now));
    assert!(matches!(
        ledger.hold(60_000).await.unwrap(),
        Held::Holding { .. }
    ));
    let reports = Arc::new(FakeUsageReport::default());
    let reconciler = Reconciler {
        organization: ORG.into(),
        accounts: Arc::new(Accounts(vec![(
            PayerKind::Team,
            "grp_red",
            EgressProvider::Anthropic,
            "wrkspc",
        )])),
        reports: reports.clone(),
        days: Arc::new(ledger.clone()),
        final_after_ms: DAY_MS,
    };
    let waiting = Reconciled {
        written: 0,
        waiting: 1,
        failed: 0,
    };
    assert_eq!(reconciler.run(now).await, waiting);
    let later = now + 2 * DAY_MS;
    ledger.set_store_clock(Some(later));
    assert_eq!(reconciler.run(later).await, waiting);
    let first = (
        EgressProvider::Anthropic,
        "wrkspc".to_owned(),
        day("2025-12-08"),
    );
    assert_eq!(reports.asked(), [first.clone(), first]);
    let red = red(EgressProvider::Anthropic);
    assert_eq!(
        ledger
            .record(&red, day("2025-12-09"), cost(1))
            .await
            .unwrap(),
        DayRecorded::Ahead
    );
    for at in ["2025-12-08", "2025-12-09", "2025-12-10"] {
        reports.set(EgressProvider::Anthropic, "wrkspc", day(at), Ok(cost(2)));
    }
    assert_eq!(
        reconciler.run(later).await,
        Reconciled {
            written: 3,
            waiting: 0,
            failed: 0
        }
    );
    assert_eq!(
        ledger.last_day(&red).await.unwrap(),
        Some(day("2025-12-10"))
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_recon_001_a_ledger_made_before_provider_days_gets_them_when_opened() {
    const BEFORE: nessa_data::SqlSchema = nessa_data::SqlSchema {
        name: SCHEMA.name,
        sqlite: concat!(
            "PRAGMA user_version = 1;\n",
            include_str!("../src/infrastructure/ledger.sql")
        ),
        postgres: "",
        steps: &[],
    };
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("egress").join("ledger.sqlite");
    nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
    let old = Ledger::over(
        nessa_data::SqlStore::sqlite(&path, BEFORE, nessa_deployment_core::Epoch::FIRST).unwrap(),
    );
    let red = red(EgressProvider::Anthropic);
    assert!(old.last_day(&red).await.is_err());
    drop(old);
    let open = || {
        Ledger::retrofitted(
            nessa_data::SqlStore::sqlite(&path, SCHEMA, nessa_deployment_core::Epoch::FIRST)
                .unwrap(),
        )
        .unwrap()
    };
    let ledger = open();
    ledger.set_store_clock(Some(day("2025-12-10").start_ms()));
    assert!(matches!(
        ledger.hold(60_000).await.unwrap(),
        Held::Holding { .. }
    ));
    assert_eq!(ledger.last_day(&red).await.unwrap(), None);
    assert!(matches!(
        ledger
            .record(&red, day("2025-12-08"), cost(3))
            .await
            .unwrap(),
        DayRecorded::Written(_)
    ));
    drop(ledger);
    assert_eq!(
        open().last_day(&red).await.unwrap(),
        Some(day("2025-12-08"))
    );
}

#[tokio::test]
async fn spec_recon_005_the_report_accounts_file_names_payers_and_the_schedule() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("report-accounts.json");
    let accounts = FileReportAccounts::new(path.clone());
    assert!(accounts.read().await.unwrap().is_none());
    assert!(accounts.accounts().await.unwrap().is_empty());
    std::fs::write(
        &path,
        r#"{"finalAfterMs":0,"accounts":[
            {"payerKind":"team","payerGroup":"grp_red","provider":"anthropic","adminKey":"sk-admin","scope":"wrkspc"},
            {"payerKind":"organization","payerGroup":"grp_root","provider":"openai","adminKey":"sk-admin-2"}]}"#,
    )
    .unwrap();
    let file = accounts.read().await.unwrap().unwrap();
    assert_eq!(
        file.schedule,
        ReportSchedule {
            final_after_ms: Some(0),
            every_ms: None
        }
    );
    assert_eq!(file.accounts.len(), 2);
    assert_eq!(file.accounts[0].payer_kind, PayerKind::Team);
    assert_eq!(file.accounts[0].access.scope, "wrkspc");
    assert_eq!(file.accounts[0].access.key.expose(), "sk-admin");
    assert_eq!(file.accounts[1].payer_kind, PayerKind::Organization);
    assert_eq!(file.accounts[1].access.provider, EgressProvider::Openai);
    assert_eq!(file.accounts[1].access.scope, "");
    assert!(!format!("{:?}", file.accounts[0]).contains("sk-admin"));
    for bad in [
        "not json",
        r#"{"accounts":[{"payerKind":"team","payerGroup":"","provider":"anthropic","adminKey":"k"}]}"#,
        r#"{"accounts":[{"payerKind":"team","payerGroup":"g","provider":"anthropic","adminKey":""}]}"#,
        r#"{"accounts":[{"payerKind":"person","payerGroup":"g","provider":"anthropic","adminKey":"k"}]}"#,
        r#"{"accounts":[],"extra":1}"#,
        r#"{"finalAfterMs":-1,"accounts":[]}"#,
        r#"{"accounts":[
            {"payerKind":"team","payerGroup":"g","provider":"anthropic","adminKey":"k","scope":"a"},
            {"payerKind":"team","payerGroup":"g","provider":"anthropic","adminKey":"k","scope":"b"}]}"#,
        r#"{"accounts":[
            {"payerKind":"team","payerGroup":"g","provider":"openai","adminKey":"k"},
            {"payerKind":"team","payerGroup":"h","provider":"openai","adminKey":"k"}]}"#,
        r#"{"accounts":[
            {"payerKind":"team","payerGroup":"g","provider":"openai","adminKey":"k","scope":"proj"},
            {"payerKind":"team","payerGroup":"h","provider":"openai","adminKey":"k"}]}"#,
        r#"{"accounts":[
            {"payerKind":"team","payerGroup":"g","provider":"anthropic","adminKey":"k","scope":"wrkspc"},
            {"payerKind":"team","payerGroup":"h","provider":"anthropic","adminKey":"other","scope":"wrkspc"}]}"#,
    ] {
        std::fs::write(&path, bad).unwrap();
        assert!(
            matches!(accounts.read().await, Err(EgressStoreError::Corrupt(_))),
            "{bad}"
        );
    }
}
