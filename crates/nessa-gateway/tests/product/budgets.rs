use std::sync::Arc;

use super::groups::{code, registry, session};
use super::state::ProductRouteState;
use nessa_agent_launch::protocol::{OriginKind, Payer, PayerKind, TurnAccounts};
use nessa_agent_launch::spec::EgressProvider;
use nessa_auth::application::group_admin::GroupAdmin;
use nessa_auth::domain::MembershipRole;
use nessa_auth_adapters::local::GroupStore;
use nessa_deployment::{Epoch, StoreIncarnation};
use nessa_gateway_machines::{BudgetsArea, Ledger as BudgetLedger};
use nessa_model_egress::application::{AdmitRequest, Attribution, EgressStore, RowEnd};
use nessa_model_egress::domain::{
    CacheTtl, CostMicros, InputBucket, LedgerOutcome, RequestId, RunRef, TokenUsage,
};
use nessa_model_egress::infrastructure::{Ledger, SCHEMA};
use serde_json::json;

const RESULTS: [(&str, &str); 5] = [
    ("usage.getSummary", "UsageGetSummaryResult"),
    ("budgets.list", "BudgetsListResult"),
    ("budgets.set", "BudgetChangeResult"),
    ("budgets.delete", "BudgetChangeResult"),
    ("usage.listModelRequests", "UsageListModelRequestsResult"),
];

pub(crate) async fn call(
    state: &super::state::ProductRouteState,
    session: &nessa_auth::application::session::AuthenticatedSession,
    method: &str,
    params: serde_json::Value,
) -> Result<serde_json::Value, (String, Option<serde_json::Value>)> {
    let answer = super::groups::call(state, session, method, params).await;
    let shape = RESULTS.iter().find(|(name, _)| *name == method);
    if let (Ok(payload), Some((_, result))) = (&answer, shape) {
        let wire: serde_json::Value =
            serde_json::from_str(nessa_product_values::schema::V1_JSON).unwrap();
        let schema = json!({ "$defs": wire["$defs"], "$ref": format!("#/$defs/{result}") });
        let validator = jsonschema::validator_for(&schema).unwrap();
        let errors: Vec<String> = validator
            .iter_errors(payload)
            .map(|e| e.to_string())
            .collect();
        assert!(
            errors.is_empty(),
            "{method} answered off the wire shape: {errors:?}"
        );
    }
    answer
}

pub(crate) fn budgeted(
    state: ProductRouteState,
    groups: Option<Arc<dyn GroupAdmin>>,
    ledger: Option<Arc<Ledger>>,
) -> ProductRouteState {
    let area = BudgetsArea {
        ledger: ledger.map(|ledger| BudgetLedger {
            limits: ledger.clone(),
            usage: ledger,
        }),
        groups,
    };
    state.with_areas(area.routes())
}

pub(crate) const NOW: u64 = 1_764_979_200_000 + 3_600_000;
const CONVERSATION: &str = "0b7e2c4a-5d3f-4e21-9a8b-6c1d2e3f4a5b";

pub(crate) fn ledger(directory: &tempfile::TempDir) -> Ledger {
    let path = directory.path().join("egress").join("ledger.sqlite");
    nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
    let ledger = Ledger::over(nessa_data::SqlStore::sqlite(&path, SCHEMA, Epoch::FIRST).unwrap());
    ledger.set_store_clock(Some(NOW));
    ledger
}

pub(crate) async fn holding(ledger: &Ledger) {
    assert!(matches!(
        ledger.hold(60_000).await.unwrap(),
        nessa_model_egress::application::Held::Holding { .. }
    ));
}

pub(crate) async fn spend(ledger: &Ledger, n: u8, owning_group: &str, person: &str, cost: i64) {
    spend_with(
        ledger,
        n,
        owning_group,
        person,
        cost,
        "claude-fake",
        TokenUsage {
            uncached_input: 10,
            output: 5,
            ..TokenUsage::default()
        },
    )
    .await;
}

