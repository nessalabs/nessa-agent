use std::sync::Arc;

use nessa_auth_ports::domain::GroupStatus;
use nessa_auth_ports::{
    application::group_admin::GroupAdmin, application::group_admin::GroupsView,
};
use nessa_contract_machines::methods::{
    BudgetsDelete, BudgetsList, BudgetsSet, UsageListModelRequests,
};
use nessa_gateway_frame::Routes;
use nessa_model_egress::application::{CostLimitStore, EgressStoreError, UsageRead};

mod limits;
mod refusals;
mod spent;

use refusals::Unread;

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
            .on::<BudgetsList, _>(&area)
            .on::<BudgetsSet, _>(&area)
            .on::<BudgetsDelete, _>(&area)
            .on::<UsageListModelRequests, _>(&area)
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
