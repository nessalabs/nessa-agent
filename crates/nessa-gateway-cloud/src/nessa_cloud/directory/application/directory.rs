use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use std::time::Duration;

use nessa_account_sign_in::application::Holding;
use nessa_auth_ports::application::ports::Clock;
use nessa_cloud_client::{is_reach_of, CallError, CallProblem};
use nessa_cloud_contract::{Device, Refusal};
use nessa_cloud_sealing::{from_text_32, to_text};
use nessa_device_pairing::application::{LinkingFollowsSignIn, LinkingSwitch, MachineName};
use tokio::sync::{Mutex, Notify};

use super::ports::{cause, AccountDevices, NewDescription};
use crate::nessa_cloud::application::{
    CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller, CloudConnectionWatcher,
    HeldConnections,
};
use crate::nessa_cloud::directory::domain::{
    is_due, next_sequence, Description, DirectoryState, NotListedReason, Reached, Told,
    FAILED_RETRY_MS,
};
use crate::nessa_cloud::domain::listed_name;

const POLL: Duration = Duration::from_secs(60);
const TRIES: usize = 2;

enum Change {
    Nothing,
    Described,
}

pub struct DirectoryInputs {
    pub connections: HeldConnections,
    pub devices: Arc<dyn AccountDevices>,
    pub linking: LinkingSwitch,
    pub reach: Option<Reached>,
    pub machine: Arc<dyn MachineName>,
    pub audit: Arc<dyn CloudAudit>,
    pub clock: Arc<dyn Clock>,
}

pub struct NessaCloudDirectory {
    inputs: DirectoryInputs,
    state: StdMutex<DirectoryState>,
    told: Mutex<Option<Told>>,
    changed: Notify,
    follows: OnceLock<Arc<dyn LinkingFollowsSignIn>>,
    not_followed: StdMutex<Option<(u64, u64)>>,
}

impl NessaCloudDirectory {
    pub fn new(inputs: DirectoryInputs) -> Self {
        Self {
            inputs,
            state: StdMutex::new(DirectoryState::NotListed(NotListedReason::Pending)),
            told: Mutex::default(),
            changed: Notify::new(),
            follows: OnceLock::new(),
            not_followed: StdMutex::default(),
        }
    }

    pub fn turns_on(&self, linking: Arc<dyn LinkingFollowsSignIn>) {
        let _ = self.follows.set(linking);
        self.changed.notify_one();
    }

    pub fn state(&self) -> DirectoryState {
        *lock(&self.state)
    }

    pub async fn run(directory: std::sync::Weak<Self>) {
        while let Some(directory) = directory.upgrade() {
            let mut linking = directory.inputs.linking.changes();
            directory.reconcile().await;
            tokio::select! {
                () = directory.changed.notified() => {}
                Ok(()) = linking.changed() => {}
                () = nessa_timer::clock::sleep(POLL) => {}
            }
        }
    }

    pub async fn reconcile(&self) {
        let mut told = self.told.lock().await;
        let Ok(Some(holding)) = self.inputs.connections.holds().await else {
            self.set(DirectoryState::NotListed(NotListedReason::Pending));
            return;
        };
        let sign_in = holding.pass().number();
        let now_ms = self.inputs.clock.unix_milliseconds();
        self.follow_sign_in(&holding, now_ms).await;
        let wanted = Description {
            name: listed_name(self.inputs.machine.machine_name()),
            reach: self.reach(),
        };
        if !is_due(told.as_ref(), sign_in, &wanted, now_ms) {
            return;
        }
        let is_unrecorded = told
            .as_ref()
            .is_some_and(|told| told.sign_in == sign_in && !told.worked);
        let worked = self.tells(&holding, &wanted, now_ms, is_unrecorded).await;
        self.set(if worked {
            wanted.state(now_ms)
        } else {
            DirectoryState::NotListed(NotListedReason::Failed)
        });
        *told = Some(Told {
            sign_in,
            description: wanted,
            at_ms: now_ms,
            worked,
        });
    }

    fn reach(&self) -> Result<Reached, NotListedReason> {
        if !self.inputs.linking.is_on() {
            return Err(NotListedReason::LinkingOff);
        }
        self.inputs.reach.clone().ok_or(NotListedReason::NoRelay)
    }

