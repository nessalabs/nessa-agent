use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_launch::protocol::{OriginKind, Payer, PayerKind};
use nessa_agent_launch::spec::EgressProvider;
use nessa_data::{params, Dialect, Row, SqlError, SqlSchema, SqlStep, SqlStore, Tx};
use nessa_deployment_core::{Epoch, StoreIncarnation};

use crate::application::proxy::now_ms;
use crate::application::{
    AccountSpend, AccountsAt, AdmitRequest, Attribution, BudgetRefusal, CostLimitStore, DayRecord,
    DayRecorded, EgressStore, EgressStoreError, Held, LimitApplied, PayerDays, ProviderDays,
    RowEnd, RowPage, RowQuery, TurnRevocations, UsageGrouping, UsageQuery, UsageRead, UsageTotal,
    UsageTotals, UsageWindow,
};
use crate::domain::{
    removal_fingerprint, set_fingerprint, validate_limit_changes, Admission, BudgetScope, CacheTtl,
    CostLimit, CostLimitChange, CostMicros, InputBucket, LedgerOutcome, LedgerRow, LimitActor,
    LimitPeriod, LimitsAt, PeriodKey, PriorCostLimit, RequestId, RunRef, TokenUsage, UtcDay,
    MAX_COST_LIMITS,
};

enum LimitChange {
    Changed(BudgetScope, LimitPeriod),
    Full,
    Absent,
}

const TO_SECOND: SqlStep = SqlStep {
    from: 1,
    sqlite: concat!(
        include_str!("cost_limit_changes.sql"),
        "PRAGMA user_version = 2;\n"
    ),
    postgres: include_str!("cost_limit_changes.sql"),
};

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "model_egress_ledger",
    sqlite: concat!(
        "PRAGMA user_version = 2;\n",
        include_str!("ledger.sql"),
        include_str!("provider_days.sql"),
        include_str!("cost_limit_changes.sql")
    ),
    postgres: concat!(
        include_str!("ledger.sql"),
        include_str!("provider_days.sql"),
        include_str!("cost_limit_changes.sql")
    ),
    steps: &[TO_SECOND],
};

const PROVIDER_DAYS: &str = include_str!("provider_days.sql");

const COLUMNS: &str = "request_id, seq, store_incarnation, conversation_id, turn_id, run_epoch, provider_request_id,
  organization_id, owning_group_id, initiator_id, origin_kind, payer_kind, payer_id, payer_fallback, provider, model,
  uncached_input, output, reasoning, cache_read, cache_write_5m, cache_write_30m, cache_write_1h, cache_write_12h,
  unsplit_input, unsplit_ceiling, server_tool_uses, cost_micros, reserved_micros, price_version, outcome,
  admitted_at_ms, settled_at_ms";

pub struct SqlLedger {
    store: SqlStore,
    holder: String,
    #[cfg(feature = "contract-tests")]
    clock: std::sync::Mutex<Option<u64>>,
}

impl SqlLedger {
    pub(crate) fn new(store: SqlStore) -> Self {
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).expect("the operating system gives random bytes");
        Self {
            store,
            holder: random.iter().map(|byte| format!("{byte:02x}")).collect(),
            #[cfg(feature = "contract-tests")]
            clock: std::sync::Mutex::new(None),
        }
    }

    #[cfg(feature = "contract-tests")]
    pub fn set_store_clock(&self, at_ms: Option<u64>) {
        *self
            .clock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = at_ms;
    }

    fn now(&self, tx: &mut dyn Tx) -> Result<u64, SqlError> {
        #[cfg(feature = "contract-tests")]
        if let Some(at) = *self
            .clock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
        {
            return Ok(at);
        }
        match tx.dialect() {
            Dialect::Sqlite => Ok(now_ms()),
            Dialect::Postgres => tx
                .query_one(
                    "SELECT (extract(epoch FROM clock_timestamp()) * 1000)::bigint",
                    params![],
                )?
                .get(0),
        }
    }

    async fn blocking<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&Self) -> Result<T, EgressStoreError> + Send + 'static,
    ) -> Result<T, EgressStoreError> {
        let ledger = Arc::clone(self);
        tokio::task::spawn_blocking(move || work(&ledger))
            .await
            .map_err(|error| EgressStoreError::Unavailable(error.to_string()))?
    }
}

#[derive(Clone)]
pub struct Ledger(pub(crate) Arc<SqlLedger>);

impl Ledger {
    pub fn over(store: SqlStore) -> Self {
        Self(Arc::new(SqlLedger::new(store)))
    }

    pub fn retrofitted(store: SqlStore) -> Result<Self, SqlError> {
        store.write(|tx| tx.execute_batch(PROVIDER_DAYS))?;
        Ok(Self::over(store))
    }
}

impl Ledger {
    #[cfg(feature = "contract-tests")]
    pub fn set_store_clock(&self, at_ms: Option<u64>) {
        self.0.set_store_clock(at_ms);
    }
}

fn failed(error: SqlError) -> EgressStoreError {
    match error {
        SqlError::Conversion(detail) | SqlError::Invalid(detail) | SqlError::Constraint(detail) => {
            EgressStoreError::Corrupt(detail)
        }
        other => EgressStoreError::Unavailable(other.to_string()),
    }
}

impl From<SqlError> for EgressStoreError {
    fn from(error: SqlError) -> Self {
        failed(error)
    }
}

fn corrupt(what: &str) -> EgressStoreError {
    EgressStoreError::Corrupt(what.to_owned())
}

fn provider_text(provider: EgressProvider) -> &'static str {
    match provider {
        EgressProvider::Anthropic => "anthropic",
        EgressProvider::Openai => "openai",
    }
}

fn provider_of(text: &str) -> Option<EgressProvider> {
    match text {
        "anthropic" => Some(EgressProvider::Anthropic),
        "openai" => Some(EgressProvider::Openai),
        _ => None,
    }
}

fn origin_text(kind: OriginKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn origin_of(text: &str) -> Option<OriginKind> {
    serde_json::from_value(serde_json::Value::String(text.to_owned())).ok()
}

fn payer_kind_text(kind: PayerKind) -> &'static str {
    match kind {
        PayerKind::Team => "team",
        PayerKind::Organization => "organization",
    }
}

fn payer_kind_of(text: &str) -> Option<PayerKind> {
    match text {
        "team" => Some(PayerKind::Team),
        "organization" => Some(PayerKind::Organization),
        _ => None,
    }
}

fn scope_id<'a>(scope: &'a BudgetScope, organization: &'a str) -> &'a str {
    scope.id(organization)
}

fn limit_id(scope: &BudgetScope) -> &str {
    match scope {
        BudgetScope::Organization => "",
        BudgetScope::Team(id) | BudgetScope::Person(id) => id,
    }
}

fn last_day_in(tx: &mut dyn Tx, days: &PayerDays) -> Result<Option<UtcDay>, EgressStoreError> {
    let last: Option<String> = tx
        .query_one(
            "SELECT MAX(day) FROM provider_days
             WHERE organization_id = ?1 AND payer_kind = ?2 AND payer_id = ?3 AND provider = ?4",
            params![
                days.organization.clone(),
                payer_kind_text(days.payer_kind),
                days.payer_group.clone(),
                provider_text(days.provider)
            ],
        )?
        .get(0)?;
    last.map(|day| UtcDay::parse(&day).ok_or_else(|| corrupt("a reconciled day")))
        .transpose()
}

