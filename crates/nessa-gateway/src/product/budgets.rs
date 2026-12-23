use std::sync::Arc;

use super::socket::{failure, failure_with_details, success};
use super::state::ProductRouteState;
use crate::product::method_list::ProductMethod;
use nessa_auth::application::group_admin::GroupsView;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{GroupId, GroupStatus, PrincipalId};
use nessa_contract_machines::shapes::{
    BudgetChangeResult, BudgetLimitView, BudgetListResult, BudgetRemoveParams, BudgetScopeRef,
    BudgetSetParams, ModelProviderName, ModelUsageListParams, ModelUsageListResult,
    ModelUsageOutcome, ModelUsageRow, ModelUsageTokens,
};
use nessa_model_egress::application::{
    AccountsAt, CostLimitStore, EgressStoreError, LimitApplied, RowQuery, UsageRead,
};
use nessa_model_egress::domain::{
    BudgetScope, CacheTtl, CostLimit, CostMicros, InputBucket, LedgerOutcome, LedgerRow,
    LimitPeriod,
};
use nessa_product_values::shapes::BudgetPeriod;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde::de::DeserializeOwned;
use serde_json::json;

const DEFAULT_ROWS: u16 = 100;
const MAX_ROWS: u64 = 500;
pub(super) const MAX_CURSOR_BYTES: usize = 512;
const MAX_REQUEST_ID_BYTES: usize = 256;
pub(super) const MAX_WIRE_INTEGER: u64 = 9_007_199_254_740_991;

pub struct BudgetRoutes {
    pub limits: Arc<dyn CostLimitStore>,
    pub usage: Arc<dyn UsageRead>,
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: ProductMethod,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(routes) = state.accounts.budgets.as_deref() else {
        return failure(&frame.id, "budget_store_unavailable");
    };
    match method {
        ProductMethod::BudgetList if frame.params.is_null() || frame.params == json!({}) => {
            list(routes, &frame.id).await
        }
        ProductMethod::BudgetSet => match params::<BudgetSetParams>(&frame) {
            Some(params) => set(state, routes, session, &frame.id, params).await,
            None => failure(&frame.id, "invalid_request"),
        },
        ProductMethod::BudgetRemove => match params::<BudgetRemoveParams>(&frame) {
            Some(params) => remove(routes, session, &frame.id, params).await,
            None => failure(&frame.id, "invalid_request"),
        },
        ProductMethod::ModelUsageList => match params::<ModelUsageListParams>(&frame) {
            Some(params) => usage(state, routes, session, &frame.id, params).await,
            None => failure(&frame.id, "invalid_request"),
        },
        _ => failure(&frame.id, "invalid_request"),
    }
}

fn params<T: DeserializeOwned>(frame: &RequestFrame) -> Option<T> {
    serde_json::from_value(frame.params.clone()).ok()
}

async fn list(routes: &BudgetRoutes, id: &str) -> OutgoingMessage {
    let limits = match routes.limits.list().await {
        Ok(limits) => limits,
        Err(error) => return unavailable(id, &error),
    };
    let spend = match routes.usage.spend().await {
        Ok(spend) => spend,
        Err(error) => return unavailable(id, &error),
    };
    let views = limits
        .limits
        .iter()
        .map(|limit| limit_view(limit, &spend))
        .collect::<Option<Vec<_>>>();
    match views {
        Some(limits_views) => success(
            id,
            &BudgetListResult {
                revision: limits.revision,
                limits: limits_views,
            },
        ),
        None => failure(id, "budget_store_unavailable"),
    }
}

fn limit_view(limit: &CostLimit, spend: &AccountsAt) -> Option<BudgetLimitView> {
    let key = limit.period.key(spend.now_ms);
    let (spent, reserved) = spend
        .accounts
        .iter()
        .find(|account| account.scope == limit.scope && account.period == key)
        .map_or((0, 0), |account| {
            (account.settled.get().max(0), account.reserved.get().max(0))
        });
    Some(BudgetLimitView {
        scope: scope_ref(&limit.scope),
        period: period_wire(limit.period),
        limit_micros: u64::try_from(limit.limit.get()).ok()?,
        spent_micros: u64::try_from(spent).ok()?,
        reserved_micros: u64::try_from(reserved).ok()?,
        period_end_ms: key.end_ms(),
        set_by: Some(limit.set_by.clone()),
        set_at_ms: Some(limit.set_at_ms),
        revision: limit.revision,
    })
}

