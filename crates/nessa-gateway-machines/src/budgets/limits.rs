use async_trait::async_trait;
use nessa_auth_ports::{domain::GroupId, domain::PrincipalId};
use nessa_contract_machines::methods::{
    BudgetsDelete, BudgetsDeleteError, BudgetsList, BudgetsListError, BudgetsSet, BudgetsSetError,
};
use nessa_contract_machines::shapes::{
    BudgetChangeResult, BudgetLimitView, BudgetScopeRef, BudgetsDeleteParams, BudgetsListParams,
    BudgetsListResult, BudgetsSetParams,
};
use nessa_gateway_frame::{page, AdmittedAs, Caller, Handle, Refused};
use nessa_model_egress::application::{AccountsAt, EgressStoreError, LimitApplied};
use nessa_model_egress::domain::{
    set_fingerprint, BudgetScope, CostLimit, CostMicros, LimitActor, LimitPeriod, MAX_COST_LIMITS,
};
use nessa_product_values::shapes::BudgetPeriod;
use nessa_product_values::{
    SharedRefusal, MAX_CURSOR_BYTES, MAX_REQUEST_ID_BYTES, MAX_WIRE_INTEGER,
};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use super::refusals::{Unread, Unsaved};
use super::{live_team, unread, BudgetsArea};

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn limit_key(limit: &CostLimit) -> String {
    let (kind, period) = (limit.scope.kind(), limit.period.as_str());
    format!("{kind}:{period}:{}", limit.scope.id(""))
}

#[async_trait]
impl Handle<BudgetsList> for BudgetsArea {
    async fn handle(
        &self,
        _: &Caller,
        params: BudgetsListParams,
    ) -> Result<BudgetsListResult, Refused<BudgetsListError>> {
        let after = params.after.as_deref();
        if after.is_some_and(|after| !(1..=MAX_CURSOR_BYTES).contains(&after.len())) {
            return Err(invalid());
        }
        let ledger = self.ledger()?;
        let set = ledger.limits.list().await.map_err(unread)?;
        let spend = ledger.usage.spend().await.map_err(unread)?;
        let rows = set
            .limits
            .iter()
            .map(|limit| limit_view(limit, &spend).map(|view| (limit_key(limit), view)))
            .collect::<Option<Vec<_>>>()
            .ok_or(Unread)?;
        let (items, next) = page(rows, after, MAX_COST_LIMITS, LISTED_ROOM_BYTES)
            .ok_or(Refused::Shared(SharedRefusal::TooLarge))?;
        Ok(BudgetsListResult {
            revision: set.revision,
            items,
            next,
        })
    }
}

#[async_trait]
impl Handle<BudgetsSet> for BudgetsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: BudgetsSetParams,
    ) -> Result<BudgetChangeResult, Refused<BudgetsSetError>> {
        let limits = &self.ledger()?.limits;
        let (scope, period, amount) = asked(&params).ok_or_else(invalid)?;
        let actor = actor_of(caller);
        let request = &params.request_id;
        let fingerprint = set_fingerprint(&scope, period, amount, &actor);
        let repeated = limits.replayed(request, &fingerprint).await;
        if let Some(repeated) = repeated.map_err(unsaved)? {
            return set(Ok(repeated));
        }
        if !self.has_subject(caller, &scope).await? {
            return Err(Refused::Because(BudgetsSetError::BudgetSubjectNotFound));
        }
        set(limits
            .put(request, params.if_revision, &scope, period, amount, &actor)
            .await)
    }
}

#[async_trait]
impl Handle<BudgetsDelete> for BudgetsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: BudgetsDeleteParams,
    ) -> Result<BudgetChangeResult, Refused<BudgetsDeleteError>> {
        let limits = &self.ledger()?.limits;
        let fits = command_fits(&params.request_id, params.if_revision);
        let scope = scope_of(&params.scope)
            .filter(|_| fits)
            .ok_or_else(invalid)?;
        let actor = actor_of(caller);
        let removed = limits
            .remove(
                &params.request_id,
                params.if_revision,
                &scope,
                period_of(params.period),
                &actor,
            )
            .await;
        match removed.map_err(unsaved)? {
            LimitApplied::Applied { revision } => Ok(BudgetChangeResult { revision }),
            LimitApplied::Stale { revision } => {
                Err(Refused::Shared(SharedRefusal::RevisionMoved {
                    revision: Some(revision),
                }))
            }
            LimitApplied::Reused => Err(Refused::Shared(SharedRefusal::RequestReused)),
            LimitApplied::Full => Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
        }
    }
}

fn set(
    outcome: Result<LimitApplied, EgressStoreError>,
) -> Result<BudgetChangeResult, Refused<BudgetsSetError>> {
    match outcome.map_err(unsaved)? {
        LimitApplied::Applied { revision } => Ok(BudgetChangeResult { revision }),
        LimitApplied::Stale { revision } => Err(Refused::Shared(SharedRefusal::RevisionMoved {
            revision: Some(revision),
        })),
        LimitApplied::Full => Err(Refused::Because(BudgetsSetError::BudgetLimitReached)),
        LimitApplied::Reused => Err(Refused::Shared(SharedRefusal::RequestReused)),
    }
}

fn unsaved(error: EgressStoreError) -> Unsaved {
    tracing::warn!(%error, "the egress ledger refused a budget change");
    Unsaved
}

fn command_fits(request: &str, revision: u64) -> bool {
    (1..=MAX_REQUEST_ID_BYTES).contains(&request.len()) && revision <= MAX_WIRE_INTEGER
}

fn asked(params: &BudgetsSetParams) -> Option<(BudgetScope, LimitPeriod, CostMicros)> {
    let fits = command_fits(&params.request_id, params.if_revision)
        && params.limit_micros <= MAX_WIRE_INTEGER;
    if !fits {
        return None;
    }
    Some((
        scope_of(&params.scope)?,
        period_of(params.period),
        CostMicros::new(i64::try_from(params.limit_micros).ok()?)?,
    ))
}

fn actor_of(caller: &Caller) -> LimitActor {
    let by = caller.principal().as_str().to_owned();
    let acting_for = match caller.admitted_as() {
        AdmittedAs::App { person, .. } => Some(person.as_str().to_owned()),
        _ => None,
    };
    LimitActor { by, acting_for }
}

impl BudgetsArea {
    async fn has_subject(&self, caller: &Caller, scope: &BudgetScope) -> Result<bool, Unread> {
        let organization = caller.organization();
        match scope {
            BudgetScope::Organization => Ok(true),
            BudgetScope::Team(team) => {
                let view = self.groups()?.groups(organization).await;
                Ok(live_team(&view.map_err(|_| Unread)?, team))
            }
            BudgetScope::Person(person) => {
                let Ok(person) = PrincipalId::new(person.clone()) else {
                    return Ok(false);
                };
                match self.groups()?.owners(organization, &person).await {
                    Ok(_) => Ok(true),
                    Err(error) if error.is_momentary() => Err(Unread),
                    Err(_) => Ok(false),
                }
            }
        }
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
