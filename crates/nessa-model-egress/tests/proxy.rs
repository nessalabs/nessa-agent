use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use futures_util::StreamExt;
use nessa_agent_launch::protocol::{TurnPrices, TurnTokenClaims};
use nessa_agent_launch::spec::EgressProvider;
use nessa_model_egress::application::contract_tests::prices::{FixedPrices, PRICES_DIGEST};
use nessa_model_egress::application::contract_tests::run;
use nessa_model_egress::application::contract_tests::token::{
    cached, claims, TestSigner, DEPLOYMENT, PEER,
};
use nessa_model_egress::application::{
    Answer, CostLimitStore, Egress, EgressParts, EgressStoreError, Incoming, ModelKeys,
    ProviderKey, RowQuery, TokenMint, TokenVerifier, TurnRevocations, TurnTokenMint, UsageRead,
};
use nessa_model_egress::domain::price::ModelPrice;
use nessa_model_egress::domain::{
    BudgetScope, CacheTtl, CostMicros, LedgerOutcome, LedgerRow, LimitActor, LimitPeriod,
    PriceTable,
};
use nessa_model_egress::infrastructure::fake::{plain_usage, FakeAnswer, FakeGateway};
use nessa_model_egress::infrastructure::route_term::{CachedTerm, TermRead};
use nessa_model_egress::infrastructure::{Ledger, SCHEMA};

fn sqlite_ledger(path: &std::path::Path) -> Ledger {
    nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
    Ledger::over(
        nessa_data::SqlStore::sqlite(path, SCHEMA, nessa_deployment_core::Epoch::FIRST).unwrap(),
    )
}

