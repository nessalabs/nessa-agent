mod news;
mod presence;
mod telling;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_pairing::application::pairing::{CredentialDevice, CredentialDeviceSource};
use nessa_auth_ports::application::ports::{AccessError, AccessReader};
use nessa_contract_machines::methods::{
    PhoneAlertsRemove, PhoneAlertsRemoveError, PhoneAlertsSet, PhoneAlertsSetError,
};
use nessa_contract_machines::shapes::{
    PhoneAlertEnvironment, PhoneAlertKind, PhoneAlertsRemoveParams, PhoneAlertsSetParams,
};
use nessa_device_pairing::alerts::application::{
    AlertChange, AlertKind, AlertsRefused, DeviceToken, Forgotten, PhoneAlerts, PushService,
    WantedAlerts,
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::{shapes::EmptyResult, SharedRefusal, MAX_REQUEST_ID_BYTES};

pub use news::{Moment, News, Waiting, Watched, RESTS_FOR_MS};
pub use presence::Connected;
pub use telling::{
    PhoneAlert, PhoneSees, SendsAlerts, Sent, SomethingChanged, TellsPhones, Unreadable,
};

pub struct PhoneAlertsArea {
    pub alerts: Option<Arc<dyn PhoneAlerts>>,
    pub devices: Arc<dyn CredentialDeviceSource>,
    pub access: Arc<dyn AccessReader>,
}

trait NotAPhone {
    const NOT_PAIRED: Self;
    const NOT_RECORDED: Self;
}

macro_rules! not_a_phone {
    ($($error:ident)*) => {$(
        impl NotAPhone for $error {
            const NOT_PAIRED: Self = Self::DeviceNotPaired;
            const NOT_RECORDED: Self = Self::AuditUnavailable;
        }
    )*};
}

not_a_phone! { PhoneAlertsSetError PhoneAlertsRemoveError }

impl PhoneAlertsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<PhoneAlertsSet, _>(&area)
            .on::<PhoneAlertsRemove, _>(&area)
    }

    async fn phones<E: NotAPhone>(
        &self,
        caller: &Caller,
        request: &str,
    ) -> Result<Arc<dyn PhoneAlerts>, Refused<E>> {
        if !(1..=MAX_REQUEST_ID_BYTES).contains(&request.len()) {
            return Err(Refused::Shared(SharedRefusal::InvalidRequest));
        }
        let Some(alerts) = &self.alerts else {
            return Err(Refused::Shared(SharedRefusal::NotSupported));
        };
        let device = self.devices.credential_device(caller.credential()).await;
        match device {
            Ok(Some(CredentialDevice::Phone)) => Ok(alerts.clone()),
            Ok(_) => Err(Refused::Because(E::NOT_PAIRED)),
            Err(_) => Err(Refused::Shared(SharedRefusal::Unavailable)),
        }
    }
}

async fn change<E: NotAPhone>(
    caller: &Caller,
    request: &str,
    make: impl FnOnce(AlertChange<'_>) -> Result<(), AlertsRefused> + Send + 'static,
) -> Result<EmptyResult, Refused<E>> {
    let [credential, by] = [caller.credential().as_str(), caller.principal().as_str()];
    let [credential, by, request] = [credential, by, request].map(str::to_owned);
    let made = nessa_telemetry::blocking(move || {
        make(AlertChange {
            credential: &credential,
            request: &request,
            by: &by,
        })
    });
    answered(made.await.unwrap_or(Err(AlertsRefused::NotConfirmed)))
}

fn answered<E: NotAPhone>(changed: Result<(), AlertsRefused>) -> Result<EmptyResult, Refused<E>> {
    match changed {
        Ok(()) => Ok(EmptyResult {}),
        Err(AlertsRefused::NotKept) => Err(Refused::Shared(SharedRefusal::Unavailable)),
        Err(AlertsRefused::NotConfirmed) => Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
        Err(AlertsRefused::NotRecorded) => Err(Refused::Because(E::NOT_RECORDED)),
    }
}

fn kind(kind: PhoneAlertKind) -> AlertKind {
    match kind {
        PhoneAlertKind::NeedsYou => AlertKind::NeedsYou,
        PhoneAlertKind::Finished => AlertKind::Finished,
        PhoneAlertKind::Failed => AlertKind::Failed,
        PhoneAlertKind::Handoff => AlertKind::Handoff,
    }
}

#[async_trait]
impl Handle<PhoneAlertsSet> for PhoneAlertsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PhoneAlertsSetParams,
    ) -> Result<EmptyResult, Refused<PhoneAlertsSetError>> {
        let phones = self.phones(caller, &params.request_id).await?;
        let token = DeviceToken::new(&params.device_token);
        let wanted = WantedAlerts {
            token: token.ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?,
            service: match params.environment {
                PhoneAlertEnvironment::Development => PushService::Development,
                PhoneAlertEnvironment::Production => PushService::Production,
            },
            kinds: params.kinds.into_iter().map(kind).collect(),
        };
        let request = params.request_id;
        let set = phones.clone();
        let answer = change(caller, &request, move |by| set.set(by, wanted)).await;
        match self.access.read(caller.credential()).await {
            Ok(kept) if kept.credential.revoked_at().is_none() => return answer,
            Ok(_) | Err(AccessError::CredentialRevoked) => {}
            Err(_) => return Err(Refused::UnknownShared(SharedRefusal::Unavailable)),
        }
        let forget = move |by: AlertChange<'_>| phones.forget(by, Forgotten::CredentialRevoked);
        let gone = change::<PhoneAlertsSetError>(caller, &request, forget).await;
        gone.map_err(|_| Refused::UnknownShared(SharedRefusal::Unavailable))?;
        Err(Refused::Shared(SharedRefusal::NotSignedIn))
    }
}

#[async_trait]
impl Handle<PhoneAlertsRemove> for PhoneAlertsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: PhoneAlertsRemoveParams,
    ) -> Result<EmptyResult, Refused<PhoneAlertsRemoveError>> {
        let phones = self.phones(caller, &params.request_id).await?;
        let forget = move |by: AlertChange<'_>| phones.forget(by, Forgotten::Asked);
        change(caller, &params.request_id, forget).await
    }
}