fn micros(value: i64) -> Result<CostMicros, EgressStoreError> {
    CostMicros::new(value).ok_or_else(|| corrupt("a negative cost"))
}

fn as_i64(value: u64) -> Result<i64, EgressStoreError> {
    i64::try_from(value).map_err(|_| corrupt("a count above i64"))
}

fn optional(value: Option<u64>) -> Result<Option<i64>, EgressStoreError> {
    value.map(as_i64).transpose()
}

#[derive(serde::Serialize, serde::Deserialize)]
struct PermitClaim {
    store: String,
    conversation: String,
    turn: String,
    run_epoch: u64,
    organization: String,
    owning_group: String,
    initiator: String,
    origin_kind: OriginKind,
    payer: Payer,
    provider: EgressProvider,
    model: String,
    price_version: String,
}

impl PermitClaim {
    fn of(request: &AdmitRequest) -> Self {
        let attribution = &request.attribution;
        Self {
            store: request.run.store.to_string(),
            conversation: request.run.conversation.clone(),
            turn: request.run.turn.clone(),
            run_epoch: request.run.run_epoch.get(),
            organization: attribution.organization.clone(),
            owning_group: attribution.owning_group.clone(),
            initiator: attribution.initiator.clone(),
            origin_kind: attribution.origin_kind,
            payer: attribution.payer.clone(),
            provider: attribution.provider,
            model: attribution.model.clone(),
            price_version: attribution.price_version.clone(),
        }
    }

