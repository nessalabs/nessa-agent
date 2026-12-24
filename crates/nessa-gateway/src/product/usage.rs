use std::collections::BTreeMap;
use std::sync::Arc;

use super::budgets::live_team;
use super::socket::{failure, success};
use super::state::ProductRouteState;
use nessa_auth::application::group_admin::GroupsView;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{GroupId, OrganizationId, OwnerRef};
use nessa_contract_machines::shapes::{
    BudgetScopeRef, UsageRow, UsageSummaryParams, UsageSummaryResult,
};
use nessa_conversation::application::{ConversationCreations, CreationCount};
use nessa_issues::application::{IssueActivity, IssueStore};
use nessa_issues::domain::Actor;
use nessa_model_egress::application::{UsageGrouping, UsageQuery, UsageTotal, UsageWindow};
use nessa_model_egress::domain::UtcDay;
use nessa_product_values::{MAX_CURSOR_BYTES, MAX_WIRE_INTEGER};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub const MAX_WINDOW_DAYS: u64 = 366;
pub const MAX_ROWS: usize = 1000;

pub struct UsageRoutes {
    pub usage: Arc<dyn UsageQuery>,
    pub issues: Arc<dyn IssueStore>,
    pub conversations: Arc<dyn ConversationCreations>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct Counts {
    pub cost: u64,
    pub requests: u64,
    pub turns: u64,
    pub chats_active: u64,
    pub chats_created: u64,
    pub issues_created: u64,
    pub issues_closed: u64,
}

impl Counts {
    fn spent(total: &UsageTotal) -> Self {
        Self {
            cost: u64::try_from(total.cost.get()).unwrap_or(0),
            requests: total.requests,
            turns: total.turns,
            chats_active: total.conversations,
            ..Self::default()
        }
    }

    fn made(&mut self, chats: u32) {
        self.chats_created = self.chats_created.saturating_add(u64::from(chats));
    }

    fn worked(&mut self, activity: &IssueActivity) {
        self.issues_created = self
            .issues_created
            .saturating_add(u64::from(activity.created));
        self.issues_closed = self
            .issues_closed
            .saturating_add(u64::from(activity.closed));
    }
}

pub(super) struct Sources {
    pub rows: Vec<UsageTotal>,
    pub total: UsageTotal,
    pub activity: Vec<IssueActivity>,
    pub creations: Vec<CreationCount>,
}

pub(super) struct Summary {
    pub rows: BTreeMap<String, Counts>,
    pub total: Counts,
}

fn group_of(owner: &OwnerRef) -> Option<&str> {
    match owner {
        OwnerRef::Group(group) => Some(group.as_str()),
        OwnerRef::Person(_) => None,
    }
}

pub(super) fn summarize(
    organization: &str,
    root: Option<&str>,
    by: &UsageGrouping,
    sources: &Sources,
) -> Summary {
    let mut rows: BTreeMap<String, Counts> = sources
        .rows
        .iter()
        .map(|row| (row.key.clone(), Counts::spent(row)))
        .collect();
    let mut total = Counts::spent(&sources.total);
    let within = |owner: &OwnerRef| match by {
        UsageGrouping::Person { team: Some(team) } => group_of(owner) == Some(team.as_str()),
        _ => true,
    };
    for creation in &sources.creations {
        let owner = creation.owner.subject();
        if !within(owner) {
            continue;
        }
        total.made(creation.count);
        let key = match by {
            UsageGrouping::Organization => None,
            UsageGrouping::Team => group_of(owner),
            UsageGrouping::Person { .. } => Some(creation.creator.as_str()),
        };
        if let Some(key) = key {
            rows.entry(key.to_owned()).or_default().made(creation.count);
        }
    }
    for activity in &sources.activity {
        let owner = activity.owner.subject();
        if !within(owner) {
            continue;
        }
        total.worked(activity);
        let key = match (by, &activity.actor) {
            (UsageGrouping::Organization, _) => None,
            (UsageGrouping::Team, _) => group_of(owner),
            (UsageGrouping::Person { .. }, Actor::Person(person)) => Some(person.as_str()),
            (UsageGrouping::Person { .. }, _) => None,
        };
        if let Some(key) = key {
            rows.entry(key.to_owned()).or_default().worked(activity);
        }
    }
    match by {
        UsageGrouping::Organization => {
            rows = BTreeMap::from([(organization.to_owned(), total.clone())]);
        }
        UsageGrouping::Team => {
            if let Some(root) = root {
                rows.remove(root);
            }
        }
        UsageGrouping::Person { .. } => {}
    }
    Summary { rows, total }
}

pub(super) fn page<'a>(
    rows: &'a BTreeMap<String, Counts>,
    after: Option<&str>,
    limit: usize,
) -> (Vec<(&'a String, &'a Counts)>, Option<String>) {
    let mut later = rows
        .iter()
        .filter(|(key, _)| after.is_none_or(|after| key.as_str() > after));
    let found: Vec<_> = later.by_ref().take(limit).collect();
    let next = later
        .next()
        .and(found.last())
        .map(|(key, _)| (*key).clone());
    (found, next)
}