async fn set(
    state: &ProductRouteState,
    routes: &BudgetRoutes,
    session: &AuthenticatedSession,
    id: &str,
    params: BudgetSetParams,
) -> OutgoingMessage {
    let Some(limit) = (|| {
        if !request_id_fits(&params.request_id)
            || params.revision > MAX_WIRE_INTEGER
            || params.limit_micros > MAX_WIRE_INTEGER
        {
            return None;
        }
        Some(CostLimit {
            scope: scope_of(&params.scope)?,
            period: period_of(params.period),
            limit: CostMicros::new(i64::try_from(params.limit_micros).ok()?)?,
            set_by: session.context().principal_id().as_str().to_owned(),
            set_at_ms: 0,
            revision: 0,
        })
    })() else {
        return failure(id, "invalid_request");
    };
    match routes
        .limits
        .replayed(&params.request_id, &limit.fingerprint())
        .await
    {
        Ok(Some(replayed)) => return applied(id, Ok(replayed)),
        Ok(None) => {}
        Err(error) => return unavailable(id, &error),
    }
    match subject_exists(state, session, &limit.scope).await {
        Ok(true) => {}
        Ok(false) => return failure(id, "budget_subject_not_found"),
        Err(code) => return failure(id, code),
    }
    applied(
        id,
        routes
            .limits
            .put(&params.request_id, params.revision, &limit)
            .await,
    )
}

async fn remove(
    routes: &BudgetRoutes,
    session: &AuthenticatedSession,
    id: &str,
    params: BudgetRemoveParams,
) -> OutgoingMessage {
    let scope = match scope_of(&params.scope) {
        Some(scope)
            if request_id_fits(&params.request_id) && params.revision <= MAX_WIRE_INTEGER =>
        {
            scope
        }
        _ => return failure(id, "invalid_request"),
    };
    applied(
        id,
        routes
            .limits
            .remove(
                &params.request_id,
                params.revision,
                &scope,
                period_of(params.period),
                session.context().principal_id().as_str(),
            )
            .await,
    )
}

fn request_id_fits(request: &str) -> bool {
    !request.is_empty() && request.len() <= MAX_REQUEST_ID_BYTES
}

fn applied(id: &str, outcome: Result<LimitApplied, EgressStoreError>) -> OutgoingMessage {
    match outcome {
        Ok(LimitApplied::Applied { revision }) => success(id, &BudgetChangeResult { revision }),
        Ok(LimitApplied::Stale { revision }) => {
            failure_with_details(id, "revision_conflict", json!({ "revision": revision }))
        }
        Ok(LimitApplied::Full) => failure(id, "budget_capacity"),
        Ok(LimitApplied::Reused) => failure(id, "invalid_request"),
        Err(error) => unavailable(id, &error),
    }
}

async fn subject_exists(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    scope: &BudgetScope,
) -> Result<bool, &'static str> {
    let organization = session.context().organization_id();
    let groups = || {
        state
            .accounts
            .groups
            .as_ref()
            .ok_or("budget_store_unavailable")
    };
    match scope {
        BudgetScope::Organization => Ok(true),
        BudgetScope::Team(team) => {
            let view = groups()?
                .groups(organization)
                .await
                .map_err(|_| "budget_store_unavailable")?;
            Ok(live_team(&view, team))
        }
        BudgetScope::Person(person) => {
            let Ok(person) = PrincipalId::new(person.clone()) else {
                return Ok(false);
            };
            match groups()?.owners(organization, &person).await {
                Ok(_) => Ok(true),
                Err(error) if error.is_momentary() => Err("budget_store_unavailable"),
                Err(_) => Ok(false),
            }
        }
    }
}

