use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex as StdMutex,
};
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_device_pairing::application::MachineName;
use nessa_protocol::nessa_cloud::devices::validate_name;
use tokio::sync::{Mutex, Notify};

use super::ports::{DevicesControlClient, DevicesError, DirectoryStore, NativeRecordSigner};
use crate::nessa_cloud::application::{
    CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller, CloudConnectionWatcher,
    CloudDeparture, NessaCloudConnections,
};
use crate::nessa_cloud::directory::domain::{
    needs_put, next_seq, retry_due, DirectoryRecord, DirectoryState, ListingContent,
    NotListedReason,
};
use crate::nessa_cloud::domain::VerifiedCloudConnection;

pub const REMOVE_ATTEMPTS: usize = 3;
pub const REMOVE_DEADLINE: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_secs(60);
const FALLBACK_NAME: &str = "Nessa";

pub fn listed_name(machine: Option<String>) -> String {
    machine
        .filter(|name| validate_name(name).is_ok())
        .unwrap_or_else(|| FALLBACK_NAME.to_owned())
}

pub struct DirectoryInputs {
    pub connections: Arc<NessaCloudConnections>,
    pub store: Arc<dyn DirectoryStore>,
    pub client: Arc<dyn DevicesControlClient>,
    pub signer: Option<Arc<dyn NativeRecordSigner>>,
    pub linking: bool,
    pub relay: Option<String>,
    pub machine: Arc<dyn MachineName>,
    pub platform: &'static str,
    pub devices_url: String,
    pub audit: Arc<dyn CloudAudit>,
    pub clock: Arc<dyn Clock>,
}

pub struct NessaCloudDirectory {
    inputs: DirectoryInputs,
    state: StdMutex<DirectoryState>,
    failed_at_ms: StdMutex<Option<u64>>,
    serial: Mutex<()>,
    epoch: AtomicU64,
    changed: Notify,
}

impl NessaCloudDirectory {
    pub fn new(inputs: DirectoryInputs) -> Self {
        Self {
            inputs,
            state: StdMutex::new(DirectoryState::NotListed(NotListedReason::Pending)),
            failed_at_ms: StdMutex::new(None),
            serial: Mutex::new(()),
            epoch: AtomicU64::new(0),
            changed: Notify::new(),
        }
    }