    fn forfeit(
        self,
        request: RequestId,
        reserved: CostMicros,
    ) -> Result<LedgerRow, EgressStoreError> {
        let run = RunRef {
            store: StoreIncarnation::parse(&self.store).map_err(|_| corrupt("a permit's store"))?,
            conversation: self.conversation,
            turn: self.turn,
            run_epoch: Epoch::new(self.run_epoch).map_err(|_| corrupt("a permit's epoch"))?,
        };
        let attribution = Attribution {
            organization: self.organization,
            owning_group: self.owning_group,
            initiator: self.initiator,
            origin_kind: self.origin_kind,
            payer: self.payer,
            provider: self.provider,
            model: self.model,
            price_version: self.price_version,
        };
        Ok(attribution.row(
            request,
            &run,
            RowEnd {
                outcome: LedgerOutcome::Forfeit,
                usage: None,
                cost: reserved,
                reserved,
                provider_request_id: None,
            },
        ))
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct PermitAccount {
    kind: String,
    id: String,
    period: String,
    start: u64,
}

fn account_keys(request: &AdmitRequest, now: u64) -> Vec<(BudgetScope, String, PeriodKey)> {
    let mut keys = Vec::new();
    for scope in request.scopes() {
        for period in LimitPeriod::ALL {
            let id = scope_id(&scope, &request.accounts.organization).to_owned();
            keys.push((scope.clone(), id, period.key(now)));
        }
    }
    keys.sort_by(|left, right| {
        (
            left.0.kind(),
            &left.1,
            left.2.period.as_str(),
            left.2.start_ms,
        )
            .cmp(&(
                right.0.kind(),
                &right.1,
                right.2.period.as_str(),
                right.2.start_ms,
            ))
    });
    keys
}

impl SqlLedger {
    fn next_seq(tx: &mut dyn Tx) -> Result<i64, SqlError> {
        tx.query_one(
            "UPDATE ledger_sequence SET seq = seq + 1 WHERE singleton RETURNING seq",
            params![],
        )?
        .get(0)
    }

    fn insert_row(
        tx: &mut dyn Tx,
        row: &LedgerRow,
        seq: i64,
        admitted_at: u64,
        settled_at: u64,
    ) -> Result<(), EgressStoreError> {
        let usage = row.usage;
        let count = |pick: fn(&TokenUsage) -> u64| optional(usage.as_ref().map(pick));
        tx.execute(
            &format!(
                "INSERT INTO model_usage({COLUMNS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,
                 ?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32,?33)"
            ),
            params![
                row.request_id.to_string(),
                seq,
                row.run.store.to_string(),
                row.run.conversation,
                row.run.turn,
                as_i64(row.run.run_epoch.get())?,
                row.provider_request_id,
                row.organization,
                row.owning_group,
                row.initiator,
                origin_text(row.origin_kind),
                payer_kind_text(row.payer.kind),
                row.payer.group,
                row.payer.fallback,
                provider_text(row.provider),
                row.model,
                count(|usage| usage.uncached_input)?,
                count(|usage| usage.output)?,
                count(|usage| usage.reasoning)?,
                count(|usage| usage.cache_read)?,
                count(|usage| usage.cache_write[CacheTtl::M5.index()])?,
                count(|usage| usage.cache_write[CacheTtl::M30.index()])?,
                count(|usage| usage.cache_write[CacheTtl::H1.index()])?,
                count(|usage| usage.cache_write[CacheTtl::H12.index()])?,
                count(|usage| usage.unsplit_input)?,
                usage.and_then(|usage| usage.unsplit_ceiling).map(|bucket| bucket.as_str().to_owned()),
                count(|usage| usage.server_tool_uses)?,
                row.cost.get(),
                row.reserved.get(),
                row.price_version,
                row.outcome.as_str().to_owned(),
                as_i64(admitted_at)?,
                as_i64(settled_at)?,
            ],
        )?;
        Ok(())
    }

    fn read_row(found: &Row) -> Result<LedgerRow, EgressStoreError> {
        let text = |index| found.get::<String>(index).map_err(failed);
        let count = |index| -> Result<Option<u64>, EgressStoreError> {
            found
                .get::<Option<i64>>(index)?
                .map(|value| u64::try_from(value).map_err(|_| corrupt("a negative count")))
                .transpose()
        };
        let usage = match count(16)? {
            None => None,
            Some(uncached_input) => Some(TokenUsage {
                uncached_input,
                output: count(17)?.unwrap_or(0),
                reasoning: count(18)?.unwrap_or(0),
                cache_read: count(19)?.unwrap_or(0),
                cache_write: [
                    count(20)?.unwrap_or(0),
                    count(21)?.unwrap_or(0),
                    count(22)?.unwrap_or(0),
                    count(23)?.unwrap_or(0),
                ],
                unsplit_input: count(24)?.unwrap_or(0),
                unsplit_ceiling: found
                    .get::<Option<String>>(25)?
                    .map(|text| {
                        InputBucket::parse(&text).ok_or_else(|| corrupt("an unsplit ceiling"))
                    })
                    .transpose()?,
                server_tool_uses: count(26)?.unwrap_or(0),
            }),
        };
        let epoch: i64 = found.get(5)?;
        Ok(LedgerRow {
            request_id: RequestId::parse(&text(0)?).ok_or_else(|| corrupt("a request id"))?,
            run: RunRef {
                store: StoreIncarnation::parse(&text(2)?)
                    .map_err(|_| corrupt("a store incarnation"))?,
                conversation: text(3)?,
                turn: text(4)?,
                run_epoch: u64::try_from(epoch)
                    .ok()
                    .and_then(|epoch| Epoch::new(epoch).ok())
                    .ok_or_else(|| corrupt("a run epoch"))?,
            },
            provider_request_id: found.get(6)?,
            organization: text(7)?,
            owning_group: text(8)?,
            initiator: text(9)?,
            origin_kind: origin_of(&text(10)?).ok_or_else(|| corrupt("an origin kind"))?,
            payer: Payer {
                kind: payer_kind_of(&text(11)?).ok_or_else(|| corrupt("a payer kind"))?,
                group: text(12)?,
                fallback: found.get(13)?,
            },
            provider: provider_of(&text(14)?).ok_or_else(|| corrupt("a provider"))?,
            model: text(15)?,
            usage,
            cost: micros(found.get(27)?)?,
            reserved: micros(found.get(28)?)?,
            price_version: text(29)?,
            outcome: LedgerOutcome::parse(&text(30)?).ok_or_else(|| corrupt("an outcome"))?,
            admitted_at_ms: u64::try_from(found.get::<i64>(31)?).map_err(|_| corrupt("a time"))?,
            settled_at_ms: found
                .get::<Option<i64>>(32)?
                .map(|at| u64::try_from(at).map_err(|_| corrupt("a time")))
                .transpose()?,
        })
    }

    fn holding(&self, tx: &mut dyn Tx, now: u64) -> Result<(), EgressStoreError> {
        let sql = match tx.dialect() {
            Dialect::Sqlite => "SELECT holder, until_ms FROM egress_holder WHERE singleton",
            Dialect::Postgres => {
                "SELECT holder, until_ms FROM egress_holder WHERE singleton FOR SHARE"
            }
        };
        let found = tx.query_one(sql, params![])?;
        let holder: String = found.get(0)?;
        let until: i64 = found.get(1)?;
        if holder == self.holder && until > as_i64(now)? {
            Ok(())
        } else {
            Err(EgressStoreError::NotHolder)
        }
    }

    fn hold_now(&self, ttl_ms: u64) -> Result<Held, EgressStoreError> {
        self.store.write(|tx| {
            let now = self.now(tx)?;
            let sql = match tx.dialect() {
                Dialect::Sqlite => "SELECT holder, until_ms FROM egress_holder WHERE singleton",
                Dialect::Postgres => {
                    "SELECT holder, until_ms FROM egress_holder WHERE singleton FOR UPDATE"
                }
            };
            let found = tx.query_one(sql, params![])?;
            let holder: String = found.get(0)?;
            let until = u64::try_from(found.get::<i64>(1)?).map_err(|_| corrupt("a hold"))?;
            match (holder == self.holder, until > now) {
                (false, true) => return Ok(Held::Busy { until_ms: until }),
                (true, false) => return Ok(Held::Lapsed),
                _ => {}
            }
            let until = now.saturating_add(ttl_ms);
            tx.execute(
                "UPDATE egress_holder SET holder = ?1, until_ms = ?2 WHERE singleton",
                params![self.holder.clone(), as_i64(until)?],
            )?;
            Ok(Held::Holding { until_ms: until })
        })
    }

    fn admit_now(&self, request: &AdmitRequest) -> Result<Admission, EgressStoreError> {
        self.store.write(|tx| {
            let now = self.now(tx)?;
            self.holding(tx, now)?;
            let run = &request.run;
            if revoked(tx, &request.run)? {
                return Ok(Admission::Revoked);
            }
            let lock = match tx.dialect() {
                Dialect::Sqlite => "",
                Dialect::Postgres => " FOR UPDATE",
            };
            let keys = account_keys(request, now);
            let mut held = Vec::new();
            for (scope, id, key) in &keys {
                tx.execute(
                    "INSERT INTO budget_accounts(scope_kind, scope_id, period_kind, period_start, settled_micros, reserved_micros, version)
                     VALUES (?1, ?2, ?3, ?4, 0, 0, 0) ON CONFLICT DO NOTHING",
                    params![scope.kind(), id, key.period.as_str(), as_i64(key.start_ms)?],
                )?;
                let found = tx.query_one(
                    &format!(
                        "SELECT settled_micros, reserved_micros FROM budget_accounts
                         WHERE scope_kind = ?1 AND scope_id = ?2 AND period_kind = ?3 AND period_start = ?4{lock}"
                    ),
                    params![scope.kind(), id, key.period.as_str(), as_i64(key.start_ms)?],
                )?;
                held.push((scope.clone(), id.clone(), *key, found.get::<i64>(0)?, found.get::<i64>(1)?));
            }
            for (scope, _, key, settled, reserved) in &held {
                let limit = tx.query_opt(
                    "SELECT limit_micros FROM cost_limits WHERE scope_kind = ?1 AND scope_id = ?2 AND period_kind = ?3",
                    params![scope.kind(), limit_id(scope), key.period.as_str()],
                )?;
                let Some(limit) = limit else { continue };
                let limit: i64 = limit.get(0)?;
                let wanted = settled
                    .checked_add(*reserved)
                    .and_then(|sum| sum.checked_add(request.reserve.get()));
                if wanted.is_some_and(|wanted| wanted <= limit) {
                    continue;
                }
                let end = key.end_ms();
                tx.execute(
                    "INSERT INTO budget_refusals(store_incarnation, conversation_id, turn_id, scope_kind, scope_id,
                       period_kind, period_end_ms, at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                     ON CONFLICT (store_incarnation, conversation_id, turn_id) DO UPDATE SET
                       scope_kind = excluded.scope_kind, scope_id = excluded.scope_id,
                       period_kind = excluded.period_kind, period_end_ms = excluded.period_end_ms, at_ms = excluded.at_ms",
                    params![
                        run.store.to_string(),
                        run.conversation,
                        run.turn,
                        scope.kind(),
                        limit_id(scope),
                        key.period.as_str(),
                        as_i64(end)?,
                        as_i64(now)?,
                    ],
                )?;
                let row = request.attribution.row(
                    request.request,
                    run,
                    RowEnd {
                        outcome: LedgerOutcome::RefusedBudget,
                        usage: None,
                        cost: CostMicros::ZERO,
                        reserved: request.reserve,
                        provider_request_id: None,
                    },
                );
                if tx
                    .query_opt("SELECT 1 FROM model_usage WHERE request_id = ?1", params![request.request.to_string()])?
                    .is_none()
                {
                    let seq = Self::next_seq(tx)?;
                    Self::insert_row(tx, &row, seq, now, now)?;
                }
                return Ok(Admission::Refused {
                    scope: scope.clone(),
                    period: key.period,
                    period_end_ms: end,
                });
            }
            let accounts: Vec<PermitAccount> = held
                .iter()
                .map(|(scope, id, key, _, _)| PermitAccount {
                    kind: scope.kind().to_owned(),
                    id: id.clone(),
                    period: key.period.as_str().to_owned(),
                    start: key.start_ms,
                })
                .collect();
            let open = tx
                .query_opt("SELECT 1 FROM budget_permits WHERE request_id = ?1", params![request.request.to_string()])?
                .is_some();
            let inserted = if open {
                0
            } else {
                let seq = Self::next_seq(tx)?;
                tx.execute(
                "INSERT INTO budget_permits(request_id, seq, accounts, reserved_micros, admitted_at_ms, holder, claim)
                 VALUES (?1, ?7, ?2, ?3, ?4, ?5, ?6)",
                params![
                    request.request.to_string(),
                    serde_json::to_string(&accounts).map_err(|_| corrupt("a permit"))?,
                    request.reserve.get(),
                    as_i64(now)?,
                    self.holder.clone(),
                    serde_json::to_string(&PermitClaim::of(request)).map_err(|_| corrupt("a permit"))?,
                    seq,
                ],
            )?
            };
            if inserted == 1 {
                for (scope, id, key, _, _) in &held {
                    tx.execute(
                        "UPDATE budget_accounts SET reserved_micros = reserved_micros + ?5
                         WHERE scope_kind = ?1 AND scope_id = ?2 AND period_kind = ?3 AND period_start = ?4",
                        params![scope.kind(), id, key.period.as_str(), as_i64(key.start_ms)?, request.reserve.get()],
                    )?;
                }
            }
            Ok(Admission::Admitted {
                periods: held
                    .into_iter()
                    .map(|(scope, _, key, _, _)| (scope, key))
                    .collect(),
            })
        })
    }

    fn settle_now(&self, row: &LedgerRow) -> Result<(), EgressStoreError> {
        self.store.write(|tx| {
            let now = self.now(tx)?;
            self.holding(tx, now)?;
            let request = row.request_id.to_string();
            if tx
                .query_opt("SELECT 1 FROM model_usage WHERE request_id = ?1", params![request])?
                .is_some()
            {
                return Ok(());
            }
            let permit = tx.query_opt(
                "SELECT accounts, reserved_micros, admitted_at_ms, seq FROM budget_permits WHERE request_id = ?1",
                params![request],
            )?;
            let (seq, admitted_at) = match permit {
                None if row.cost != CostMicros::ZERO => {
                    return Err(corrupt("a ledger row with a cost and no permit"));
                }
                None => (Self::next_seq(tx)?, now),
                Some(permit) => {
                    let accounts: Vec<PermitAccount> =
                        serde_json::from_str(&permit.get::<String>(0)?).map_err(|_| corrupt("a permit"))?;
                    let reserved: i64 = permit.get(1)?;
                    for account in accounts {
                        tx.execute(
                            "UPDATE budget_accounts SET reserved_micros = reserved_micros - ?5, settled_micros = settled_micros + ?6
                             WHERE scope_kind = ?1 AND scope_id = ?2 AND period_kind = ?3 AND period_start = ?4",
                            params![account.kind, account.id, account.period, as_i64(account.start)?, reserved, row.cost.get()],
                        )?;
                    }
                    tx.execute("DELETE FROM budget_permits WHERE request_id = ?1", params![request])?;
                    (
                        permit.get::<i64>(3)?,
                        u64::try_from(permit.get::<i64>(2)?).map_err(|_| corrupt("a time"))?,
                    )
                }
            };
            Self::insert_row(tx, row, seq, admitted_at, now)
        })
    }

    fn reconcile_now(&self) -> Result<u64, EgressStoreError> {
        self.store.write(|tx| {
            let now = self.now(tx)?;
            self.holding(tx, now)
        })?;
        let left = self.store.read(|tx| {
            let mut left = Vec::new();
            for found in tx.query(
                "SELECT request_id, reserved_micros, claim FROM budget_permits WHERE holder <> ?1 ORDER BY request_id",
                params![self.holder.clone()],
            )? {
                left.push((found.get::<String>(0)?, found.get::<i64>(1)?, found.get::<String>(2)?));
            }
            Ok::<_, EgressStoreError>(left)
        })?;
        let mut forfeited = 0;
        for (request, reserved, claim) in left {
            let request =
                RequestId::parse(&request).ok_or_else(|| corrupt("a permit's request id"))?;
            let claim: PermitClaim =
                serde_json::from_str(&claim).map_err(|_| corrupt("a permit's claim"))?;
            self.settle_now(&claim.forfeit(request, micros(reserved)?)?)?;
            forfeited += 1;
        }
        Ok(forfeited)
    }

    fn rows_now(&self, query: &RowQuery) -> Result<RowPage, EgressStoreError> {
        let after: i64 = match &query.cursor {
            None => 0,
            Some(cursor) => cursor.parse().map_err(|_| corrupt("a cursor"))?,
        };
        let limit = i64::from(query.limit.clamp(1, 500));
        self.store.read(|tx| {
            let horizon: Option<i64> = tx
                .query_one("SELECT MIN(seq) FROM budget_permits", params![])?
                .get(0)?;
            let found = Self::matching(tx, query, after, horizon.unwrap_or(i64::MAX), limit + 1)?;
            let more = found.len() as i64 > limit;
            let mut rows = Vec::new();
            let mut last = after;
            for each in found.iter().take(limit as usize) {
                last = each.get(1)?;
                rows.push(Self::read_row(each)?);
            }
            let held_back = !more
                && last > after
                && horizon.is_some()
                && !Self::matching(tx, query, last, i64::MAX, 1)?.is_empty();
            Ok(RowPage {
                rows,
                next: (more || held_back).then(|| last.to_string()),
            })
        })
    }

    fn matching(
        tx: &mut dyn Tx,
        query: &RowQuery,
        after: i64,
        before: i64,
        limit: i64,
    ) -> Result<Vec<Row>, EgressStoreError> {
        Ok(tx.query(
            &format!(
                "SELECT {COLUMNS} FROM model_usage WHERE seq > ?1 AND seq < ?8 AND admitted_at_ms >= ?2 AND admitted_at_ms < ?3
                   AND (CAST(?4 AS TEXT) IS NULL OR conversation_id = CAST(?4 AS TEXT))
                   AND (CAST(?6 AS TEXT) IS NULL OR owning_group_id = CAST(?6 AS TEXT))
                   AND (CAST(?7 AS TEXT) IS NULL OR organization_id = CAST(?7 AS TEXT))
                   ORDER BY seq LIMIT ?5"
            ),
            params![
                after,
                as_i64(query.from_ms)?,
                as_i64(query.to_ms)?,
                query.conversation,
                limit,
                query.owning_group,
                query.organization,
                before
            ],
        )?)
    }

    fn summary_now(
        &self,
        window: &UsageWindow,
        by: &UsageGrouping,
    ) -> Result<UsageTotals, EgressStoreError> {
        let (key, team) = match by {
            UsageGrouping::Organization => ("organization_id", None),
            UsageGrouping::Team => ("owning_group_id", None),
            UsageGrouping::Person { team } => ("initiator_id", team.clone()),
        };
        const SUMS: &str = "CAST(COALESCE(SUM(cost_micros), 0) AS BIGINT), COUNT(*),
            COUNT(DISTINCT store_incarnation || '/' || conversation_id || '/' || turn_id),
            COUNT(DISTINCT conversation_id)";
        let charged = format!(
            "organization_id = ?1 AND admitted_at_ms >= ?2 AND admitted_at_ms < ?3
             AND (CAST(?4 AS TEXT) IS NULL OR owning_group_id = CAST(?4 AS TEXT))
             AND outcome IN ({})",
            LedgerOutcome::ALL
                .into_iter()
                .filter(|outcome| outcome.charged())
                .map(|outcome| format!("'{}'", outcome.as_str()))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let total = |found: &Row, key: String| -> Result<UsageTotal, EgressStoreError> {
            let count = |at: usize| -> Result<u64, EgressStoreError> {
                u64::try_from(found.get::<i64>(at)?).map_err(|_| corrupt("a usage count"))
            };
            Ok(UsageTotal {
                key,
                cost: micros(found.get(2)?)?,
                requests: count(3)?,
                turns: count(4)?,
                conversations: count(5)?,
            })
        };
        self.store.read(|tx| {
            let as_of_ms = self.now(tx)?;
            let found = tx.query(
                &format!(
                    "SELECT 0, {key}, {SUMS} FROM model_usage WHERE {charged} GROUP BY {key}
                     UNION ALL
                     SELECT 1, '', {SUMS} FROM model_usage WHERE {charged}"
                ),
                params![
                    window.organization.clone(),
                    as_i64(window.from_ms)?,
                    as_i64(window.to_ms)?,
                    team
                ],
            )?;
            let mut rows = Vec::new();
            let mut whole = None;
            for each in &found {
                if each.get::<i64>(0)? == 0 {
                    rows.push(total(each, each.get(1)?)?);
                } else {
                    whole = Some(total(each, String::new())?);
                }
            }
            rows.sort_by(|left, right| left.key.cmp(&right.key));
            let total = whole.ok_or_else(|| corrupt("a usage total"))?;
            let (from, to) = (
                UtcDay::containing(window.from_ms).to_string(),
                UtcDay::containing(window.to_ms).to_string(),
            );
            let unattributed = micros(
                tx.query_one(
                    "SELECT CAST(COALESCE(SUM(unattributed_micros), 0) AS BIGINT) FROM provider_days
                     WHERE organization_id = ?1 AND day >= ?2 AND day < ?3",
                    params![window.organization.clone(), from, to],
                )?
                .get(0)?,
            )?;
            let mut reconciled_through = None;
            for payer in &window.payers {
                let Some(last) = last_day_in(tx, payer)? else {
                    reconciled_through = None;
                    break;
                };
                reconciled_through =
                    Some(reconciled_through.map_or(last, |through: UtcDay| through.min(last)));
            }
            Ok(UsageTotals {
                rows,
                total,
                as_of_ms,
                reconciled_through,
                unattributed,
            })
        })
    }

    fn last_day_now(&self, days: &PayerDays) -> Result<Option<UtcDay>, EgressStoreError> {
        self.store.read(|tx| last_day_in(tx, days))
    }

    fn first_day_now(
        &self,
        days: &PayerDays,
        proposed: UtcDay,
    ) -> Result<UtcDay, EgressStoreError> {
        self.store.write(|tx| {
            let key = params![
                days.organization.clone(),
                payer_kind_text(days.payer_kind),
                days.payer_group.clone(),
                provider_text(days.provider)
            ];
            tx.execute(
                "INSERT INTO provider_day_starts(organization_id, payer_kind, payer_id, provider, first_day)
                 VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING",
                params![
                    days.organization.clone(),
                    payer_kind_text(days.payer_kind),
                    days.payer_group.clone(),
                    provider_text(days.provider),
                    proposed.to_string()
                ],
            )?;
            let first: String = tx
                .query_one(
                    "SELECT first_day FROM provider_day_starts
                     WHERE organization_id = ?1 AND payer_kind = ?2 AND payer_id = ?3 AND provider = ?4",
                    key,
                )?
                .get(0)?;
            UtcDay::parse(&first).ok_or_else(|| corrupt("a first day"))
        })
    }

    fn record_day_now(
        &self,
        days: &PayerDays,
        day: UtcDay,
        provider: CostMicros,
    ) -> Result<DayRecorded, EgressStoreError> {
        self.store.write(|tx| {
            let now = self.now(tx)?;
            let (from, to) = (as_i64(day.start_ms())?, as_i64(day.end_ms())?);
            if now < day.end_ms() {
                return Ok(DayRecorded::Open);
            }
            let before = match last_day_in(tx, days)? {
                Some(last) if day <= last => return Ok(DayRecorded::Already),
                Some(last) if day != last.next() => return Ok(DayRecorded::Ahead),
                Some(last) => {
                    let found = tx.query_one(
                        "SELECT carried_micros FROM provider_days
                         WHERE organization_id = ?1 AND payer_kind = ?2 AND payer_id = ?3 AND provider = ?4 AND day = ?5",
                        params![
                            days.organization.clone(),
                            payer_kind_text(days.payer_kind),
                            days.payer_group.clone(),
                            provider_text(days.provider),
                            last.to_string()
                        ],
                    )?;
                    micros(found.get(0)?)?
                }
                None => {
                    let first: Option<String> = tx
                        .query_opt(
                            "SELECT first_day FROM provider_day_starts
                             WHERE organization_id = ?1 AND payer_kind = ?2 AND payer_id = ?3 AND provider = ?4",
                            params![
                                days.organization.clone(),
                                payer_kind_text(days.payer_kind),
                                days.payer_group.clone(),
                                provider_text(days.provider)
                            ],
                        )?
                        .map(|found| found.get(0))
                        .transpose()?;
                    if first.is_some_and(|first| first != day.to_string()) {
                        return Ok(DayRecorded::Ahead);
                    }
                    CostMicros::ZERO
                }
            };
            if tx
                .query_opt(
                    "SELECT 1 FROM budget_permits WHERE admitted_at_ms >= ?1 AND admitted_at_ms < ?2 LIMIT 1",
                    params![from, to],
                )?
                .is_some()
            {
                return Ok(DayRecorded::Open);
            }
            let (kind, provider_name) = (payer_kind_text(days.payer_kind), provider_text(days.provider));
            let ledger = micros(
                tx.query_one(
                    "SELECT CAST(COALESCE(SUM(cost_micros), 0) AS BIGINT) FROM model_usage
                     WHERE organization_id = ?1 AND payer_kind = ?2 AND payer_id = ?3 AND provider = ?4
                       AND admitted_at_ms >= ?5 AND admitted_at_ms < ?6",
                    params![days.organization.clone(), kind, days.payer_group.clone(), provider_name, from, to],
                )?
                .get(0)?,
            )?;
            let explained = ledger
                .checked_add(before)
                .ok_or_else(|| corrupt("a reconciled day"))?;
            let unattributed = provider.over(explained);
            let carried = explained.over(provider).min(ledger);
            let landed = tx.execute(
                "INSERT INTO provider_days(organization_id, payer_kind, payer_id, provider, day,
                   provider_micros, ledger_micros, unattributed_micros, carried_micros, checked_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) ON CONFLICT DO NOTHING",
                params![
                    days.organization.clone(),
                    kind,
                    days.payer_group.clone(),
                    provider_name,
                    day.to_string(),
                    provider.get(),
                    ledger.get(),
                    unattributed.get(),
                    carried.get(),
                    as_i64(now)?
                ],
            )?;
            if landed == 0 {
                return Ok(DayRecorded::Already);
            }
            if unattributed != CostMicros::ZERO {
                let scope = BudgetScope::Organization;
                let id = scope_id(&scope, &days.organization).to_owned();
                for period in LimitPeriod::ALL {
                    let key = period.key(now);
                    tx.execute(
                        "INSERT INTO budget_accounts(scope_kind, scope_id, period_kind, period_start, settled_micros, reserved_micros, version)
                         VALUES (?1, ?2, ?3, ?4, 0, 0, 0) ON CONFLICT DO NOTHING",
                        params![scope.kind(), id.clone(), key.period.as_str(), as_i64(key.start_ms)?],
                    )?;
                    tx.execute(
                        "UPDATE budget_accounts SET settled_micros = settled_micros + ?5
                         WHERE scope_kind = ?1 AND scope_id = ?2 AND period_kind = ?3 AND period_start = ?4",
                        params![scope.kind(), id.clone(), key.period.as_str(), as_i64(key.start_ms)?, unattributed.get()],
                    )?;
                }
            }
            Ok(DayRecorded::Written(DayRecord {
                provider,
                ledger,
                unattributed,
            }))
        })
    }

    fn accounts_now(&self, current: bool) -> Result<AccountsAt, EgressStoreError> {
        self.store.read(|tx| {
            let now = self.now(tx)?;
            let mut accounts = Vec::new();
            let (day, month) = if current {
                (
                    as_i64(LimitPeriod::Day.key(now).start_ms)?,
                    as_i64(LimitPeriod::Month.key(now).start_ms)?,
                )
            } else {
                (-1, -1)
            };
            for found in tx.query(
                "SELECT scope_kind, scope_id, period_kind, period_start, settled_micros, reserved_micros
                 FROM budget_accounts
                 WHERE CAST(?1 AS BIGINT) < 0 OR (period_kind = 'day' AND period_start = CAST(?1 AS BIGINT)) OR (period_kind = 'month' AND period_start = CAST(?2 AS BIGINT))
                 ORDER BY scope_kind, scope_id, period_kind, period_start",
                params![day, month],
            )? {
                let kind: String = found.get(0)?;
                let period = LimitPeriod::parse(&found.get::<String>(2)?).ok_or_else(|| corrupt("a period"))?;
                accounts.push(AccountSpend {
                    scope: BudgetScope::from_parts(&kind, found.get(1)?).ok_or_else(|| corrupt("a scope"))?,
                    period: PeriodKey {
                        period,
                        start_ms: u64::try_from(found.get::<i64>(3)?).map_err(|_| corrupt("a period start"))?,
                    },
                    settled: micros(found.get(4)?)?,
                    reserved: micros(found.get(5)?)?,
                });
            }
            Ok(AccountsAt { now_ms: now, accounts })
        })
    }

    fn revision(tx: &mut dyn Tx) -> Result<u64, EgressStoreError> {
        let revision: i64 = tx
            .query_one(
                "SELECT revision FROM limits_revision WHERE singleton",
                params![],
            )?
            .get(0)?;
        u64::try_from(revision).map_err(|_| corrupt("a limits revision"))
    }

    fn locked_revision(tx: &mut dyn Tx) -> Result<u64, EgressStoreError> {
        let sql = match tx.dialect() {
            Dialect::Sqlite => "SELECT revision FROM limits_revision WHERE singleton",
            Dialect::Postgres => "SELECT revision FROM limits_revision WHERE singleton FOR UPDATE",
        };
        let revision: i64 = tx.query_one(sql, params![])?.get(0)?;
        u64::try_from(revision).map_err(|_| corrupt("a limits revision"))
    }

    fn replay(
        tx: &mut dyn Tx,
        request: &str,
        fingerprint: &str,
    ) -> Result<Option<LimitApplied>, EgressStoreError> {
        let Some(done) = tx.query_opt(
            "SELECT revision, command FROM limit_requests WHERE request_id = ?1",
            params![request],
        )?
        else {
            return Ok(None);
        };
        let revision: i64 = done.get(0)?;
        let command: String = done.get(1)?;
        let matches = command == fingerprint
            || (crate::domain::legacy_app_fingerprint_matches(&command, fingerprint)
                && tx
                    .query_opt(
                        "SELECT 1 FROM cost_limit_changes WHERE request_id = ?1",
                        params![request],
                    )?
                    .is_none());
        if !matches {
            return Ok(Some(LimitApplied::Reused));
        }
        Ok(Some(LimitApplied::Applied {
            revision: u64::try_from(revision).map_err(|_| corrupt("a limits revision"))?,
        }))
    }

    fn change_limit(
        &self,
        request: &str,
        fingerprint: &str,
        expected: u64,
        change: impl FnOnce(&mut dyn Tx, u64, u64) -> Result<LimitChange, EgressStoreError>,
    ) -> Result<LimitApplied, EgressStoreError> {
        self.store.write(|tx| {
            let revision = Self::locked_revision(tx)?;
            if let Some(replayed) = Self::replay(tx, request, fingerprint)? {
                return Ok(replayed);
            }
            if revision != expected {
                return Ok(LimitApplied::Stale { revision });
            }
            let now = self.now(tx)?;
            let next = revision + 1;
            let (scope, period) = match change(tx, now, next)? {
                LimitChange::Changed(scope, period) => (scope, period),
                LimitChange::Full => return Ok(LimitApplied::Full),
                LimitChange::Absent => {
                    tx.execute(
                        "INSERT INTO limit_requests(request_id, revision, command) VALUES (?1, ?2, ?3)",
                        params![request, as_i64(revision)?, fingerprint],
                    )?;
                    return Ok(LimitApplied::Applied { revision });
                }
            };
            tx.execute(
                "UPDATE limits_revision SET revision = ?1 WHERE singleton",
                params![as_i64(next)?],
            )?;
            let bump = match scope {
                BudgetScope::Organization => {
                    "UPDATE budget_accounts SET version = version + 1 WHERE scope_kind = ?1 AND period_kind = ?3 AND ?2 = ''"
                }
                _ => {
                    "UPDATE budget_accounts SET version = version + 1 WHERE scope_kind = ?1 AND scope_id = ?2 AND period_kind = ?3"
                }
            };
            tx.execute(bump, params![scope.kind(), limit_id(&scope), period.as_str()])?;
            tx.execute(
                "INSERT INTO limit_requests(request_id, revision, command) VALUES (?1, ?2, ?3)",
                params![request, as_i64(next)?, fingerprint],
            )?;
            Ok(LimitApplied::Applied { revision: next })
        })
    }
}

#[async_trait]
impl UsageRead for Ledger {
    async fn rows(&self, query: &RowQuery) -> Result<RowPage, EgressStoreError> {
        let query = query.clone();
        self.0.blocking(move |ledger| ledger.rows_now(&query)).await
    }