pub(super) fn live_team(view: &GroupsView, team: &str) -> bool {
    view.groups.iter().any(|group| {
        group.id.as_str() == team && group.parent.is_some() && group.status == GroupStatus::Active
    })
}

async fn usage(
    state: &ProductRouteState,
    routes: &BudgetRoutes,
    session: &AuthenticatedSession,
    id: &str,
    params: ModelUsageListParams,
) -> OutgoingMessage {
    let limit = params.limit.unwrap_or(u64::from(DEFAULT_ROWS));
    if !(1..=MAX_ROWS).contains(&limit)
        || params
            .since_ms
            .is_some_and(|since| since > MAX_WIRE_INTEGER)
        || params
            .cursor
            .as_ref()
            .is_some_and(|cursor| !cursor_fits(cursor))
        || params
            .conversation_id
            .as_ref()
            .is_some_and(|conversation| !canonical_uuid(conversation))
    {
        return failure(id, "invalid_request");
    }
    let owning_group = match &params.group_id {
        None => None,
        Some(group) => match usage_group(state, session, group).await {
            Ok(filter) => filter,
            Err(code) => return failure(id, code),
        },
    };
    let query = RowQuery {
        from_ms: params.since_ms.unwrap_or(0),
        to_ms: i64::MAX as u64,
        conversation: params.conversation_id.clone(),
        owning_group,
        organization: Some(session.context().organization_id().as_str().to_owned()),
        cursor: params.cursor.clone().filter(|cursor| !cursor.is_empty()),
        limit: u16::try_from(limit).unwrap_or(DEFAULT_ROWS),
    };
    let page = match routes.usage.rows(&query).await {
        Ok(page) => page,
        Err(error) => return unavailable(id, &error),
    };
    match page.rows.iter().map(usage_row).collect::<Option<Vec<_>>>() {
        Some(rows) => success(
            id,
            &ModelUsageListResult {
                rows,
                cursor: page.next,
            },
        ),
        None => failure(id, "budget_store_unavailable"),
    }
}

fn cursor_fits(cursor: &str) -> bool {
    cursor.is_empty()
        || (cursor.len() <= MAX_CURSOR_BYTES
            && cursor.bytes().all(|byte| byte.is_ascii_digit())
            && cursor.parse::<i64>().is_ok())
}

fn canonical_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte),
        })
}

async fn usage_group(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    group: &str,
) -> Result<Option<String>, &'static str> {
    if GroupId::new(group.to_owned()).is_err() {
        return Err("invalid_request");
    }
    let Some(groups) = state.accounts.groups.as_ref() else {
        return Err("budget_store_unavailable");
    };
    let view = groups
        .groups(session.context().organization_id())
        .await
        .map_err(|_| "budget_store_unavailable")?;
    match view
        .groups
        .iter()
        .find(|each| each.id.as_str() == group && each.status == GroupStatus::Active)
    {
        Some(found) if found.parent.is_none() => Ok(None),
        Some(_) => Ok(Some(group.to_owned())),
        None => Err("budget_subject_not_found"),
    }
}