    pub fn platform() -> &'static str {
        if cfg!(target_os = "macos") {
            "macos"
        } else if cfg!(target_os = "windows") {
            "windows"
        } else {
            "linux"
        }
    }

    pub fn state(&self) -> DirectoryState {
        *lock(&self.state)
    }

    pub async fn run(directory: std::sync::Weak<Self>) {
        while let Some(directory) = directory.upgrade() {
            directory.reconcile().await;
            tokio::select! {
                () = directory.changed.notified() => {}
                () = nessa_timer::clock::sleep(POLL) => {}
            }
        }
    }

    pub async fn reconcile(&self) {
        let epoch = self.epoch.load(Ordering::SeqCst);
        let Ok(Some((generation, connection))) = self.inputs.connections.current_connection().await
        else {
            return;
        };
        let _serial = self.serial.lock().await;
        if self.epoch.load(Ordering::SeqCst) != epoch {
            return;
        }
        let now_ms = self.inputs.clock.unix_milliseconds();
        let last = match self.inputs.store.load(generation).await {
            Ok(last) => last,
            Err(_) => {
                self.failed(now_ms);
                return;
            }
        };
        let content = match self.content(&connection) {
            Ok(content) => content,
            Err(reason) => {
                if last.is_some() {
                    self.withdraw(generation, &connection).await;
                }
                self.set(DirectoryState::NotListed(reason));
                return;
            }
        };
        let Ok(digest) = content.digest() else {
            self.failed(now_ms);
            return;
        };
        if !needs_put(last.as_ref(), &digest, now_ms) {
            if let Some(last) = last {
                self.set(DirectoryState::Listed {
                    seq: last.seq,
                    at_ms: last.listed_at_ms,
                });
            }
            return;
        }
        if self.state() == DirectoryState::NotListed(NotListedReason::Failed)
            && !retry_due(*lock(&self.failed_at_ms), now_ms)
        {
            return;
        }
        self.list(
            generation,
            &connection,
            &content,
            digest,
            last.as_ref(),
            now_ms,
        )
        .await;
    }

    pub async fn remove(
        &self,
        generation: u64,
        connection: &VerifiedCloudConnection,
        caller: &CloudCaller,
    ) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
        let _serial = self.serial.lock().await;
        let deleted = nessa_timer::clock::timeout(REMOVE_DEADLINE, async {
            let mut last = DevicesError::Offline;
            for _ in 0..REMOVE_ATTEMPTS {
                match self.delete(connection).await {
                    Ok(()) => return Ok(()),
                    Err(error) => last = error,
                }
            }
            Err(last)
        })
        .await
        .unwrap_or(Err(DevicesError::Offline));
        let event = match deleted {
            Ok(()) => CloudAuditEvent::DirectoryRemoved,
            Err(error) => CloudAuditEvent::DirectoryRemoveFailed {
                cause: error.cause(),
            },
        };
        self.audit(caller.clone(), "directory-remove", event).await;
        let _ = self.inputs.store.delete(generation).await;
        self.set(DirectoryState::NotListed(NotListedReason::Pending));
    }

    fn content(
        &self,
        connection: &VerifiedCloudConnection,
    ) -> Result<ListingContent, NotListedReason> {
        let signer = match (&self.inputs.signer, self.inputs.linking) {
            (Some(signer), true) => signer,
            _ => return Err(NotListedReason::LinkingOff),
        };
        let relay = self.inputs.relay.clone().ok_or(NotListedReason::NoRelay)?;
        let name = listed_name(self.inputs.machine.machine_name());
        Ok(ListingContent {
            user_id: connection.account().user_id().to_owned(),
            account_key: *connection.gateway_key().as_bytes(),
            native_key: signer.native_key(),
            name,
            platform: self.inputs.platform.to_owned(),
            relay,
        })
    }

    async fn list(
        &self,
        generation: u64,
        connection: &VerifiedCloudConnection,
        content: &ListingContent,
        digest: [u8; 32],
        last: Option<&DirectoryRecord>,
        now_ms: u64,
    ) {
        let mut seq = next_seq(now_ms, last);
        let mut result = self.put(connection, content, seq, now_ms).await;
        if let Err(DevicesError::StaleSeq { current }) = result {
            seq = current + 1;
            result = self.put(connection, content, seq, now_ms).await;
        }
        let event = match result {
            Ok(listed) => {
                seq = listed;
                CloudAuditEvent::DirectoryListed { seq }
            }
            Err(error) => CloudAuditEvent::DirectoryListFailed {
                cause: error.cause(),
            },
        };
        let listed = matches!(event, CloudAuditEvent::DirectoryListed { .. });
        if !self.audit(system_caller(), "directory-list", event).await || !listed {
            self.failed(now_ms);
            return;
        }
        let record = DirectoryRecord {
            seq,
            digest,
            listed_at_ms: now_ms,
        };
        if self.inputs.store.save(generation, &record).await.is_err() {
            self.failed(now_ms);
            return;
        }
        *lock(&self.failed_at_ms) = None;
        self.set(DirectoryState::Listed { seq, at_ms: now_ms });
    }

    async fn put(
        &self,
        connection: &VerifiedCloudConnection,
        content: &ListingContent,
        seq: u64,
        now_ms: u64,
    ) -> Result<u64, DevicesError> {
        let record = content.record(seq, now_ms);
        let digest = record
            .digest()
            .map_err(|_| DevicesError::Refused("invalid_request"))?;
        let signature = self
            .inputs
            .signer
            .as_ref()
            .and_then(|signer| signer.sign_record(&digest))
            .ok_or(DevicesError::Refused("native_signature_unavailable"))?;
        self.inputs
            .client
            .put_record(
                &self.inputs.devices_url,
                connection.admission_token(),
                &record,
                &signature,
            )
            .await
    }

    async fn delete(&self, connection: &VerifiedCloudConnection) -> Result<(), DevicesError> {
        self.inputs
            .client
            .delete_record(&self.inputs.devices_url, connection.admission_token())
            .await
    }

    async fn withdraw(&self, generation: u64, connection: &VerifiedCloudConnection) {
        let event = match self.delete(connection).await {
            Ok(()) => {
                let _ = self.inputs.store.delete(generation).await;
                CloudAuditEvent::DirectoryRemoved
            }
            Err(error) => CloudAuditEvent::DirectoryRemoveFailed {
                cause: error.cause(),
            },
        };
        self.audit(system_caller(), "directory-remove", event).await;
    }

    async fn audit(&self, caller: CloudCaller, operation: &str, event: CloudAuditEvent) -> bool {
        let operation_id = operation_id(operation, self.inputs.clock.unix_milliseconds());
        let recorded = self
            .inputs
            .audit
            .record(&CloudAuditRecord {
                operation_id,
                caller,
                event,
            })
            .await
            .is_ok();
        if !recorded {
            tracing::warn!(operation, "nessa cloud directory audit unavailable");
        }
        recorded
    }

    fn failed(&self, now_ms: u64) {
        *lock(&self.failed_at_ms) = Some(now_ms);
        self.set(DirectoryState::NotListed(NotListedReason::Failed));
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

#[async_trait]
impl CloudDeparture for NessaCloudDirectory {
    async fn departing(
        &self,
        generation: u64,
        connection: &VerifiedCloudConnection,
        caller: &CloudCaller,
    ) {
        self.remove(generation, connection, caller).await;
    }
}

fn system_caller() -> CloudCaller {
    CloudCaller {
        organization_id: "local".into(),
        principal_id: "nessa-cloud-directory".into(),
        credential_id: "nessa-cloud-directory".into(),
    }
}

fn operation_id(operation: &str, now_ms: u64) -> String {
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