    async fn accounts(&self) -> Result<AccountsAt, EgressStoreError> {
        self.0.blocking(|ledger| ledger.accounts_now(false)).await
    }

    async fn spend(&self) -> Result<AccountsAt, EgressStoreError> {
        self.0.blocking(|ledger| ledger.accounts_now(true)).await
    }
}

#[async_trait]
impl UsageQuery for Ledger {
    async fn summary(
        &self,
        window: &UsageWindow,
        by: &UsageGrouping,
    ) -> Result<UsageTotals, EgressStoreError> {
        let (window, by) = (window.clone(), by.clone());
        self.0
            .blocking(move |ledger| ledger.summary_now(&window, &by))
            .await
    }
}

#[async_trait]
impl ProviderDays for Ledger {
    async fn last_day(&self, days: &PayerDays) -> Result<Option<UtcDay>, EgressStoreError> {
        let days = days.clone();
        self.0
            .blocking(move |ledger| ledger.last_day_now(&days))
            .await
    }

    async fn first_day(
        &self,
        days: &PayerDays,
        proposed: UtcDay,
    ) -> Result<UtcDay, EgressStoreError> {
        let days = days.clone();
        self.0
            .blocking(move |ledger| ledger.first_day_now(&days, proposed))
            .await
    }

    async fn record(
        &self,
        days: &PayerDays,
        day: UtcDay,
        provider: CostMicros,
    ) -> Result<DayRecorded, EgressStoreError> {
        let days = days.clone();
        self.0
            .blocking(move |ledger| ledger.record_day_now(&days, day, provider))
            .await
    }
}

#[async_trait]
impl EgressStore for Ledger {
    async fn admit(&self, request: &AdmitRequest) -> Result<Admission, EgressStoreError> {
        let request = request.clone();
        self.0
            .blocking(move |ledger| ledger.admit_now(&request))
            .await
    }