    async fn follow_sign_in(&self, holding: &Arc<Holding>, now_ms: u64) {
        let sign_in = holding.pass().number();
        let Some(linking) = self.follows.get() else {
            return;
        };
        let rests = lock(&self.not_followed).is_some_and(|(refused, at_ms)| {
            refused == sign_in && now_ms.saturating_sub(at_ms) < FAILED_RETRY_MS
        });
        if self.inputs.linking.is_on() || rests {
            return;
        }
        let still = {
            let holding = holding.clone();
            Arc::new(move || holding.may_go_on().is_ok())
        };
        let refused = linking.signed_in(still).await.err();
        if let Some(error) = refused {
            tracing::warn!(
                ?error,
                "linking could not follow the sign-in to Nessa Cloud"
            );
        }
        *lock(&self.not_followed) = refused.map(|_| (sign_in, now_ms));
    }

    async fn tells(
        &self,
        holding: &Arc<Holding>,
        wanted: &Description,
        now_ms: u64,
        is_unrecorded: bool,
    ) -> bool {
        let event = match self.agrees(holding, wanted, now_ms).await {
            Ok((_, Change::Nothing)) if !is_unrecorded => return true,
            Ok((device, _)) => CloudAuditEvent::DirectoryListed {
                revision: device.revision,
            },
            Err(_) if holding.may_go_on().is_err() => return false,
            Err(error) => CloudAuditEvent::DirectoryListFailed {
                cause: cause(&error),
            },
        };
        let worked = matches!(event, CloudAuditEvent::DirectoryListed { .. });
        self.audit(event).await && worked
    }

    async fn agrees(
        &self,
        holding: &Arc<Holding>,
        wanted: &Description,
        now_ms: u64,
    ) -> Result<(Device, Change), CallError> {
        let session = holding.pass().session();
        let mut tries = TRIES;
        loop {
            tries -= 1;
            let listed = self.inputs.devices.list(holding).await?;
            let own = listed.devices.iter();
            let own = own.clone().find(|one| one.device == session.device);
            let own = own.ok_or_else(|| {
                CallError::new(
                    CallProblem::AnswerNotUnderstood,
                    nessa_cloud_client::Applied::No,
                )
            })?;
            let native_key = wanted
                .reach
                .as_ref()
                .map(|reach| to_text(&reach.native_key));
            let is_signed = match (&own.reach, from_text_32(&own.signing)) {
                (Some(reach), Ok(signing)) => {
                    is_reach_of(&session.account, &session.device, &signing, reach)
                }
                _ => false,
            };
            if wanted.is_said_by(own, is_signed, &native_key.unwrap_or_default()) {
                return Ok((own.clone(), Change::Nothing));
            }
            let reach = wanted.reach.as_ref().ok();
            let description = NewDescription {
                revision: own.revision,
                name: &wanted.name,
                reach: reach.map(|reach| (reach, next_sequence(now_ms, own))),
            };
            match self.inputs.devices.describe(holding, description).await {
                Err(error)
                    if tries > 0 && matches!(error.refusal(), Some(Refusal::Changed { .. })) => {}
                answer => return answer.map(|device| (device, Change::Described)),
            }
        }
    }

    async fn audit(&self, event: CloudAuditEvent) -> bool {
        let now_ms = self.inputs.clock.unix_milliseconds();
        let recorded = self
            .inputs
            .audit
            .record(&CloudAuditRecord {
                operation_id: operation_id("directory-list", now_ms),
                caller: system_caller(),
                event,
            })
            .await
            .is_ok();
        if !recorded {
            tracing::warn!("nessa cloud directory audit unavailable");
        }
        recorded
    }

    fn set(&self, state: DirectoryState) {
        *lock(&self.state) = state;
    }
}

impl CloudConnectionWatcher for NessaCloudDirectory {
    fn connection_changed(&self) {
        self.changed.notify_one();
    }
}

fn system_caller() -> CloudCaller {
    CloudCaller {
        organization_id: "local".into(),
        principal_id: "nessa-cloud-directory".into(),
        credential_id: "nessa-cloud-directory".into(),
    }
}

pub(super) fn operation_id(operation: &str, now_ms: u64) -> String {
    let mut bytes = [0u8; 8];
    match getrandom::fill(&mut bytes) {
        Ok(()) => format!("{operation}-{now_ms}-{}", u64::from_be_bytes(bytes)),
        Err(_) => format!("{operation}-{now_ms}"),
    }
}

fn lock<T>(mutex: &StdMutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
