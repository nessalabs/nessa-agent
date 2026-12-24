use std::collections::BTreeMap;

use nessa_auth::domain::OwnerRef;
use nessa_contract_machines::shapes::{BudgetScopeRef, UsageRow};
use nessa_conversation::application::CreationCount;
use nessa_issues::application::IssueActivity;
use nessa_issues::domain::Actor;
use nessa_model_egress::application::{UsageGrouping, UsageTotal};

use nessa_product_values::wire_bounds::MAX_WIRE_INTEGER;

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

pub(super) fn wire(subject: BudgetScopeRef, counts: &Counts) -> Option<UsageRow> {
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

#[cfg(test)]
#[path = "../../tests/usage_summary/counts.rs"]
mod tests;