    async fn settle(&self, row: &LedgerRow) -> Result<(), EgressStoreError> {
        let row = row.clone();
        self.0.blocking(move |ledger| ledger.settle_now(&row)).await
    }

    async fn hold(&self, ttl_ms: u64) -> Result<Held, EgressStoreError> {
        self.0.blocking(move |ledger| ledger.hold_now(ttl_ms)).await
    }

    async fn revoked(&self, run: &RunRef) -> Result<bool, EgressStoreError> {
        let run = run.clone();
        self.0
            .blocking(move |ledger| ledger.store.read(|tx| revoked(tx, &run)))
            .await
    }

    async fn reconcile(&self) -> Result<u64, EgressStoreError> {
        self.0.blocking(|ledger| ledger.reconcile_now()).await
    }
}

fn revoked(tx: &mut dyn Tx, run: &RunRef) -> Result<bool, EgressStoreError> {
    Ok(tx
        .query_opt(
            "SELECT 1 FROM turn_revocations WHERE store_incarnation = ?1 AND conversation_id = ?2
               AND turn_id = ?3 AND run_epoch = ?4",
            params![
                run.store.to_string(),
                run.conversation.clone(),
                run.turn.clone(),
                as_i64(run.run_epoch.get())?
            ],
        )?
        .is_some())
}

#[async_trait]
impl TurnRevocations for Ledger {
    async fn revoke(&self, run: &RunRef) -> Result<(), EgressStoreError> {
        let run = run.clone();
        self.0
            .blocking(move |ledger| {
                ledger.store.write(|tx| {
                    let now = ledger.now(tx)?;
                    tx.execute(
                        "INSERT INTO turn_revocations(store_incarnation, conversation_id, turn_id, run_epoch, at_ms)
                         VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING",
                        params![
                            run.store.to_string(),
                            run.conversation,
                            run.turn,
                            as_i64(run.run_epoch.get())?,
                            as_i64(now)?,
                        ],
                    )?;
                    Ok(())
                })
            })
            .await
    }