fn wire(subject: BudgetScopeRef, counts: &Counts) -> Option<UsageRow> {
    let fits = |value: u64| (value <= MAX_WIRE_INTEGER).then_some(value);
    Some(UsageRow {
        subject,
        cost_micros: fits(counts.cost)?,
        requests: fits(counts.requests)?,
        turns: fits(counts.turns)?,
        chats_active: fits(counts.chats_active)?,
        chats_created: fits(counts.chats_created)?,
        issues_created: fits(counts.issues_created)?,
        issues_closed: fits(counts.issues_closed)?,
    })
}

fn subject(kind: &str, id: Option<&str>) -> BudgetScopeRef {
    BudgetScopeRef {
        kind: kind.to_owned(),
        id: id.map(str::to_owned),
    }
}

struct Asked {
    from: UtcDay,
    to: UtcDay,
    by: UsageGrouping,
    cursor: Option<String>,
}

fn asked(params: UsageSummaryParams) -> Result<Asked, &'static str> {
    let (Some(from), Some(to)) = (UtcDay::parse(&params.from), UtcDay::parse(&params.to)) else {
        return Err("invalid_request");
    };
    let days = from.days_until(to).filter(|days| *days > 0);
    let by = match (params.by.as_str(), params.team_id) {
        ("organization", None) => UsageGrouping::Organization,
        ("team", None) => UsageGrouping::Team,
        ("person", team) => UsageGrouping::Person { team },
        _ => return Err("invalid_request"),
    };
    let cursor_fits = params
        .cursor
        .as_ref()
        .is_none_or(|cursor| (1..=MAX_CURSOR_BYTES).contains(&cursor.len()));
    match days {
        Some(days) if cursor_fits && days <= MAX_WINDOW_DAYS => Ok(Asked {
            from,
            to,
            by,
            cursor: params.cursor,
        }),
        Some(_) if cursor_fits => Err("usage_window_too_long"),
        _ => Err("invalid_request"),
    }
}

async fn groups(
    state: &ProductRouteState,
    organization: &OrganizationId,
) -> Result<GroupsView, &'static str> {
    let groups = state
        .accounts
        .groups
        .as_ref()
        .ok_or("budget_store_unavailable")?;
    groups.groups(organization).await.map_err(|error| {
        tracing::warn!(?error, "the groups of a usage summary could not be read");
        "budget_store_unavailable"
    })
}

