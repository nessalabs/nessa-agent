use async_trait::async_trait;
use nessa_agent_launch::protocol::OriginKind;
use nessa_auth::domain::{GroupId, GroupStatus};
use nessa_contract_machines::methods::{UsageListModelRequests, UsageListModelRequestsError};
use nessa_contract_machines::shapes::{
    ModelProviderName, ModelUsageOutcome, ModelUsageRow, ModelUsageTokens,
    UsageListModelRequestsParams, UsageListModelRequestsResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_model_egress::application::RowQuery;
use nessa_model_egress::domain::{CacheTtl, InputBucket, LedgerOutcome, LedgerRow};
use nessa_product_values::SharedRefusal;

use super::refusals::Unread;
use nessa_product_values::{MAX_CURSOR_BYTES, MAX_WIRE_INTEGER};

use super::{unread, BudgetsArea};

const DEFAULT_ROWS: u16 = 100;
const MAX_ROWS: u16 = 500;

#[async_trait]
impl Handle<UsageListModelRequests> for BudgetsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: UsageListModelRequestsParams,
    ) -> Result<UsageListModelRequestsResult, Refused<UsageListModelRequestsError>> {
        let ledger = self.ledger()?;
        let limit = rows_asked(&params).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        let owning_group = match &params.group_id {
            None => None,
            Some(group) => self.only_group(caller, group).await?,
        };
        let query = RowQuery {
            from_ms: params.since_ms.unwrap_or(0),
            to_ms: i64::MAX as u64,
            conversation: params.session_id,
            owning_group,
            organization: Some(caller.organization().as_str().to_owned()),
            cursor: params.after.filter(|cursor| !cursor.is_empty()),
            limit,
        };
        let page = ledger.usage.rows(&query).await.map_err(unread)?;
        let rows = page.rows.iter().map(usage_row).collect::<Option<Vec<_>>>();
        Ok(UsageListModelRequestsResult {
            items: rows.ok_or(Unread)?,
            next: page.next,
        })
    }
}

impl BudgetsArea {
    async fn only_group(
        &self,
        caller: &Caller,
        group: &str,
    ) -> Result<Option<String>, Refused<UsageListModelRequestsError>> {
        if GroupId::new(group.to_owned()).is_err() {
            return Err(Refused::Shared(SharedRefusal::InvalidRequest));
        }
        let view = self.groups()?.groups(caller.organization()).await;
        let view = view.map_err(|_| Unread)?;
        let mut live = view
            .groups
            .iter()
            .filter(|each| each.status == GroupStatus::Active);
        match live.find(|each| each.id.as_str() == group) {
            Some(found) if found.parent.is_none() => Ok(None),
            Some(_) => Ok(Some(group.to_owned())),
            None => Err(Refused::Because(
                UsageListModelRequestsError::BudgetSubjectNotFound,
            )),
        }
    }
}

fn rows_asked(params: &UsageListModelRequestsParams) -> Option<u16> {
    let limit = match params.limit {
        None => DEFAULT_ROWS,
        Some(limit) => u16::try_from(limit).ok()?,
    };
    let fits = (1..=MAX_ROWS).contains(&limit)
        && params
            .since_ms
            .is_none_or(|since| since <= MAX_WIRE_INTEGER)
        && params.after.as_deref().is_none_or(cursor_fits)
        && params.session_id.as_deref().is_none_or(canonical_uuid);
    fits.then_some(limit)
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
        session_id: row.run.conversation.clone(),
        turn_id: row.run.turn.clone(),
        run_epoch: row.run.run_epoch.get(),
        store_incarnation: row.run.store.to_string(),
        provider_request_id: row.provider_request_id.clone(),
        owning_group_id: row.owning_group.clone(),
        initiator_id: row.initiator.clone(),
        origin_kind: origin_wire(row.origin_kind).to_owned(),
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

fn origin_wire(origin: OriginKind) -> &'static str {
    match origin {
        OriginKind::Person => "person",
        OriginKind::Grant => "grant",
        OriginKind::Agent => "agent",
        OriginKind::Resumed => "resumed",
        OriginKind::Continued => "continued",
        OriginKind::Event => "event",
        OriginKind::AutoPick => "autoPick",
        OriginKind::DecisionHelper => "decisionHelper",
        OriginKind::App => "plugin",
        OriginKind::Internal => "internal",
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

#[cfg(test)]
mod tests {
    use super::{origin_wire, OriginKind};

    #[test]
    fn a_rows_origin_is_a_word_the_contract_lists() {
        let contract: serde_json::Value =
            serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
        let words = contract["$defs"]["ModelUsageRow"]["properties"]["originKind"]["enum"]
            .as_array()
            .unwrap();
        let told = [
            OriginKind::Person,
            OriginKind::Grant,
            OriginKind::Agent,
            OriginKind::Resumed,
            OriginKind::Continued,
            OriginKind::Event,
            OriginKind::AutoPick,
            OriginKind::DecisionHelper,
            OriginKind::App,
            OriginKind::Internal,
        ]
        .map(|origin| serde_json::Value::from(origin_wire(origin)));
        assert_eq!(words, &told);
    }
}
