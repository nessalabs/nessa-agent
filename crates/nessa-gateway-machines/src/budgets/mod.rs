use std::sync::Arc;

use nessa_auth::application::group_admin::{GroupAdmin, GroupsView};
use nessa_auth::domain::GroupStatus;
use nessa_contract_machines::methods::{BudgetList, BudgetRemove, BudgetSet, ModelUsageList};
use nessa_gateway_frame::Routes;
use nessa_model_egress::application::{CostLimitStore, EgressStoreError, UsageRead};

mod limits;
mod refusals;
mod spent;

use refusals::Unread;

pub(crate) const MAX_CURSOR_BYTES: usize = 512;
pub(crate) const MAX_WIRE_INTEGER: u64 = 9_007_199_254_740_991;

#[derive(Clone)]
pub struct Ledger {
    pub limits: Arc<dyn CostLimitStore>,
    pub usage: Arc<dyn UsageRead>,
}

pub struct BudgetsArea {
    pub ledger: Option<Ledger>,
    pub groups: Option<Arc<dyn GroupAdmin>>,
}

impl BudgetsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<BudgetList, _>(&area)
            .on::<BudgetSet, _>(&area)
            .on::<BudgetRemove, _>(&area)
            .on::<ModelUsageList, _>(&area)
    }

    fn ledger(&self) -> Result<&Ledger, Unread> {
        self.ledger.as_ref().ok_or(Unread)
    }

    fn groups(&self) -> Result<&dyn GroupAdmin, Unread> {
        self.groups.as_deref().ok_or(Unread)
    }
}

pub(crate) fn live_team(view: &GroupsView, team: &str) -> bool {
    view.groups.iter().any(|group| {
        group.id.as_str() == team && group.parent.is_some() && group.status == GroupStatus::Active
    })
}

fn unread(error: EgressStoreError) -> Unread {
    tracing::warn!(%error, "the egress ledger refused a budget or usage read");
    Unread
}
