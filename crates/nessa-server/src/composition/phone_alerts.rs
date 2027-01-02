mod cloud;
mod sees;
mod wakes;

use self::{cloud::ThroughCloud, sees::OwnerSees, wakes::Wakes};
use super::cloud_account::CloudAccount;
use nessa_auth::application::ports::Clock;
use nessa_away::application::Handovers;
use nessa_deployment::application::{each_run, Scheduler};
use nessa_device_pairing::alerts::application::PhoneAlerts;
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_machines::phone_alerts::{Connected, TellsPhones};
use std::sync::Arc;

pub(super) struct Parts<'a> {
    pub(super) product: &'a ProductRouteState,
    pub(super) phones: Arc<dyn PhoneAlerts>,
    pub(super) connected: Arc<Connected>,
    pub(super) account: ByAccount,
    pub(super) handovers: Option<Arc<Handovers>>,
    pub(super) clock: Arc<dyn Clock>,
}

pub(super) struct ByAccount {
    pub(super) signed_in: Arc<nessa_account_sign_in::application::SignedIn>,
    pub(super) calls: nessa_account_sign_in::infrastructure::cloud::CloudCalls,
}

impl From<&CloudAccount> for ByAccount {
    fn from(account: &CloudAccount) -> Self {
        Self {
            signed_in: account.signed_in.clone(),
            calls: account.calls.clone(),
        }
    }
}

pub(super) fn start(parts: Parts<'_>, scheduler: &dyn Scheduler) {
    let Some(sees) = OwnerSees::of(parts.product, parts.handovers.clone(), &parts.clock) else {
        return;
    };
    let sees = Arc::new(sees);
    let wakes = Wakes::of(parts.product, parts.handovers.as_ref(), &sees);
    let sends = ThroughCloud {
        account: parts.account,
        computer: parts.product.gateway_id().as_str().to_owned(),
    };
    let tells = TellsPhones::new(
        parts.phones,
        parts.connected,
        sees,
        Arc::new(sends),
        parts.clock,
    );
    let alerts = Arc::new(tokio::sync::Mutex::new((tells, wakes)));
    scheduler.keep(
        "phone_alerts",
        each_run(alerts, |alerts| async move {
            let (tells, wakes) = &mut *alerts.lock().await;
            tells.run(wakes).await;
        }),
    );
}