    async fn refusal(
        &self,
        store: &StoreIncarnation,
        conversation: &str,
        turn: &str,
    ) -> Result<Option<BudgetRefusal>, EgressStoreError> {
        let (store, conversation, turn) =
            (store.to_string(), conversation.to_owned(), turn.to_owned());
        self.0
            .blocking(move |ledger| {
                ledger.store.read(|tx| {
                    let Some(found) = tx.query_opt(
                        "SELECT scope_kind, scope_id, period_kind, period_end_ms FROM budget_refusals
                         WHERE store_incarnation = ?1 AND conversation_id = ?2 AND turn_id = ?3",
                        params![store, conversation, turn],
                    )?
                    else {
                        return Ok(None);
                    };
                    let kind: String = found.get(0)?;
                    Ok(Some(BudgetRefusal {
                        scope: BudgetScope::from_parts(&kind, found.get(1)?).ok_or_else(|| corrupt("a scope"))?,
                        period: LimitPeriod::parse(&found.get::<String>(2)?).ok_or_else(|| corrupt("a period"))?,
                        period_end_ms: u64::try_from(found.get::<i64>(3)?).map_err(|_| corrupt("a time"))?,
                    }))
                })
            })
            .await
    }
}

fn read_prior_limit(
    tx: &mut dyn Tx,
    scope: &BudgetScope,
    period: LimitPeriod,
) -> Result<Option<PriorCostLimit>, EgressStoreError> {
    let Some(found) = tx.query_opt(
        "SELECT limit_micros, set_by, set_at_ms, revision FROM cost_limits
         WHERE scope_kind = ?1 AND scope_id = ?2 AND period_kind = ?3",
        params![scope.kind(), limit_id(scope), period.as_str()],
    )?
    else {
        return Ok(None);
    };
    Ok(Some(PriorCostLimit {
        limit: micros(found.get(0)?)?,
        set_by: found.get(1)?,
        set_at_ms: u64::try_from(found.get::<i64>(2)?).map_err(|_| corrupt("a time"))?,
        revision: u64::try_from(found.get::<i64>(3)?).map_err(|_| corrupt("a limit revision"))?,
    }))
}

fn insert_limit_change(tx: &mut dyn Tx, change: &CostLimitChange) -> Result<(), EgressStoreError> {
    let (before_limit, before_set_by, before_set_at, before_revision) = match &change.before {
        Some(prior) => (
            Some(prior.limit.get()),
            Some(prior.set_by.as_str()),
            Some(as_i64(prior.set_at_ms)?),
            Some(as_i64(prior.revision)?),
        ),
        None => (None, None, None, None),
    };
    tx.execute(
        "INSERT INTO cost_limit_changes(
           revision, request_id, scope_kind, scope_id, period_kind,
           before_limit_micros, before_set_by, before_set_at_ms, before_revision,
           after_limit_micros, changed_by, acting_for, changed_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            as_i64(change.revision)?,
            change.request_id.as_str(),
            change.scope.kind(),
            limit_id(&change.scope),
            change.period.as_str(),
            before_limit,
            before_set_by,
            before_set_at,
            before_revision,
            change.after.map(CostMicros::get),
            change.actor.by.as_str(),
            change.actor.acting_for.as_deref(),
            as_i64(change.changed_at_ms)?,
        ],
    )?;
    Ok(())
}