struct Keys(Option<&'static str>);

#[async_trait]
impl ModelKeys for Keys {
    async fn key(
        &self,
        _: &str,
        _: &str,
        _: EgressProvider,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        Ok(self.0.map(|key| ProviderKey::new(key.to_owned())))
    }
}

#[derive(Default)]
struct Told(
    std::sync::Mutex<
        Vec<(
            String,
            String,
            nessa_model_egress::application::BudgetRefusal,
        )>,
    >,
);

#[async_trait::async_trait]
impl nessa_model_egress::application::BudgetRefusalWatch for Told {
    async fn refused(
        &self,
        conversation: &str,
        turn: &str,
        refusal: &nessa_model_egress::application::BudgetRefusal,
    ) {
        self.0
            .lock()
            .unwrap()
            .push((conversation.to_owned(), turn.to_owned(), refusal.clone()));
    }
}

struct Harness {
    told: Arc<Told>,
    egress: std::sync::Arc<Egress>,
    mint: TokenMint,
    ledger: Ledger,
    anthropic: Arc<FakeGateway>,
    _directory: tempfile::TempDir,
}

fn price() -> ModelPrice {
    ModelPrice {
        input: 3_000_000,
        cache_read: 300_000,
        cache_write: BTreeMap::from([(CacheTtl::M5, 3_750_000), (CacheTtl::H1, 6_000_000)]),
        output: 15_000_000,
        server_tool_use: 10_000_000_000,
        max_output_tokens: 1_000,
        max_server_tool_uses: 0,
        max_input_tokens: 1_000_000,
        long_context: None,
    }
}

fn harness(key: Option<&'static str>) -> Harness {
    let directory = tempfile::tempdir().unwrap();
    let ledger = sqlite_ledger(&directory.path().join("egress").join("ledger.sqlite"));
    let signer = TestSigner::generate();
    let check = signer.check();
    let read: TermRead = Arc::new(|| Box::pin(async { Ok(Some(cached(1, 2))) }));
    let anthropic = Arc::new(FakeGateway::new(EgressProvider::Anthropic));
    let told = Arc::new(Told::default());
    let egress = Arc::new(Egress::new(EgressParts {
        refusals: told.clone(),
        deployment: DEPLOYMENT.into(),
        term: Arc::new(CachedTerm::new(read, Duration::ZERO, None)),
        verifier: Arc::new(TokenVerifier::new(Arc::new(check), DEPLOYMENT)),
        store: Arc::new(ledger.clone()),
        keys: Arc::new(Keys(key)),
        gateways: vec![
            anthropic.clone(),
            Arc::new(FakeGateway::new(EgressProvider::Openai)),
        ],
        prices: Arc::new(FixedPrices::with(PriceTable::single(
            "p1",
            EgressProvider::Anthropic,
            "m",
            price(),
        ))),
    }));
    let held = ledger.clone();
    tokio::task::block_in_place(|| {
        tokio::runtime::Handle::current().block_on(async {
            use nessa_model_egress::application::EgressStore;
            held.hold(3_600_000).await.unwrap();
        })
    });
    Harness {
        told,
        egress,
        mint: TokenMint::new(Arc::new(signer)),
        ledger,
        anthropic,
        _directory: directory,
    }
}

fn live_claims() -> TurnTokenClaims {
    let now = nessa_model_egress::application::proxy::now_ms();
    TurnTokenClaims {
        exp: now + 60_000,
        ..claims()
    }
}

fn token(harness: &Harness, claims: &TurnTokenClaims) -> String {
    harness.mint.mint(claims).unwrap()
}

fn messages(token: &str, model: &str) -> Incoming {
    Incoming {
        method: "POST".into(),
        path: "/anthropic/v1/messages".into(),
        headers: vec![
            ("x-api-key".into(), token.to_owned()),
            ("content-type".into(), "application/json".into()),
            ("idempotency-key".into(), "from-the-agent".into()),
            ("accept-encoding".into(), "gzip, br".into()),
            ("openai-organization".into(), "org-elsewhere".into()),
            ("anthropic-version".into(), "2023-06-01".into()),
        ],
        body: Bytes::from(format!(
            r#"{{"model":"{model}","max_tokens":100,"messages":[]}}"#
        )),
        peer: PEER.into(),
    }
}

async fn drain(answer: Answer) -> (u16, String) {
    let status = answer.status;
    let chunks: Vec<_> = answer.body.collect().await;
    let body = chunks
        .into_iter()
        .filter_map(Result::ok)
        .map(|chunk| String::from_utf8_lossy(&chunk).into_owned())
        .collect();
    (status, body)
}

async fn rows(ledger: &Ledger, count: usize) -> Vec<LedgerRow> {
    for _ in 0..200 {
        let page = ledger
            .rows(&RowQuery {
                owning_group: None,
                organization: None,
                from_ms: 0,
                to_ms: u64::MAX >> 2,
                conversation: None,
                cursor: None,
                limit: 100,
            })
            .await
            .unwrap();
        if page.rows.len() >= count && page.rows.iter().all(|row| row.settled_at_ms.is_some()) {
            assert_eq!(page.rows.len(), count);
            return page.rows;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the ledger never held {count} settled rows");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reported_answer_settles_one_row_per_provider_request() {
    let harness = harness(Some("sk-team"));
    harness
        .anthropic
        .then(FakeAnswer::Usage(plain_usage(1_000, 50)));
    let answer = harness
        .egress
        .handle(messages(&token(&harness, &live_claims()), "m"))
        .await;
    let answered: Vec<_> = answer
        .headers
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    assert_eq!(answered, vec!["content-type", "request-id"]);
    let (status, body) = drain(answer).await;
    assert_eq!((status, body.as_str()), (200, r#"{"ok":true}"#));
    let rows = rows(&harness.ledger, 1).await;
    let seen = harness.anthropic.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].key, "sk-team");
    assert_eq!(seen[0].path, "/v1/messages");
    let names: Vec<_> = seen[0]
        .headers
        .iter()
        .map(|(name, _)| name.to_ascii_lowercase())
        .collect();
    assert_eq!(names, vec!["content-type", "anthropic-version"]);
    let sent: serde_json::Value = serde_json::from_slice(&seen[0].body).unwrap();
    assert_eq!(sent["service_tier"], "standard_only");
    assert_eq!(seen[0].idempotency, rows[0].request_id);
    assert_eq!(
        rows[0].provider_request_id.as_deref(),
        Some(seen[0].provider_request_id.as_str())
    );
    assert_eq!(rows[0].outcome, LedgerOutcome::Settled);
    assert_eq!(rows[0].cost, CostMicros::new(3_750).unwrap());
    assert_eq!(rows[0].run, run(1, "turn_1", 2));
    assert_eq!(rows[0].price_version, "p1");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_missing_count_forfeits_the_reservation_and_a_refusal_costs_nothing() {
    let harness = harness(Some("sk-team"));
    let token = token(&harness, &live_claims());
    for answer in [
        FakeAnswer::Cut,
        FakeAnswer::Status(429),
        FakeAnswer::NotSent,
        FakeAnswer::Lost,
    ] {
        harness.anthropic.then(answer);
        let _ = drain(harness.egress.handle(messages(&token, "m")).await).await;
    }
    let rows = rows(&harness.ledger, 4).await;
    let outcomes: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row.outcome,
                row.cost == row.reserved,
                row.cost == CostMicros::ZERO,
            )
        })
        .collect();
    assert_eq!(
        outcomes,
        vec![
            (LedgerOutcome::Forfeit, true, false),
            (LedgerOutcome::ProviderRefused, false, true),
            (LedgerOutcome::ProviderRefused, false, true),
            (LedgerOutcome::Forfeit, true, false),
        ]
    );
    assert_eq!(harness.anthropic.seen().len(), 3);
    let accounts = harness.ledger.accounts().await.unwrap();
    assert!(accounts
        .accounts
        .iter()
        .all(|account| account.reserved == CostMicros::ZERO));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn refusals_answer_in_the_provider_shape_and_reach_no_provider() {
    let harness = harness(None);
    let token = token(&harness, &live_claims());
    let (status, body) = drain(harness.egress.handle(messages(&token, "unpriced")).await).await;
    assert_eq!(status, 400);
    assert!(body.contains("nessa_model_unpriced"), "{body}");
    let (status, body) = drain(harness.egress.handle(messages(&token, "m")).await).await;
    assert_eq!(status, 403);
    assert!(body.contains("nessa_key_removed"), "{body}");
    let mut code_execution = messages(&token, "m");
    code_execution.body = Bytes::from_static(
        br#"{"model":"m","max_tokens":10,"messages":[],"tools":[{"type":"code_execution_20250825","name":"code_execution"}]}"#,
    );
    let (status, body) = drain(harness.egress.handle(code_execution).await).await;
    assert_eq!(status, 400);
    assert!(body.contains("nessa_tool_unmetered"), "{body}");
    let rows = rows(&harness.ledger, 3).await;
    assert_eq!(rows[0].outcome, LedgerOutcome::ProviderRefused);
    assert_eq!(rows[1].outcome, LedgerOutcome::RefusedKeyRemoved);
    assert_eq!(rows[2].outcome, LedgerOutcome::ProviderRefused);
    assert!(harness.anthropic.seen().is_empty());

    let (status, _) = drain(
        harness
            .egress
            .handle(messages("nt1.garbage.sig", "m"))
            .await,
    )
    .await;
    assert_eq!(status, 401);
    let openai = token_for(&harness, EgressProvider::Openai);
    let (status, _) = drain(harness.egress.handle(messages(&openai, "m")).await).await;
    assert_eq!(status, 401);
    let mut foreign_peer = messages(&token, "m");
    foreign_peer.peer = "other.sandboxes.dep-acme.nessa.internal".into();
    let (status, _) = drain(harness.egress.handle(foreign_peer).await).await;
    assert_eq!(status, 401);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_row_records_the_model_named_within_its_bound() {
    let harness = harness(None);
    let token = token(&harness, &live_claims());
    let long = "é".repeat(200);
    let (status, _) = drain(harness.egress.handle(messages(&token, &long)).await).await;
    assert_eq!(status, 400);
    let mut unreadable = messages(&token, "m");
    unreadable.body = Bytes::from_static(b"not json");
    let (status, _) = drain(harness.egress.handle(unreadable).await).await;
    assert_eq!(status, 400);
    let rows = rows(&harness.ledger, 2).await;
    assert_eq!(rows[0].model, "é".repeat(128));
    assert_eq!(rows[1].model, "");
}

fn token_for(harness: &Harness, provider: EgressProvider) -> String {
    token(
        harness,
        &TurnTokenClaims {
            provider,
            ..live_claims()
        },
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ttoken_012_an_exhausted_budget_and_a_revoked_run_stop_the_next_request() {
    let harness = harness(Some("sk-team"));
    let token = token(&harness, &live_claims());
    harness
        .ledger
        .put(
            "limit-1",
            0,
            &BudgetScope::Person("user_alice".into()),
            LimitPeriod::Day,
            CostMicros::new(1).unwrap(),
            &LimitActor::direct("user_admin"),
        )
        .await
        .unwrap();
    let answer = harness.egress.handle(messages(&token, "m")).await;
    let told = harness.told.0.lock().unwrap().clone();
    let day_end = told.first().map(|(_, _, refusal)| refusal.period_end_ms);
    assert_eq!(
        told,
        vec![(
            "conv_1".to_owned(),
            "turn_1".to_owned(),
            nessa_model_egress::application::BudgetRefusal {
                scope: BudgetScope::Person("user_alice".into()),
                period: LimitPeriod::Day,
                period_end_ms: day_end.unwrap_or_default(),
            }
        )],
        "the leader is told of the refusal before the agent is answered"
    );
    let (status, body) = drain(answer).await;
    assert_eq!(status, 403);
    assert!(body.contains("nessa_budget_exhausted"), "{body}");
    assert!(harness.anthropic.seen().is_empty());
    let refusal = harness
        .ledger
        .refusal(&run(1, "turn_1", 2).store, "conv_1", "turn_1")
        .await
        .unwrap();
    assert!(
        matches!(refusal, Some(refusal) if refusal.scope == BudgetScope::Person("user_alice".into()))
    );

    harness
        .ledger
        .remove(
            "limit-2",
            1,
            &BudgetScope::Person("user_alice".into()),
            LimitPeriod::Day,
            &LimitActor::direct("user_ada"),
        )
        .await
        .unwrap();
    harness.ledger.revoke(&run(1, "turn_1", 2)).await.unwrap();
    let (status, _) = drain(harness.egress.handle(messages(&token, "m")).await).await;
    assert_eq!(status, 401);
    assert!(harness.anthropic.seen().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_that_leaves_mid_answer_still_settles() {
    let harness = harness(Some("sk-team"));
    harness.anthropic.then(FakeAnswer::Delayed(
        Duration::from_millis(30),
        Box::new(FakeAnswer::Usage(plain_usage(1_000, 50))),
    ));
    let answer = harness
        .egress
        .handle(messages(&token(&harness, &live_claims()), "m"))
        .await;
    drop(answer);
    let rows = rows(&harness.ledger, 1).await;
    assert_eq!(rows[0].outcome, LedgerOutcome::Settled);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn counting_tokens_passes_through_without_a_row() {
    let harness = harness(Some("sk-team"));
    let mut count = messages(&token(&harness, &live_claims()), "m");
    count.path = "/anthropic/v1/messages/count_tokens".into();
    let (status, _) = drain(harness.egress.handle(count).await).await;
    assert_eq!(status, 200);
    assert_eq!(
        harness.anthropic.seen()[0].path,
        "/v1/messages/count_tokens"
    );
    tokio::time::sleep(Duration::from_millis(50)).await;
    let page = harness
        .ledger
        .rows(&RowQuery {
            owning_group: None,
            organization: None,
            from_ms: 0,
            to_ms: u64::MAX >> 2,
            conversation: None,
            cursor: None,
            limit: 10,
        })
        .await
        .unwrap();
    assert!(page.rows.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_the_client_abandons_still_settles() {
    let harness = harness(Some("sk-team"));
    harness.anthropic.then(FakeAnswer::Delayed(
        Duration::from_millis(300),
        Box::new(FakeAnswer::Usage(plain_usage(1_000, 50))),
    ));
    let token = token(&harness, &live_claims());
    let abandoned = tokio::time::timeout(
        Duration::from_millis(20),
        harness.egress.handle(messages(&token, "m")),
    )
    .await;
    assert!(abandoned.is_err());
    let rows = rows(&harness.ledger, 1).await;
    assert_eq!(rows[0].outcome, LedgerOutcome::Settled);
    assert!(harness.egress.work().drained(Duration::from_secs(5)).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_body_field_the_egress_cannot_price_is_refused_before_the_provider() {
    let harness = harness(Some("sk-team"));
    let token = token(&harness, &live_claims());
    let mut fast = messages(&token, "m");
    fast.body =
        Bytes::from_static(br#"{"model":"m","max_tokens":10,"messages":[],"speed":"fast"}"#);
    let (status, body) = drain(harness.egress.handle(fast).await).await;
    assert_eq!(status, 400);
    assert!(body.contains("nessa_request_unmetered"), "{body}");
    assert!(harness.anthropic.seen().is_empty());
    let rows = rows(&harness.ledger, 1).await;
    assert_eq!(rows[0].outcome, LedgerOutcome::ProviderRefused);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_token_from_an_epoch_the_term_does_not_know_is_refused() {
    let harness = harness(Some("sk-team"));
    let ahead = token(
        &harness,
        &TurnTokenClaims {
            run_epoch: 7,
            ..live_claims()
        },
    );
    let (status, body) = drain(harness.egress.handle(messages(&ahead, "m")).await).await;
    assert_eq!(status, 401);
    assert!(body.contains("invalid_turn_token"), "{body}");
    assert!(harness.anthropic.seen().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_bearer_scheme_is_read_without_regard_to_case() {
    let harness = harness(Some("sk-team"));
    harness
        .anthropic
        .then(FakeAnswer::Usage(plain_usage(1_000, 50)));
    let mut request = messages(&token(&harness, &live_claims()), "m");
    let token = request
        .headers
        .iter()
        .find(|(name, _)| name == "x-api-key")
        .map(|(_, value)| value.clone())
        .unwrap();
    request.headers.retain(|(name, _)| name != "x-api-key");
    request
        .headers
        .push(("authorization".into(), format!("bearer {token}")));
    let (status, _) = drain(harness.egress.handle(request).await).await;
    assert_eq!(status, 200);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_catalog_008_a_turn_whose_price_table_cannot_be_read_is_refused_and_never_forwarded() {
    let harness = harness(Some("sk-team"));
    let unknown = token(
        &harness,
        &TurnTokenClaims {
            prices: TurnPrices {
                digest: PRICES_DIGEST.replace('1', "2"),
            },
            ..live_claims()
        },
    );
    let (status, body) = drain(harness.egress.handle(messages(&unknown, "m")).await).await;
    assert_eq!(status, 503);
    assert!(body.contains("nessa_prices_pending"), "{body}");
    assert!(harness.anthropic.seen().is_empty());
    let page = harness
        .ledger
        .rows(&RowQuery {
            owning_group: None,
            organization: None,
            from_ms: 0,
            to_ms: u64::MAX >> 2,
            conversation: None,
            cursor: None,
            limit: 100,
        })
        .await
        .unwrap();
    assert!(page.rows.is_empty());
}
