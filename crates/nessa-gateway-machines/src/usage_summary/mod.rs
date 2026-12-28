use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::domain::GroupId;
use nessa_auth_ports::{
    application::group_admin::GroupAdmin, application::group_admin::GroupsView,
};
use nessa_contract_machines::methods::{UsageGetSummary, UsageGetSummaryError};
use nessa_contract_machines::shapes::{
    BudgetScopeRef, UsageGetSummaryParams, UsageGetSummaryResult,
};
use nessa_conversation::application::ConversationCreations;
use nessa_gateway_frame::{page, Caller, Handle, Refused, Routes};
use nessa_issues::application::IssueStore;
use nessa_model_egress::application::{UsageGrouping, UsageQuery, UsageWindow};
use nessa_model_egress::domain::UtcDay;
use nessa_product_values::{SharedRefusal, MAX_CURSOR_BYTES, MAX_WIRE_INTEGER};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use crate::budgets::live_team;

mod counts;
use counts::{summarize, wire, Sources};

const MAX_WINDOW_DAYS: u64 = 366;
const MAX_ROWS: usize = 1000;

pub struct WorkedOn {
    pub usage: Arc<dyn UsageQuery>,
    pub issues: Arc<dyn IssueStore>,
    pub conversations: Arc<dyn ConversationCreations>,
}

pub struct UsageSummaryArea {
    pub worked_on: Option<WorkedOn>,
    pub groups: Option<Arc<dyn GroupAdmin>>,
}

impl UsageSummaryArea {
    pub fn routes(self) -> Routes {
        Routes::new().on::<UsageGetSummary, _>(&Arc::new(self))
    }

    async fn groups(&self, caller: &Caller) -> Result<GroupsView, Refused<UsageGetSummaryError>> {
        let groups = self.groups.as_ref().ok_or(UNREAD)?;
        let view = groups.groups(caller.organization()).await;
        view.map_err(|error| unread("groups", &error))
    }
}

const UNREAD: Refused<UsageGetSummaryError> = Refused::Shared(SharedRefusal::Unavailable);
const INVALID: Refused<UsageGetSummaryError> = Refused::Shared(SharedRefusal::InvalidRequest);

fn unread(what: &str, error: &dyn std::fmt::Debug) -> Refused<UsageGetSummaryError> {
    tracing::warn!(what, ?error, "a usage summary source could not be read");
    UNREAD
}

type Asked = (UtcDay, UtcDay, UsageGrouping, Option<String>);

fn asked(params: UsageGetSummaryParams) -> Result<Asked, Refused<UsageGetSummaryError>> {
    let (Some(from), Some(to)) = (UtcDay::parse(&params.from), UtcDay::parse(&params.to)) else {
        return Err(INVALID);
    };
    let by = match (params.by.as_str(), params.team_id) {
        ("organization", None) => UsageGrouping::Organization,
        ("team", None) => UsageGrouping::Team,
        ("person", team) => UsageGrouping::Person { team },
        _ => return Err(INVALID),
    };
    let cursor = params.after;
    let cursor_fits = cursor
        .as_ref()
        .is_none_or(|cursor| (1..=MAX_CURSOR_BYTES).contains(&cursor.len()));
    let days = from
        .days_until(to)
        .filter(|days| *days > 0 && cursor_fits)
        .ok_or(INVALID)?;
    if days > MAX_WINDOW_DAYS {
        return Err(Refused::Because(UsageGetSummaryError::UsageWindowTooLong));
    }
    Ok((from, to, by, cursor))
}

fn subject(kind: &str, id: Option<&str>) -> BudgetScopeRef {
    BudgetScopeRef {
        kind: kind.to_owned(),
        id: id.map(str::to_owned),
    }
}