async fn spend_with(
    ledger: &Ledger,
    n: u8,
    owning_group: &str,
    person: &str,
    cost: i64,
    model: &str,
    usage: TokenUsage,
) {
    let run = RunRef {
        store: StoreIncarnation::from_bytes([1; 16]),
        conversation: CONVERSATION.into(),
        turn: format!("turn_{n}"),
        run_epoch: Epoch::new(1).unwrap(),
    };
    let attribution = Attribution {
        organization: "organization".into(),
        owning_group: owning_group.into(),
        initiator: person.into(),
        origin_kind: OriginKind::Person,
        payer: Payer {
            kind: PayerKind::Organization,
            group: "root".into(),
            fallback: true,
        },
        provider: EgressProvider::Anthropic,
        model: model.into(),
        price_version: "test-1".into(),
    };
    let mut random = [0u8; 10];
    random[9] = n;
    let request = RequestId::v7(NOW, random);
    ledger
        .admit(&AdmitRequest {
            request,
            run: run.clone(),
            accounts: TurnAccounts {
                organization: "organization".into(),
                team: None,
                person: person.into(),
            },
            reserve: CostMicros::new(cost * 2).unwrap(),
            attribution: attribution.clone(),
        })
        .await
        .unwrap();
    let row = attribution.row(
        request,
        &run,
        RowEnd {
            outcome: LedgerOutcome::Settled,
            usage: Some(usage),
            cost: CostMicros::new(cost).unwrap(),
            reserved: CostMicros::new(cost * 2).unwrap(),
            provider_request_id: Some(match n {
                2 => String::new(),
                3 => "r".repeat(257),
                _ => format!("req_{n}"),
            }),
        },
    );
    ledger.settle(&row).await.unwrap();
}

async fn admin(
    directory: &tempfile::TempDir,
) -> (
    super::state::ProductRouteState,
    nessa_auth::application::session::AuthenticatedSession,
    Ledger,
) {
    let file = registry(directory);
    let groups = Arc::new(GroupStore::new(Arc::clone(&file)));
    let (state, session) = session(MembershipRole::Admin, file).await;
    let ledger = ledger(directory);
    holding(&ledger).await;
    let shared = Arc::new(ledger.clone());
    let state = budgeted(state, Some(groups), Some(shared));
    (state, session, ledger)
}