fn read_limit_change(found: &Row) -> Result<CostLimitChange, EgressStoreError> {
    let kind: String = found.get(2)?;
    let before = match (
        found.get::<Option<i64>>(5)?,
        found.get::<Option<String>>(6)?,
        found.get::<Option<i64>>(7)?,
        found.get::<Option<i64>>(8)?,
    ) {
        (None, None, None, None) => None,
        (Some(limit), Some(set_by), Some(set_at_ms), Some(revision)) => Some(PriorCostLimit {
            limit: micros(limit)?,
            set_by,
            set_at_ms: u64::try_from(set_at_ms).map_err(|_| corrupt("a prior limit time"))?,
            revision: u64::try_from(revision).map_err(|_| corrupt("a prior limit revision"))?,
        }),
        _ => return Err(corrupt("a cost limit change prior record")),
    };
    let after = found.get::<Option<i64>>(9)?.map(micros).transpose()?;
    Ok(CostLimitChange {
        revision: u64::try_from(found.get::<i64>(0)?).map_err(|_| corrupt("a change revision"))?,
        request_id: found.get(1)?,
        scope: BudgetScope::from_parts(&kind, found.get(3)?).ok_or_else(|| corrupt("a scope"))?,
        period: LimitPeriod::parse(&found.get::<String>(4)?).ok_or_else(|| corrupt("a period"))?,
        before,
        after,
        actor: LimitActor {
            by: found.get(10)?,
            acting_for: found.get(11)?,
        },
        changed_at_ms: u64::try_from(found.get::<i64>(12)?)
            .map_err(|_| corrupt("a change time"))?,
    })
}