#[async_trait]
impl Handle<UsageGetSummary> for UsageSummaryArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: UsageGetSummaryParams,
    ) -> Result<UsageGetSummaryResult, Refused<UsageGetSummaryError>> {
        let worked_on = self.worked_on.as_ref().ok_or(UNREAD)?;
        let (from, to, by, cursor) = asked(params)?;
        let organization = caller.organization();
        let view = match &by {
            UsageGrouping::Organization | UsageGrouping::Person { team: None } => None,
            UsageGrouping::Team | UsageGrouping::Person { team: Some(_) } => {
                Some(self.groups(caller).await?)
            }
        };
        if let (UsageGrouping::Person { team: Some(team) }, Some(view)) = (&by, &view) {
            if GroupId::new(team.clone()).is_err() {
                return Err(INVALID);
            }
            if !live_team(view, team) {
                return Err(Refused::Because(
                    UsageGetSummaryError::BudgetSubjectNotFound,
                ));
            }
        }
        let (from_ms, to_ms) = (from.start_ms(), to.start_ms());
        let (Ok(from_at), Ok(to_at)) = (i64::try_from(from_ms), i64::try_from(to_ms)) else {
            return Err(INVALID);
        };
        let window = UsageWindow {
            organization: organization.as_str().to_owned(),
            from_ms,
            to_ms,
            payers: Vec::new(),
        };
        let totals = worked_on
            .usage
            .summary(&window, &by)
            .await
            .map_err(|e| unread("ledger", &e))?;
        let activity = worked_on
            .issues
            .activity(organization.clone(), from_at, to_at)
            .await
            .map_err(|e| unread("issues", &e))?;
        let creations = worked_on
            .conversations
            .creations(organization, from_ms, to_ms)
            .await
            .map_err(|e| unread("conversations", &e))?;
        let unattributed_micros = match &by {
            UsageGrouping::Person { team: Some(_) } => None,
            _ => u64::try_from(totals.unattributed.get()).ok(),
        };
        let sources = Sources {
            rows: totals.rows,
            total: totals.total,
            activity,
            creations,
        };
        let root = view
            .as_ref()
            .and_then(|v| v.groups.iter().find(|g| g.parent.is_none()))
            .map(|g| g.id.as_str());
        let summary = summarize(organization.as_str(), root, &by, &sources);
        let (kind, whole) = match &by {
            UsageGrouping::Organization => ("organization", subject("organization", None)),
            UsageGrouping::Team => ("team", subject("organization", None)),
            UsageGrouping::Person { team: Some(team) } => ("person", subject("team", Some(team))),
            UsageGrouping::Person { team: None } => ("person", subject("organization", None)),
        };
        let over_wire = || unread("counts", &"a count over the wire's integers");
        let fits = totals.as_of_ms <= MAX_WIRE_INTEGER
            && unattributed_micros.is_none_or(|micros| micros <= MAX_WIRE_INTEGER);
        let total = wire(whole, &summary.total)
            .filter(|_| fits)
            .ok_or_else(over_wire)?;
        let named = by != UsageGrouping::Organization;
        let rows: Vec<_> = summary
            .rows
            .iter()
            .map(|(k, c)| {
                Some((
                    k.clone(),
                    wire(subject(kind, named.then_some(k.as_str())), c)?,
                ))
            })
            .collect::<Option<_>>()
            .ok_or_else(over_wire)?;
        let used = serde_json::to_vec(&total).map_or(LISTED_ROOM_BYTES, |bytes| bytes.len());
        let room = LISTED_ROOM_BYTES.saturating_sub(used);
        let (rows, next) = page(rows, cursor.as_deref(), MAX_ROWS, room)
            .ok_or(Refused::Shared(SharedRefusal::TooLarge))?;
        Ok(UsageGetSummaryResult {
            from: from.to_string(),
            to: to.to_string(),
            as_of_ms: totals.as_of_ms,
            reconciled_through: totals.reconciled_through.map(|day| day.to_string()),
            unattributed_micros,
            rows,
            total,
            next,
        })
    }
}