#[tokio::test]
async fn spec_budget_001_set_list_remove_at_the_revision_read() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session, ledger) = admin(&directory).await;
    assert_eq!(
        call(&state, &session, "budgets.list", json!({}))
            .await
            .unwrap(),
        json!({"revision": 0, "items": []})
    );
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "budgets.list",
                json!({"scope": {"kind": "person", "id": "alice"}})
            )
            .await
        ),
        "invalid_request",
        "budgets.list takes no filter"
    );
    let org = json!({
        "requestId": "set-org", "ifRevision": 0,
        "scope": {"kind": "organization"}, "period": "month", "limitMicros": 5_000_000,
    });
    let set = call(&state, &session, "budgets.set", org.clone())
        .await
        .unwrap();
    assert_eq!(set, json!({"revision": 1}));
    assert_eq!(
        call(&state, &session, "budgets.set", org).await.unwrap(),
        json!({"revision": 1}),
        "a retry of one request answers its first result"
    );
    let stale = call(
        &state,
        &session,
        "budgets.set",
        json!({
            "requestId": "set-again", "ifRevision": 0,
            "scope": {"kind": "organization"}, "period": "day", "limitMicros": 1,
        }),
    )
    .await
    .expect_err("stale");
    assert_eq!(
        stale,
        ("revision_moved".into(), Some(json!({"revision": 1})))
    );
    call(
        &state,
        &session,
        "budgets.set",
        json!({
            "requestId": "set-reader", "ifRevision": 1,
            "scope": {"kind": "person", "id": "reader"}, "period": "day", "limitMicros": 700,
        }),
    )
    .await
    .unwrap();
    spend(&ledger, 1, "organization", "reader", 300).await;
    let listed = call(&state, &session, "budgets.list", json!({}))
        .await
        .unwrap();
    assert_eq!(listed["revision"], 2);
    let limits = listed["items"].as_array().unwrap();
    assert_eq!(limits.len(), 2);
    assert_eq!(limits[0]["scope"], json!({"kind": "organization"}));
    assert_eq!(limits[0]["spentMicros"], 300);
    assert_eq!(limits[0]["reservedMicros"], 0);
    assert_eq!(limits[0]["revision"], 1);
    assert_eq!(limits[0]["setBy"], "principal");
    assert_eq!(limits[0]["periodEndMs"], 1_767_225_600_000_u64);
    assert_eq!(
        limits[1]["scope"],
        json!({"kind": "person", "id": "reader"})
    );
    assert_eq!(limits[1]["spentMicros"], 300);
    assert_eq!(limits[1]["revision"], 2);
    assert_eq!(limits[1]["periodEndMs"], 1_765_065_600_000_u64);
    let removed = call(
        &state,
        &session,
        "budgets.delete",
        json!({
            "requestId": "drop-reader", "ifRevision": 2,
            "scope": {"kind": "person", "id": "reader"}, "period": "day",
        }),
    )
    .await
    .unwrap();
    assert_eq!(removed, json!({"revision": 3}));
    let listed = call(&state, &session, "budgets.list", json!({}))
        .await
        .unwrap();
    assert_eq!(listed["items"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn spec_budget_002_live_team_or_active_person() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session, _ledger) = admin(&directory).await;
    for (scope, refused) in [
        (
            json!({"kind": "team", "id": "grp_nobody"}),
            "budget_subject_not_found",
        ),
        (
            json!({"kind": "person", "id": "nobody"}),
            "budget_subject_not_found",
        ),
        (
            json!({"kind": "organization", "id": "organization"}),
            "invalid_request",
        ),
        (json!({"kind": "team"}), "invalid_request"),
        (json!({"kind": "galaxy", "id": "x"}), "invalid_request"),
    ] {
        let params = json!({
            "requestId": "r", "ifRevision": 0, "scope": scope, "period": "day", "limitMicros": 1,
        });
        assert_eq!(
            code(call(&state, &session, "budgets.set", params).await),
            refused,
            "{scope}"
        );
    }
    let listed = call(&state, &session, "groups.list", json!({}))
        .await
        .unwrap();
    let root = listed["items"][0]["groupId"].as_str().unwrap().to_owned();
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "budgets.set",
                json!({
                    "requestId": "r", "ifRevision": 0,
                    "scope": {"kind": "team", "id": root}, "period": "day", "limitMicros": 1,
                }),
            )
            .await
        ),
        "budget_subject_not_found",
        "the root group is the organization's scope, not a team"
    );
}