#[async_trait]
impl CostLimitStore for Ledger {
    async fn list(&self) -> Result<LimitsAt, EgressStoreError> {
        self.0
            .blocking(|ledger| {
                ledger.store.read(|tx| {
                    let revision = SqlLedger::revision(tx)?;
                    let mut limits = Vec::new();
                    for found in tx.query(
                        "SELECT scope_kind, scope_id, period_kind, limit_micros, set_by, set_at_ms, revision FROM cost_limits
                         ORDER BY scope_kind, scope_id, period_kind",
                        params![],
                    )? {
                        let kind: String = found.get(0)?;
                        limits.push(CostLimit {
                            scope: BudgetScope::from_parts(&kind, found.get(1)?).ok_or_else(|| corrupt("a scope"))?,
                            period: LimitPeriod::parse(&found.get::<String>(2)?).ok_or_else(|| corrupt("a period"))?,
                            limit: micros(found.get(3)?)?,
                            set_by: found.get(4)?,
                            set_at_ms: u64::try_from(found.get::<i64>(5)?).map_err(|_| corrupt("a time"))?,
                            revision: u64::try_from(found.get::<i64>(6)?).map_err(|_| corrupt("a limit revision"))?,
                        });
                    }
                    Ok(LimitsAt { revision, limits })
                })
            })
            .await
    }

    async fn changes(&self) -> Result<Vec<CostLimitChange>, EgressStoreError> {
        self.0
            .blocking(|ledger| {
                ledger.store.read(|tx| {
                    let mut changes = Vec::new();
                    for found in tx.query(
                        "SELECT revision, request_id, scope_kind, scope_id, period_kind,
                                before_limit_micros, before_set_by, before_set_at_ms, before_revision,
                                after_limit_micros, changed_by, acting_for, changed_at_ms
                         FROM cost_limit_changes
                         ORDER BY revision ASC",
                        params![],
                    )? {
                        changes.push(read_limit_change(&found)?);
                    }
                    validate_limit_changes(&changes).map_err(corrupt)?;
                    Ok(changes)
                })
            })
            .await
    }

    async fn put(
        &self,
        request: &str,
        expected: u64,
        scope: &BudgetScope,
        period: LimitPeriod,
        limit: CostMicros,
        actor: &LimitActor,
    ) -> Result<LimitApplied, EgressStoreError> {
        if !actor.is_valid() {
            return Err(corrupt("a limit actor"));
        }
        let (request, scope, actor) = (request.to_owned(), scope.clone(), actor.clone());
        let fingerprint = set_fingerprint(&scope, period, limit, &actor);
        self.0
            .blocking(move |ledger| {
                ledger.change_limit(&request, &fingerprint, expected, |tx, now, next| {
                    let before = read_prior_limit(tx, &scope, period)?;
                    if before.is_none() {
                        let count: i64 =
                            tx.query_one("SELECT count(*) FROM cost_limits", params![])?.get(0)?;
                        if count as usize >= MAX_COST_LIMITS {
                            return Ok(LimitChange::Full);
                        }
                    }
                    tx.execute(
                        "INSERT INTO cost_limits(scope_kind, scope_id, period_kind, limit_micros, set_by, set_at_ms, revision)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                         ON CONFLICT (scope_kind, scope_id, period_kind) DO UPDATE SET
                           limit_micros = excluded.limit_micros, set_by = excluded.set_by, set_at_ms = excluded.set_at_ms,
                           revision = excluded.revision",
                        params![
                            scope.kind(),
                            limit_id(&scope),
                            period.as_str(),
                            limit.get(),
                            actor.by.as_str(),
                            as_i64(now)?,
                            as_i64(next)?,
                        ],
                    )?;
                    insert_limit_change(
                        tx,
                        &CostLimitChange {
                            revision: next,
                            request_id: request.clone(),
                            scope: scope.clone(),
                            period,
                            before,
                            after: Some(limit),
                            actor: actor.clone(),
                            changed_at_ms: now,
                        },
                    )?;
                    Ok(LimitChange::Changed(scope.clone(), period))
                })
            })
            .await
    }

    async fn remove(
        &self,
        request: &str,
        expected: u64,
        scope: &BudgetScope,
        period: LimitPeriod,
        actor: &LimitActor,
    ) -> Result<LimitApplied, EgressStoreError> {
        if !actor.is_valid() {
            return Err(corrupt("a limit actor"));
        }
        let (request, scope, actor) = (request.to_owned(), scope.clone(), actor.clone());
        let fingerprint = removal_fingerprint(&scope, period, &actor);
        self.0
            .blocking(move |ledger| {
                ledger.change_limit(&request, &fingerprint, expected, |tx, now, next| {
                    let Some(before) = read_prior_limit(tx, &scope, period)? else {
                        return Ok(LimitChange::Absent);
                    };
                    let removed = tx.execute(
                        "DELETE FROM cost_limits WHERE scope_kind = ?1 AND scope_id = ?2 AND period_kind = ?3",
                        params![scope.kind(), limit_id(&scope), period.as_str()],
                    )?;
                    if removed == 0 {
                        return Ok(LimitChange::Absent);
                    }
                    insert_limit_change(
                        tx,
                        &CostLimitChange {
                            revision: next,
                            request_id: request.clone(),
                            scope: scope.clone(),
                            period,
                            before: Some(before),
                            after: None,
                            actor: actor.clone(),
                            changed_at_ms: now,
                        },
                    )?;
                    Ok(LimitChange::Changed(scope.clone(), period))
                })
            })
            .await
    }

    async fn replayed(
        &self,
        request: &str,
        fingerprint: &str,
    ) -> Result<Option<LimitApplied>, EgressStoreError> {
        let (request, fingerprint) = (request.to_owned(), fingerprint.to_owned());
        self.0
            .blocking(move |ledger| {
                ledger
                    .store
                    .read(|tx| SqlLedger::replay(tx, &request, &fingerprint))
            })
            .await
    }
}