fn usage_row(row: &LedgerRow) -> Option<ModelUsageRow> {
    let usage = match (row.outcome, row.usage.as_ref()) {
        (LedgerOutcome::Settled, Some(usage)) => Some(ModelUsageTokens {
            uncached_input: usage.uncached_input,
            output: usage.output,
            reasoning: usage.reasoning,
            cache_read: usage.cache_read,
            cache_write5m: usage.cache_write[0],
            cache_write30m: usage.cache_write[1],
            cache_write1h: usage.cache_write[2],
            cache_write12h: usage.cache_write[3],
            unsplit_input: usage.unsplit_input,
            unsplit_ceiling: usage.unsplit_ceiling.map(ceiling_wire).map(str::to_owned),
            server_tool_uses: usage.server_tool_uses,
        }),
        _ => None,
    };
    Some(ModelUsageRow {
        request_id: row.request_id.to_string(),
        conversation_id: row.run.conversation.clone(),
        execution_id: row.run.turn.clone(),
        run_epoch: row.run.run_epoch.get(),
        store_incarnation: row.run.store.to_string(),
        provider_request_id: row.provider_request_id.clone(),
        owning_group_id: row.owning_group.clone(),
        initiator_id: row.initiator.clone(),
        origin_kind: wire_text(&row.origin_kind)?,
        payer_kind: wire_text(&row.payer.kind)?,
        payer_id: row.payer.group.clone(),
        payer_fallback: row.payer.fallback,
        provider: serde_json::from_value::<ModelProviderName>(
            serde_json::to_value(row.provider).ok()?,
        )
        .ok()?,
        model: (!row.model.is_empty()).then(|| row.model.clone()),
        usage,
        cost_micros: u64::try_from(row.cost.get()).ok()?,
        reserved_micros: u64::try_from(row.reserved.get()).ok()?,
        price_version: row.price_version.clone(),
        outcome: outcome_wire(row.outcome),
        admitted_at_ms: row.admitted_at_ms,
        settled_at_ms: row.settled_at_ms,
    })
}

fn ceiling_wire(bucket: InputBucket) -> &'static str {
    match bucket {
        InputBucket::Uncached => "uncached",
        InputBucket::CacheWrite(CacheTtl::M5) => "cacheWrite5m",
        InputBucket::CacheWrite(CacheTtl::M30) => "cacheWrite30m",
        InputBucket::CacheWrite(CacheTtl::H1) => "cacheWrite1h",
        InputBucket::CacheWrite(CacheTtl::H12) => "cacheWrite12h",
    }
}

fn wire_text<T: serde::Serialize>(value: &T) -> Option<String> {
    match serde_json::to_value(value).ok()? {
        serde_json::Value::String(text) => Some(text),
        _ => None,
    }
}

fn outcome_wire(outcome: LedgerOutcome) -> ModelUsageOutcome {
    match outcome {
        LedgerOutcome::Settled => ModelUsageOutcome::Settled,
        LedgerOutcome::Forfeit => ModelUsageOutcome::Forfeit,
        LedgerOutcome::RefusedBudget => ModelUsageOutcome::RefusedBudget,
        LedgerOutcome::RefusedKeyRemoved => ModelUsageOutcome::RefusedKeyRemoved,
        LedgerOutcome::ProviderRefused => ModelUsageOutcome::ProviderRefused,
    }
}

fn scope_of(wire: &BudgetScopeRef) -> Option<BudgetScope> {
    match (wire.kind.as_str(), wire.id.as_ref()) {
        ("organization", None) => Some(BudgetScope::Organization),
        ("team", Some(id)) if GroupId::new(id.clone()).is_ok() => {
            Some(BudgetScope::Team(id.clone()))
        }
        ("person", Some(id)) if PrincipalId::new(id.clone()).is_ok() => {
            Some(BudgetScope::Person(id.clone()))
        }
        _ => None,
    }
}

fn scope_ref(scope: &BudgetScope) -> BudgetScopeRef {
    BudgetScopeRef {
        kind: scope.kind().to_owned(),
        id: match scope {
            BudgetScope::Organization => None,
            BudgetScope::Team(id) | BudgetScope::Person(id) => Some(id.clone()),
        },
    }
}

fn period_of(wire: BudgetPeriod) -> LimitPeriod {
    match wire {
        BudgetPeriod::Day => LimitPeriod::Day,
        BudgetPeriod::Month => LimitPeriod::Month,
    }
}

fn period_wire(period: LimitPeriod) -> BudgetPeriod {
    match period {
        LimitPeriod::Day => BudgetPeriod::Day,
        LimitPeriod::Month => BudgetPeriod::Month,
    }
}

fn unavailable(id: &str, error: &EgressStoreError) -> OutgoingMessage {
    tracing::warn!(%error, "the egress ledger refused a budget or usage read");
    failure(id, "budget_store_unavailable")
}

#[cfg(test)]
#[path = "../../tests/product/budgets.rs"]
pub(super) mod tests;