#[tokio::test]
async fn spec_budget_003_usage_rows_on_the_wire() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session, ledger) = admin(&directory).await;
    let listed = call(&state, &session, "groups.list", json!({}))
        .await
        .unwrap();
    let root = listed["items"][0]["groupId"].as_str().unwrap().to_owned();
    for n in 1..=3 {
        spend(&ledger, n, "grp_other", "reader", 10).await;
    }
    spend_with(
        &ledger,
        4,
        "grp_other",
        "reader",
        10,
        "",
        TokenUsage {
            unsplit_input: 40,
            unsplit_ceiling: Some(InputBucket::CacheWrite(CacheTtl::H1)),
            output: 5,
            ..TokenUsage::default()
        },
    )
    .await;
    let first = call(
        &state,
        &session,
        "usage.listModelRequests",
        json!({"limit": 2}),
    )
    .await
    .unwrap();
    let rows = first["items"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["sessionId"], CONVERSATION);
    assert_eq!(rows[0]["turnId"], "turn_1");
    assert_eq!(rows[0]["originKind"], "person");
    assert_eq!(rows[0]["payerKind"], "organization");
    assert_eq!(rows[0]["payerFallback"], true);
    assert_eq!(rows[0]["provider"], "anthropic");
    assert_eq!(rows[0]["outcome"], "settled");
    assert_eq!(rows[0]["usage"]["uncachedInput"], 10);
    assert_eq!(rows[0]["costMicros"], 10);
    assert_eq!(rows[0]["reservedMicros"], 20);
    assert_eq!(rows[0]["providerRequestId"], "req_1");
    assert!(
        rows[1].get("providerRequestId").is_none(),
        "an empty provider request id"
    );
    let next = call(
        &state,
        &session,
        "usage.listModelRequests",
        json!({"limit": 2, "after": first["next"]}),
    )
    .await
    .unwrap();
    assert_eq!(next["items"].as_array().unwrap().len(), 2);
    assert!(
        next["items"][0].get("providerRequestId").is_none(),
        "a provider request id over 256 bytes"
    );
    assert_eq!(next["items"][1]["usage"]["unsplitInput"], 40);
    assert_eq!(next["items"][1]["usage"]["unsplitCeiling"], "cacheWrite1h");
    assert!(
        next["items"][1].get("model").is_none(),
        "a request that named no model"
    );
    assert!(next.get("next").is_none());
    let from_start = call(
        &state,
        &session,
        "usage.listModelRequests",
        json!({"after": ""}),
    )
    .await
    .unwrap();
    assert_eq!(from_start["items"].as_array().unwrap().len(), 4);
    let everything = call(
        &state,
        &session,
        "usage.listModelRequests",
        json!({"groupId": root}),
    )
    .await
    .unwrap();
    assert_eq!(everything["items"].as_array().unwrap().len(), 4);
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "usage.listModelRequests",
                json!({"groupId": "grp_nobody"})
            )
            .await
        ),
        "budget_subject_not_found"
    );
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "usage.listModelRequests",
                json!({"limit": 501})
            )
            .await
        ),
        "invalid_request"
    );
    let later = call(
        &state,
        &session,
        "usage.listModelRequests",
        json!({"sinceMs": NOW + 1}),
    )
    .await
    .unwrap();
    assert!(later["items"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn spec_budget_004_member_refused() {
    let directory = tempfile::tempdir().unwrap();
    let file = registry(&directory);
    let groups = Arc::new(GroupStore::new(Arc::clone(&file)));
    let (state, session) = session(MembershipRole::Member, file).await;
    let shared = Arc::new(ledger(&directory));
    let state = budgeted(state, Some(groups), Some(shared));
    for (method, params) in [
        ("budgets.list", json!({})),
        ("usage.listModelRequests", json!({})),
        (
            "budgets.set",
            json!({
                "requestId": "r", "ifRevision": 0,
                "scope": {"kind": "organization"}, "period": "day", "limitMicros": 1,
            }),
        ),
    ] {
        assert_eq!(
            code(call(&state, &session, method, params).await),
            "not_allowed",
            "{method}"
        );
    }
}

#[tokio::test]
async fn without_a_ledger_every_method_answers_unavailable() {
    let directory = tempfile::tempdir().unwrap();
    let file = registry(&directory);
    let groups = Arc::new(GroupStore::new(Arc::clone(&file)));
    let (state, session) = session(MembershipRole::Admin, file).await;
    let state = budgeted(state, Some(groups), None);
    assert_eq!(
        code(call(&state, &session, "budgets.list", json!({})).await),
        "unavailable"
    );
}

#[tokio::test]
async fn spec_budget_001_request_id_names_one_command() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session, _ledger) = admin(&directory).await;
    let org = |request: &str, limit: u64| {
        json!({
            "requestId": request, "ifRevision": 0,
            "scope": {"kind": "organization"}, "period": "day", "limitMicros": limit,
        })
    };
    for params in [
        org("", 1),
        org(&"r".repeat(257), 1),
        org("r", 9_007_199_254_740_992),
    ] {
        assert_eq!(
            code(call(&state, &session, "budgets.set", params.clone()).await),
            "invalid_request",
            "{params}"
        );
    }
    call(&state, &session, "budgets.set", org("first", 100))
        .await
        .unwrap();
    assert_eq!(
        code(call(&state, &session, "budgets.set", org("first", 200)).await),
        "request_reused",
        "a request id names one command"
    );
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "budgets.delete",
                json!({
                    "requestId": "first", "ifRevision": 1,
                    "scope": {"kind": "organization"}, "period": "day",
                }),
            )
            .await
        ),
        "request_reused"
    );
    let absent = call(
        &state,
        &session,
        "budgets.delete",
        json!({
            "requestId": "drop-month", "ifRevision": 1,
            "scope": {"kind": "organization"}, "period": "month",
        }),
    )
    .await
    .unwrap();
    assert_eq!(
        absent,
        json!({"revision": 1}),
        "removing no limit changes nothing"
    );
    for params in [
        json!({"after": "abc"}),
        json!({"after": "-1"}),
        json!({"sinceMs": 9_007_199_254_740_992_u64}),
        json!({"sessionId": CONVERSATION.to_uppercase()}),
    ] {
        assert_eq!(
            code(call(&state, &session, "usage.listModelRequests", params.clone()).await),
            "invalid_request",
            "{params}"
        );
    }
}