fn root_of(view: &GroupsView) -> Option<&str> {
    view.groups
        .iter()
        .find(|group| group.parent.is_none())
        .map(|group| group.id.as_str())
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let id = &frame.id;
    let Some(routes) = state.accounts.usage.as_deref() else {
        return failure(id, "budget_store_unavailable");
    };
    let Ok(params) = serde_json::from_value::<UsageSummaryParams>(frame.params.clone()) else {
        return failure(id, "invalid_request");
    };
    let asked = match asked(params) {
        Ok(asked) => asked,
        Err(code) => return failure(id, code),
    };
    let organization = session.context().organization_id();
    let view = match &asked.by {
        UsageGrouping::Organization | UsageGrouping::Person { team: None } => None,
        UsageGrouping::Team | UsageGrouping::Person { team: Some(_) } => {
            match groups(state, organization).await {
                Ok(view) => Some(view),
                Err(code) => return failure(id, code),
            }
        }
    };
    if let (UsageGrouping::Person { team: Some(team) }, Some(view)) = (&asked.by, &view) {
        if GroupId::new(team.clone()).is_err() {
            return failure(id, "invalid_request");
        }
        if !live_team(view, team) {
            return failure(id, "budget_subject_not_found");
        }
    }
    let (from_ms, to_ms) = (asked.from.start_ms(), asked.to.start_ms());
    let (Ok(from_at), Ok(to_at)) = (i64::try_from(from_ms), i64::try_from(to_ms)) else {
        return failure(id, "invalid_request");
    };
    let window = UsageWindow {
        organization: organization.as_str().to_owned(),
        from_ms,
        to_ms,
        payers: Vec::new(),
    };
    let unavailable = |what: &str, error: &dyn std::fmt::Debug| {
        tracing::warn!(what, ?error, "a usage summary source could not be read");
        failure(id, "budget_store_unavailable")
    };
    let totals = match routes.usage.summary(&window, &asked.by).await {
        Ok(totals) => totals,
        Err(error) => return unavailable("ledger", &error),
    };
    let activity = match routes
        .issues
        .activity(organization.clone(), from_at, to_at)
        .await
    {
        Ok(activity) => activity,
        Err(error) => return unavailable("issues", &error),
    };
    let creations = match routes
        .conversations
        .creations(organization, from_ms, to_ms)
        .await
    {
        Ok(creations) => creations,
        Err(error) => return unavailable("conversations", &error),
    };
    let as_of_ms = totals.as_of_ms;
    let reconciled_through = totals.reconciled_through.map(|day| day.to_string());
    let unattributed = match &asked.by {
        UsageGrouping::Person { team: Some(_) } => None,
        _ => u64::try_from(totals.unattributed.get()).ok(),
    };
    let root = view.as_ref().and_then(root_of);
    let summary = summarize(
        organization.as_str(),
        root,
        &asked.by,
        &Sources {
            rows: totals.rows,
            total: totals.total,
            activity,
            creations,
        },
    );
    let kind = match &asked.by {
        UsageGrouping::Organization => "organization",
        UsageGrouping::Team => "team",
        UsageGrouping::Person { .. } => "person",
    };
    let (found, next) = page(&summary.rows, asked.cursor.as_deref(), MAX_ROWS);
    let rows = found
        .into_iter()
        .map(|(key, counts)| {
            let id = (asked.by != UsageGrouping::Organization).then_some(key.as_str());
            wire(subject(kind, id), counts)
        })
        .collect::<Option<Vec<_>>>();
    let whole = match &asked.by {
        UsageGrouping::Person { team: Some(team) } => subject("team", Some(team)),
        _ => subject("organization", None),
    };
    let unattributed_fits = unattributed.is_none_or(|micros| micros <= MAX_WIRE_INTEGER);
    match (rows, wire(whole, &summary.total)) {
        (Some(rows), Some(total)) if as_of_ms <= MAX_WIRE_INTEGER && unattributed_fits => success(
            id,
            &UsageSummaryResult {
                from: asked.from.to_string(),
                to: asked.to.to_string(),
                as_of_ms,
                reconciled_through,
                unattributed_micros: unattributed,
                rows,
                total,
                next,
            },
        ),
        _ => unavailable("counts", &"a count over the wire's integers"),
    }
}

#[cfg(test)]
#[path = "../../tests/product/usage.rs"]
mod tests;
