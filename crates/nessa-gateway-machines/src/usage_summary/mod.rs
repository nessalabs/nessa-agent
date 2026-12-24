use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::group_admin::{GroupAdmin, GroupsView};
use nessa_auth::domain::GroupId;
use nessa_contract_machines::methods::{UsageGetSummary, UsageGetSummaryError};
use nessa_contract_machines::shapes::{
    BudgetScopeRef, UsageGetSummaryParams, UsageGetSummaryResult,
};
use nessa_conversation::application::ConversationCreations;
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_issues::application::IssueStore;
use nessa_model_egress::application::{UsageGrouping, UsageQuery, UsageWindow};
use nessa_model_egress::domain::UtcDay;
use nessa_product_values::SharedRefusal;

use nessa_product_values::{MAX_CURSOR_BYTES, MAX_WIRE_INTEGER};

use crate::budgets::live_team;

mod counts;

use counts::{page, summarize, wire, Sources};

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

const UNREAD: Refused<UsageGetSummaryError> = Refused::Because(UsageGetSummaryError::Unavailable);
const INVALID: Refused<UsageGetSummaryError> = Refused::Shared(SharedRefusal::InvalidRequest);

fn unread(what: &str, error: &dyn std::fmt::Debug) -> Refused<UsageGetSummaryError> {
    tracing::warn!(what, ?error, "a usage summary source could not be read");
    UNREAD
}

struct Asked {
    from: UtcDay,
    to: UtcDay,
    by: UsageGrouping,
    cursor: Option<String>,
}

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
    Ok(Asked {
        from,
        to,
        by,
        cursor,
    })
}

fn root_of(view: &GroupsView) -> Option<&str> {
    view.groups
        .iter()
        .find(|group| group.parent.is_none())
        .map(|group| group.id.as_str())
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
        let asked = asked(params)?;
        let organization = caller.organization();
        let view = match &asked.by {
            UsageGrouping::Organization | UsageGrouping::Person { team: None } => None,
            UsageGrouping::Team | UsageGrouping::Person { team: Some(_) } => {
                Some(self.groups(caller).await?)
            }
        };
        if let (UsageGrouping::Person { team: Some(team) }, Some(view)) = (&asked.by, &view) {
            if GroupId::new(team.clone()).is_err() {
                return Err(INVALID);
            }
            if !live_team(view, team) {
                return Err(Refused::Because(
                    UsageGetSummaryError::BudgetSubjectNotFound,
                ));
            }
        }
        let (from_ms, to_ms) = (asked.from.start_ms(), asked.to.start_ms());
        let (Ok(from_at), Ok(to_at)) = (i64::try_from(from_ms), i64::try_from(to_ms)) else {
            return Err(INVALID);
        };
        let window = UsageWindow {
            organization: organization.as_str().to_owned(),
            from_ms,
            to_ms,
            payers: Vec::new(),
        };
        let totals = worked_on.usage.summary(&window, &asked.by).await;
        let totals = totals.map_err(|error| unread("ledger", &error))?;
        let activity = worked_on
            .issues
            .activity(organization.clone(), from_at, to_at)
            .await
            .map_err(|error| unread("issues", &error))?;
        let creations = worked_on
            .conversations
            .creations(organization, from_ms, to_ms)
            .await
            .map_err(|error| unread("conversations", &error))?;
        let unattributed_micros = match &asked.by {
            UsageGrouping::Person { team: Some(_) } => None,
            _ => u64::try_from(totals.unattributed.get()).ok(),
        };
        let sources = Sources {
            rows: totals.rows,
            total: totals.total,
            activity,
            creations,
        };
        let root = view.as_ref().and_then(root_of);
        let summary = summarize(organization.as_str(), root, &asked.by, &sources);
        let kind = match &asked.by {
            UsageGrouping::Organization => "organization",
            UsageGrouping::Team => "team",
            UsageGrouping::Person { .. } => "person",
        };
        let (found, next) = page(&summary.rows, asked.cursor.as_deref(), MAX_ROWS);
        let named = asked.by != UsageGrouping::Organization;
        let rows = found
            .into_iter()
            .map(|(key, counts)| wire(subject(kind, named.then_some(key.as_str())), counts))
            .collect::<Option<Vec<_>>>();
        let whole = match &asked.by {
            UsageGrouping::Person { team: Some(team) } => subject("team", Some(team)),
            _ => subject("organization", None),
        };
        let numbers_fit = totals.as_of_ms <= MAX_WIRE_INTEGER
            && unattributed_micros.is_none_or(|micros| micros <= MAX_WIRE_INTEGER);
        let counts = rows
            .zip(wire(whole, &summary.total))
            .filter(|_| numbers_fit);
        let (rows, total) =
            counts.ok_or_else(|| unread("counts", &"a count over the wire's integers"))?;
        Ok(UsageGetSummaryResult {
            from: asked.from.to_string(),
            to: asked.to.to_string(),
            as_of_ms: totals.as_of_ms,
            reconciled_through: totals.reconciled_through.map(|day| day.to_string()),
            unattributed_micros,
            rows,
            total,
            next,
        })
    }
}