#[tokio::test]
async fn spec_gwcall_003_absent_params_mean_none_by_the_older_way_in() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session, _ledger) = admin(&directory).await;
    for (params, taken) in super::areas::tests::EMPTY_OR_NOT {
        let listed = call(&state, &session, "budgets.list", params()).await;
        assert_eq!(listed.is_ok(), taken, "{}", params());
    }
}

#[tokio::test]
async fn budgets_list_pages_within_one_frame_and_rejects_bad_cursors() {
    use std::collections::BTreeSet;

    use nessa_auth::domain::MAX_IDENTIFIER_BYTES;
    use nessa_model_egress::application::CostLimitStore;
    use nessa_model_egress::domain::{BudgetScope, LimitActor, LimitPeriod};
    use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};

    let directory = tempfile::tempdir().unwrap();
    let (state, session, ledger) = admin(&directory).await;
    for params in [json!({"after": ""}), json!({"after": "c".repeat(513)})] {
        assert_eq!(
            code(call(&state, &session, "budgets.list", params.clone()).await),
            "invalid_request",
            "{params}"
        );
    }
    let actor = LimitActor::direct("\\".repeat(MAX_IDENTIFIER_BYTES));
    let mut expected = BTreeSet::new();
    for index in 0..120_u64 {
        let person = format!("{index:03}{}", "\\".repeat(MAX_IDENTIFIER_BYTES - 3));
        assert_eq!(person.len(), MAX_IDENTIFIER_BYTES);
        let scope = BudgetScope::Person(person.clone());
        let limit = CostMicros::new(9_007_199_254_740_991).unwrap();
        ledger
            .put(
                &format!("seed-{index}"),
                index,
                &scope,
                LimitPeriod::Day,
                limit,
                &actor,
            )
            .await
            .unwrap();
        expected.insert(person);
    }
    let request_id = "\\".repeat(256);
    let mut seen = BTreeSet::new();
    let mut after: Option<String> = None;
    let mut pages = 0_usize;
    loop {
        let params = match &after {
            Some(cursor) => json!({ "after": cursor }),
            None => json!({}),
        };
        let page = call(&state, &session, "budgets.list", params)
            .await
            .unwrap();
        pages += 1;
        assert_eq!(page["revision"], 120);
        let wire = OutgoingMessage::Response(ResponseFrame::success(&request_id, &page).unwrap())
            .to_wire_text()
            .unwrap();
        assert!(
            wire.len() <= MAX_PAYLOAD_BYTES as usize,
            "page {pages} exceeded frame limit: {} > {MAX_PAYLOAD_BYTES}",
            wire.len()
        );
        let items = page["items"].as_array().unwrap();
        assert!(!items.is_empty());
        for item in items {
            let id = item["scope"]["id"].as_str().unwrap().to_owned();
            assert!(seen.insert(id), "duplicate budget limit returned");
        }
        match page.get("next").and_then(|value| value.as_str()) {
            Some(next) => after = Some(next.to_owned()),
            None => break,
        }
    }
    assert!(pages > 1, "expected multiple pages, got {pages}");
    assert_eq!(seen, expected);
}
