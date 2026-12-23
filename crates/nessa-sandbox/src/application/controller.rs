use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use nessa_deployment_core::{
    Applied, CellId, DeploymentId, Epoch, Fenced, Revision, StoreIncarnation,
};

use super::{
    audit::{
        EffectKind, EffectOutcome, Initiator, SandboxAction, SandboxAudit, SandboxAuditError,
        SandboxAuditEvent, SandboxEffect, UploadEnd, UploadEndedEvent,
    },
    bootstrap_token, AllowSet, Asked, Destroyed, EgressAllowSet, EgressError, InstanceState,
    Listed, PresignedUpload, RunnerTokens, SandboxError, SandboxProvider, SandboxRecord,
    SandboxSecrets, SandboxState, SandboxStore, SandboxStoreError, SecretError, SignError,
    SnapshotRequest, Stored,
};
use crate::domain::{
    lifecycle::{self, Decide, Hello, HelloRefusal, ResetRefusal, Wake, WakeRefusal},
    EgressRule, EnvName, EnvValue, ImageRef, InstanceKey, InstanceNonce, SandboxId, SandboxIdError,
    SandboxLabels, SandboxSize, SandboxSpec, SnapshotRef,
};

pub const RUNNER_URL: &str = "NESSA_RUNNER_URL";
pub const BOOTSTRAP_TOKEN: &str = "NESSA_BOOTSTRAP_TOKEN";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ControllerTerm {
    pub epoch: Epoch,
    pub store: StoreIncarnation,
    pub deployment: DeploymentId,
    pub cell: CellId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpecTemplate {
    pub image: ImageRef,
    pub size: SandboxSize,
    pub runner_url: String,
    pub outside: Vec<EgressRule>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Budgets {
    pub wake: Duration,
    pub lost_runner: Duration,
    pub give_up: Duration,
}

impl Default for Budgets {
    fn default() -> Self {
        Self {
            wake: Duration::from_secs(180),
            lost_runner: Duration::from_secs(90),
            give_up: Duration::from_secs(300),
        }
    }
}

pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

pub fn wall_clock() -> Clock {
    Arc::new(|| {
        nessa_timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or(0)
    })
}

#[async_trait]
pub trait SnapshotUploads: Send + Sync + 'static {
    async fn presign(&self, key: &InstanceKey) -> Result<Option<PresignedUpload>, ControllerError>;

    async fn discard(&self, _upload: &str) -> Result<(), SandboxError> {
        Ok(())
    }

    async fn unnamed(
        &self,
        _named: &BTreeSet<String>,
        _now_ms: u64,
    ) -> Result<Vec<String>, SandboxError> {
        Ok(Vec::new())
    }
}

pub struct NativeSnapshots;

#[async_trait]
impl SnapshotUploads for NativeSnapshots {
    async fn presign(
        &self,
        _key: &InstanceKey,
    ) -> Result<Option<PresignedUpload>, ControllerError> {
        Ok(None)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Closing {
    Sleeping,
    Reset,
    Destroyed,
    Superseded,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunnerSnapshot {
    pub bytes: u64,
    pub sha256: [u8; 32],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Presence {
    Connected,
    AbsentFor(Duration),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RunHold(pub u64);

#[async_trait]
pub trait RunnerLink: Send + Sync {
    fn presence(&self, key: &InstanceKey) -> Presence;

    fn connected(&self, key: &InstanceKey) -> bool {
        self.presence(key) == Presence::Connected
    }

    fn close(&self, key: &InstanceKey, why: Closing);
    fn hold_runs(&self, key: &InstanceKey) -> Option<RunHold>;
    fn release_runs(&self, key: &InstanceKey, hold: RunHold);
    async fn snapshot(
        &self,
        key: &InstanceKey,
        hold: RunHold,
        upload: Option<PresignedUpload>,
    ) -> Result<RunnerSnapshot, ControllerError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ControllerError {
    NotLeading,
    Raced,
    NotServing,
    Refused(Refusal),
    Store(SandboxStoreError),
    Provider(SandboxError),
    Secret(SecretError),
    Sign(SignError),
    Egress(EgressError),
    Runner(String),
    Invalid(String),
    Audit {
        failure: SandboxAuditError,
        also: Option<Box<ControllerError>>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Wake(WakeRefusal),
    Reset(ResetRefusal),
}

impl ControllerError {
    pub fn word(&self) -> &'static str {
        match self {
            Self::NotLeading => "not_leading",
            Self::Raced => "raced",
            Self::NotServing => "not_serving",
            Self::Refused(_) => "refused",
            Self::Store(_) => "store",
            Self::Provider(_) => "provider",
            Self::Secret(_) => "secret",
            Self::Sign(_) => "sign",
            Self::Egress(_) => "egress",
            Self::Runner(_) => "runner",
            Self::Invalid(_) => "invalid",
            Self::Audit { also: None, .. } => "audit",
            Self::Audit {
                also: Some(also), ..
            } => also.word(),
        }
    }
}

impl fmt::Display for ControllerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLeading => formatter.write_str("this replica no longer leads"),
            Self::Raced => formatter.write_str("the sandbox record changed meanwhile"),
            Self::NotServing => formatter.write_str("the sandbox has no serving runner"),
            Self::Refused(refusal) => write!(formatter, "refused: {refusal:?}"),
            Self::Store(error) => error.fmt(formatter),
            Self::Provider(error) => error.fmt(formatter),
            Self::Secret(error) => error.fmt(formatter),
            Self::Sign(error) => error.fmt(formatter),
            Self::Egress(error) => error.fmt(formatter),
            Self::Runner(detail) => write!(formatter, "runner: {detail}"),
            Self::Invalid(detail) => write!(formatter, "invalid sandbox request: {detail}"),
            Self::Audit {
                failure,
                also: None,
            } => failure.fmt(formatter),
            Self::Audit {
                failure,
                also: Some(also),
            } => write!(formatter, "{failure}; and {also}"),
        }
    }
}

impl std::error::Error for ControllerError {}

impl From<SandboxStoreError> for ControllerError {
    fn from(error: SandboxStoreError) -> Self {
        Self::Store(error)
    }
}

impl From<SandboxError> for ControllerError {
    fn from(error: SandboxError) -> Self {
        Self::Provider(error)
    }
}

impl From<SandboxIdError> for ControllerError {
    fn from(error: SandboxIdError) -> Self {
        Self::Invalid(error.to_string())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Woken {
    Asked(InstanceKey),
    AlreadyLive(InstanceKey),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Admitted {
    pub key: InstanceKey,
    pub instance: InstanceNonce,
    pub conversation: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Swept {
    pub rolled_forward: Vec<SandboxId>,
    pub timed_out: Vec<SandboxId>,
    pub settled: Vec<SandboxId>,
    pub abandoned: Vec<SandboxId>,
    pub destroyed: Vec<InstanceKey>,
    pub failed: Vec<(SandboxId, ControllerError)>,
    pub uploads_ended: Vec<String>,
    pub uploads_unread: Option<String>,
}

pub struct ControllerParts {
    pub term: ControllerTerm,
    pub store: Arc<dyn SandboxStore>,
    pub provider: Arc<dyn SandboxProvider>,
    pub secrets: Arc<dyn SandboxSecrets>,
    pub tokens: RunnerTokens,
    pub egress: EgressAllowSet,
    pub uploads: Arc<dyn SnapshotUploads>,
    pub template: SpecTemplate,
    pub budgets: Budgets,
    pub clock: Clock,
    pub audit: Arc<dyn SandboxAudit>,
}

pub struct SandboxController {
    parts: ControllerParts,
}

enum Write {
    Committed(Revision),
    Raced,
}

struct Trail {
    initiator: Initiator,
    failed: Option<SandboxAuditError>,
}

impl Trail {
    fn new(initiator: Initiator) -> Self {
        Self {
            initiator,
            failed: None,
        }
    }

    fn finish<T>(self, result: Result<T, ControllerError>) -> Result<T, ControllerError> {
        match (self.failed, result) {
            (None, result) => result,
            (Some(failure), Ok(_)) => Err(ControllerError::Audit {
                failure,
                also: None,
            }),
            (Some(failure), Err(also)) => Err(ControllerError::Audit {
                failure,
                also: Some(Box::new(also)),
            }),
        }
    }
}

impl SandboxController {
    pub fn new(parts: ControllerParts) -> Self {
        Self { parts }
    }

    pub fn term(&self) -> &ControllerTerm {
        &self.parts.term
    }

    pub fn egress(&self) -> &EgressAllowSet {
        &self.parts.egress
    }

    pub fn tokens(&self) -> &RunnerTokens {
        &self.parts.tokens
    }

    pub fn budgets(&self) -> Budgets {
        self.parts.budgets
    }

    pub fn record(&self, conversation: &str) -> Result<Option<SandboxRecord>, ControllerError> {
        let sandbox = SandboxId::for_conversation(conversation)?;
        Ok(self.parts.store.load(&sandbox)?.map(|stored| stored.record))
    }

    pub fn now_ms(&self) -> u64 {
        (self.parts.clock)()
    }

    fn decide(&self) -> Decide {
        Decide {
            store: self.parts.term.store,
            now_ms: self.now_ms(),
        }
    }

    fn write(
        &self,
        trail: &mut Trail,
        action: SandboxAction,
        current: Option<&Stored>,
        record: &SandboxRecord,
    ) -> Result<Write, ControllerError> {
        let expected = current.map(|stored| stored.revision);
        match self
            .parts
            .store
            .apply(self.parts.term.epoch, &record.sandbox, expected, record)?
        {
            Applied::Committed(revision) => {
                self.audit(
                    trail,
                    SandboxAuditEvent {
                        sandbox: record.sandbox.clone(),
                        action,
                        initiator: trail.initiator.clone(),
                        epoch: self.parts.term.epoch,
                        before: current.map(|stored| stored.record.clone()),
                        after: Some(record.clone()),
                        revision: Some(revision),
                        instance: record.instance_key(),
                        effect: None,
                    },
                );
                Ok(Write::Committed(revision))
            }
            Applied::Conflict => Ok(Write::Raced),
            Applied::Deposed => Err(ControllerError::NotLeading),
        }
    }

    fn audit(&self, trail: &mut Trail, event: SandboxAuditEvent) {
        if let Err(failure) = self.parts.audit.record(event) {
            tracing::warn!(%failure, "a sandbox transition was not audited");
            trail.failed.get_or_insert(failure);
        }
    }

    fn committed(
        &self,
        trail: &mut Trail,
        action: SandboxAction,
        current: Option<&Stored>,
        record: &SandboxRecord,
    ) -> Result<Revision, ControllerError> {
        match self.write(trail, action, current, record)? {
            Write::Committed(revision) => Ok(revision),
            Write::Raced => Err(ControllerError::Raced),
        }
    }

    pub fn acquire(&self) -> Result<Vec<SandboxId>, ControllerError> {
        let mut trail = Trail::new(Initiator::Leader);
        let acquired = self.acquire_in(&mut trail);
        trail.finish(acquired)
    }

    fn acquire_in(&self, trail: &mut Trail) -> Result<Vec<SandboxId>, ControllerError> {
        if self.parts.store.raise(self.parts.term.epoch)? == Fenced::Deposed {
            return Err(ControllerError::NotLeading);
        }
        let mut rolled = Vec::new();
        for stored in self.parts.store.list()? {
            if let Some(next) = lifecycle::roll_forward(&stored.record, self.decide()) {
                if let Write::Committed(_) =
                    self.write(trail, SandboxAction::RollForward, Some(&stored), &next)?
                {
                    rolled.push(next.sandbox);
                }
            }
        }
        Ok(rolled)
    }

    fn spec(&self, key: &InstanceKey, allow: &AllowSet) -> Result<SandboxSpec, ControllerError> {
        let template = &self.parts.template;
        let mut egress = template.outside.clone();
        for rule in allow.rules() {
            if !egress.contains(&rule) {
                egress.push(rule);
            }
        }
        let environment = BTreeMap::from([
            (
                EnvName::new(RUNNER_URL)?,
                EnvValue::Literal(template.runner_url.clone()),
            ),
            (
                EnvName::new(BOOTSTRAP_TOKEN)?,
                EnvValue::Secret(bootstrap_token(&key.name())),
            ),
        ]);
        Ok(SandboxSpec {
            image: template.image.clone(),
            size: template.size,
            egress,
            environment,
            labels: SandboxLabels {
                deployment: self.parts.term.deployment.clone(),
                cell: self.parts.term.cell.clone(),
                conversation: key.sandbox.conversation().to_owned(),
                store: key.store,
                generation: key.generation,
            },
        })
    }

    pub async fn wake(
        &self,
        conversation: &str,
        initiator: Initiator,
    ) -> Result<Woken, ControllerError> {
        let mut trail = Trail::new(initiator);
        let woken = self.wake_in(&mut trail, conversation).await;
        trail.finish(woken)
    }

    async fn wake_in(
        &self,
        trail: &mut Trail,
        conversation: &str,
    ) -> Result<Woken, ControllerError> {
        let sandbox = SandboxId::for_conversation(conversation)?;
        let allow = self
            .parts
            .egress
            .derive(conversation)
            .await
            .map_err(ControllerError::Egress)?;
        let current = self.parts.store.load(&sandbox)?;
        let provider = self.parts.provider.capabilities().kind;
        let planned = lifecycle::wake(
            &sandbox,
            current.as_ref().map(|stored| &stored.record),
            provider,
            [0; 32],
            self.decide(),
        )
        .map_err(|refusal| ControllerError::Refused(Refusal::Wake(refusal)))?;
        let (next, restore_from) = match planned {
            Wake::AlreadyLive => {
                let record = current.map(|stored| stored.record);
                return record
                    .map(|record| Woken::AlreadyLive(record.instance_key()))
                    .ok_or(ControllerError::Raced);
            }
            Wake::Ask { next, restore_from } => (next, restore_from),
        };
        let key = next.instance_key();
        let spec = self.spec(&key, &allow)?;
        let next = SandboxRecord {
            spec_digest: spec.digest(),
            ..*next
        };
        let token = self
            .parts
            .tokens
            .bootstrap(
                &key,
                self.now_ms()
                    .saturating_add(millis(self.parts.budgets.wake)),
            )
            .map_err(ControllerError::Sign)?;
        self.parts
            .secrets
            .write(&bootstrap_token(&key.name()), token.as_bytes())
            .map_err(ControllerError::Secret)?;
        let revision = match self.write(trail, SandboxAction::Wake, current.as_ref(), &next) {
            Ok(Write::Committed(revision)) => revision,
            Ok(Write::Raced) => {
                self.forget_unless_named(&key);
                return Err(ControllerError::Raced);
            }
            Err(error) => {
                self.forget_unless_named(&key);
                return Err(error);
            }
        };
        let asked = match &restore_from {
            Some(snapshot) => self.parts.provider.restore(&key, &spec, snapshot).await,
            None => self.parts.provider.create(&key, &spec).await,
        };
        match asked {
            Ok(_) | Err(SandboxError::Unavailable(_) | SandboxError::Uncertain(_)) => {
                Ok(Woken::Asked(key))
            }
            Err(refused) => {
                let abandoned = SandboxRecord {
                    state: SandboxState::Asleep,
                    ..next.clone()
                };
                let asked = Stored {
                    revision,
                    record: next,
                };
                let _ = self.write(
                    trail,
                    SandboxAction::WakeRefusedByProvider,
                    Some(&asked),
                    &abandoned,
                )?;
                self.forget_bootstrap(&key);
                Err(ControllerError::Provider(refused))
            }
        }
    }

    fn forget_unless_named(&self, key: &InstanceKey) {
        match self.parts.store.load(&key.sandbox) {
            Ok(Some(stored)) if stored.record.instance_key() == *key => {}
            Ok(_) => self.forget_bootstrap(key),
            Err(error) => {
                tracing::info!(%error, sandbox = %key, "bootstrap secret kept: the record could not be read");
            }
        }
    }

    fn forget_bootstrap(&self, key: &InstanceKey) {
        if let Err(error) = self.parts.secrets.delete(&bootstrap_token(&key.name())) {
            tracing::warn!(%error, sandbox = %key, "bootstrap token secret not deleted");
        }
    }

    pub fn admit(
        &self,
        key: &InstanceKey,
        instance: InstanceNonce,
    ) -> Result<Result<Admitted, HelloRefusal>, ControllerError> {
        let stored = self.parts.store.load(&key.sandbox)?;
        let current = stored.as_ref().map(|stored| &stored.record);
        match lifecycle::hello(current, key, instance, self.decide()) {
            Hello::Refuse(refusal) => Ok(Err(refusal)),
            Hello::Accept { next } => {
                let mut trail = Trail::new(Initiator::Runner(key.clone()));
                let admitted = self
                    .committed(&mut trail, SandboxAction::Admit, stored.as_ref(), &next)
                    .map(|_| {
                        self.forget_bootstrap(key);
                        Ok(Admitted {
                            key: key.clone(),
                            instance,
                            conversation: key.sandbox.conversation().to_owned(),
                        })
                    });
                trail.finish(admitted)
            }
        }
    }

    pub fn serving(
        &self,
        key: &InstanceKey,
        instance: InstanceNonce,
    ) -> Result<bool, ControllerError> {
        Ok(self
            .parts
            .store
            .load(&key.sandbox)?
            .is_some_and(|stored| {
                stored.record.instance_key() == *key
                    && stored.record.store == self.parts.term.store
                    && matches!(stored.record.state, SandboxState::Awake { instance: bound, .. } if bound == instance)
            }))
    }

    pub async fn sleep(
        &self,
        conversation: &str,
        initiator: Initiator,
        link: &dyn RunnerLink,
    ) -> Result<SnapshotRef, ControllerError> {
        let mut trail = Trail::new(initiator);
        let slept = self.sleep_in(&mut trail, conversation, link).await;
        trail.finish(slept)
    }

    async fn sleep_in(
        &self,
        trail: &mut Trail,
        conversation: &str,
        link: &dyn RunnerLink,
    ) -> Result<SnapshotRef, ControllerError> {
        let sandbox = SandboxId::for_conversation(conversation)?;
        let asked = self
            .parts
            .store
            .load(&sandbox)?
            .ok_or(ControllerError::NotServing)?;
        let key = asked.record.instance_key();
        if !matches!(asked.record.state, SandboxState::Awake { .. })
            || asked.record.store != self.parts.term.store
            || !link.connected(&key)
        {
            return Err(ControllerError::NotServing);
        }
        let Some(hold) = link.hold_runs(&key) else {
            return Err(ControllerError::NotServing);
        };
        let held = HeldRuns {
            link,
            key: &key,
            hold,
        };
        let upload = self.parts.uploads.presign(&key).await?;
        let taken = match link.snapshot(&key, hold, upload.clone()).await {
            Ok(taken) => taken,
            Err(error) => {
                self.abandon(trail, &key, &upload, &error).await;
                return Err(error);
            }
        };
        let snapshot = self.provider_snapshot(trail, &key, upload).await?;
        if snapshot.bytes != taken.bytes || snapshot.sha256 != taken.sha256 {
            tracing::warn!(
                sandbox = %key,
                runner_bytes = taken.bytes,
                provider_bytes = snapshot.bytes,
                "the runner and the provider describe the snapshot differently; the provider's is kept"
            );
        }
        let stopped = self
            .stop_with(trail, SandboxAction::Sleep, &asked, snapshot, link)
            .await;
        drop(held);
        stopped
    }

    async fn end_upload(&self, trail: &mut Trail, upload: &str, end: UploadEnd) -> EffectOutcome {
        let outcome = match self.parts.uploads.discard(upload).await {
            Ok(()) => {
                tracing::info!(upload, ?end, "an upload that is no snapshot was deleted");
                EffectOutcome::Asked
            }
            Err(error) => {
                tracing::warn!(%error, upload, ?end, "an upload that is no snapshot was not deleted");
                EffectOutcome::Failed(error.to_string())
            }
        };
        let event = UploadEndedEvent {
            upload: upload.to_owned(),
            end: end.clone(),
            initiator: trail.initiator.clone(),
            epoch: self.parts.term.epoch,
            outcome: outcome.clone(),
        };
        if let Err(failure) = self.parts.audit.upload_ended(event) {
            tracing::warn!(%failure, upload, ?end, ?outcome, "the end of an upload was not audited");
            trail.failed.get_or_insert(failure);
        }
        outcome
    }

    async fn abandon(
        &self,
        trail: &mut Trail,
        key: &InstanceKey,
        upload: &Option<PresignedUpload>,
        why: &ControllerError,
    ) {
        if let Some(upload) = upload {
            let end = UploadEnd::Abandoned {
                instance: key.clone(),
                why: why.to_string(),
            };
            self.end_upload(trail, &upload.id, end).await;
        }
    }

    async fn provider_snapshot(
        &self,
        trail: &mut Trail,
        key: &InstanceKey,
        upload: Option<PresignedUpload>,
    ) -> Result<SnapshotRef, ControllerError> {
        let request = SnapshotRequest {
            upload: upload.clone(),
        };
        match self.parts.provider.snapshot(key, request).await {
            Ok(snapshot) => Ok(snapshot),
            Err(error) => {
                let error = ControllerError::from(error);
                self.abandon(trail, key, &upload, &error).await;
                Err(error)
            }
        }
    }

    async fn end_unnamed_uploads(&self, trail: &mut Trail, swept: &mut Swept) {
        let named = match self.parts.store.list() {
            Ok(records) => records
                .into_iter()
                .filter_map(|stored| stored.record.snapshot.map(|snapshot| snapshot.id))
                .collect::<BTreeSet<_>>(),
            Err(error) => {
                tracing::warn!(%error, "the sandbox records were not read, so no upload was ended");
                swept.uploads_unread = Some(error.to_string());
                return;
            }
        };
        match self.parts.uploads.unnamed(&named, self.now_ms()).await {
            Ok(unnamed) => {
                for upload in unnamed {
                    let outcome = self.end_upload(trail, &upload, UploadEnd::Unnamed).await;
                    if outcome == EffectOutcome::Asked {
                        swept.uploads_ended.push(upload);
                    }
                }
            }
            Err(error) => {
                tracing::warn!(%error, "the snapshot folder was not listed, so no upload was ended");
                swept.uploads_unread = Some(error.to_string());
            }
        }
    }

    async fn stop_with(
        &self,
        trail: &mut Trail,
        action: SandboxAction,
        asked: &Stored,
        snapshot: SnapshotRef,
        link: &dyn RunnerLink,
    ) -> Result<SnapshotRef, ControllerError> {
        let key = asked.record.instance_key();
        let Some(stopping) =
            lifecycle::commit_snapshot(&asked.record, snapshot.clone(), self.decide())
        else {
            self.drop_snapshot(trail, action, &key, &snapshot).await;
            return Err(ControllerError::Raced);
        };
        match self.write(trail, action, Some(asked), &stopping.next) {
            Ok(Write::Committed(_)) => {}
            Ok(Write::Raced) => {
                self.drop_snapshot(trail, action, &key, &snapshot).await;
                return Err(ControllerError::Raced);
            }
            Err(error) => {
                self.drop_unreferenced(trail, action, &key, &snapshot).await;
                return Err(error);
            }
        }
        link.close(&key, Closing::Sleeping);
        if let Err(error) = self.parts.provider.stop(&key).await {
            tracing::info!(%error, sandbox = %key, "stop not asked; the sweep asks again");
        }
        if let Some(replaced) = stopping.replaced {
            self.drop_snapshot(trail, action, &key, &replaced).await;
        }
        Ok(snapshot)
    }

    async fn give_up(
        &self,
        trail: &mut Trail,
        lost: &Stored,
        link: &dyn RunnerLink,
    ) -> Result<(), ControllerError> {
        let key = lost.record.instance_key();
        let Some(stopping) = lifecycle::give_up(&lost.record, self.decide()) else {
            return Err(ControllerError::Raced);
        };
        match self.write(trail, SandboxAction::RunnerGivenUp, Some(lost), &stopping)? {
            Write::Committed(_) => {}
            Write::Raced => return Err(ControllerError::Raced),
        }
        link.close(&key, Closing::Sleeping);
        if let Err(error) = self.parts.provider.stop(&key).await {
            tracing::info!(%error, sandbox = %key, "stop not asked; the sweep asks again");
        }
        Ok(())
    }

    async fn drop_unreferenced(
        &self,
        trail: &mut Trail,
        action: SandboxAction,
        key: &InstanceKey,
        snapshot: &SnapshotRef,
    ) {
        match self.parts.store.load(&key.sandbox) {
            Ok(stored) => {
                let kept = stored
                    .and_then(|stored| stored.record.snapshot)
                    .is_some_and(|kept| kept.id == snapshot.id);
                if !kept {
                    self.drop_snapshot(trail, action, key, snapshot).await;
                }
            }
            Err(error) => {
                tracing::warn!(%error, snapshot = %snapshot.id, "snapshot kept: the record could not be read");
            }
        }
    }

    async fn drop_snapshot(
        &self,
        trail: &mut Trail,
        action: SandboxAction,
        key: &InstanceKey,
        snapshot: &SnapshotRef,
    ) {
        let outcome = match self.parts.provider.delete_snapshot(snapshot).await {
            Ok(Asked::Asked) => EffectOutcome::Asked,
            Err(error) => {
                tracing::warn!(%error, snapshot = %snapshot.id, "snapshot not deleted");
                EffectOutcome::Failed(error.to_string())
            }
        };
        self.effect(
            trail,
            action,
            key,
            EffectKind::DeleteSnapshot(snapshot.clone()),
            outcome,
        );
    }

    fn effect(
        &self,
        trail: &mut Trail,
        action: SandboxAction,
        key: &InstanceKey,
        kind: EffectKind,
        outcome: EffectOutcome,
    ) {
        self.audit(
            trail,
            SandboxAuditEvent {
                sandbox: key.sandbox.clone(),
                action,
                initiator: trail.initiator.clone(),
                epoch: self.parts.term.epoch,
                before: None,
                after: None,
                revision: None,
                instance: key.clone(),
                effect: Some(SandboxEffect { kind, outcome }),
            },
        );
    }

    pub async fn reset(
        &self,
        conversation: &str,
        initiator: Initiator,
        link: &dyn RunnerLink,
    ) -> Result<(), ControllerError> {
        let mut trail = Trail::new(initiator);
        let reset = self.reset_in(&mut trail, conversation, link).await;
        trail.finish(reset)
    }

    async fn reset_in(
        &self,
        trail: &mut Trail,
        conversation: &str,
        link: &dyn RunnerLink,
    ) -> Result<(), ControllerError> {
        let sandbox = SandboxId::for_conversation(conversation)?;
        let Some(stored) = self.parts.store.load(&sandbox)? else {
            return Ok(());
        };
        let reset = lifecycle::reset(&stored.record, self.decide())
            .map_err(|refusal| ControllerError::Refused(Refusal::Reset(refusal)))?;
        self.committed(trail, SandboxAction::Reset, Some(&stored), &reset.next)?;
        link.close(&reset.retire, Closing::Reset);
        self.destroy_instance(trail, SandboxAction::Reset, &reset.retire, link)
            .await;
        if let Some(discarded) = reset.discarded {
            self.drop_snapshot(trail, SandboxAction::Reset, &reset.retire, &discarded)
                .await;
        }
        Ok(())
    }

    pub async fn destroy(
        &self,
        conversation: &str,
        initiator: Initiator,
        link: &dyn RunnerLink,
    ) -> Result<(), ControllerError> {
        let mut trail = Trail::new(initiator);
        let destroyed = self.destroy_in(&mut trail, conversation, link).await;
        trail.finish(destroyed)
    }

    async fn destroy_in(
        &self,
        trail: &mut Trail,
        conversation: &str,
        link: &dyn RunnerLink,
    ) -> Result<(), ControllerError> {
        let sandbox = SandboxId::for_conversation(conversation)?;
        let stored = self.parts.store.load(&sandbox)?;
        let destroy = lifecycle::destroy(
            &sandbox,
            stored.as_ref().map(|stored| &stored.record),
            self.parts.provider.capabilities().kind,
            self.decide(),
        );
        if let Some(next) = &destroy.next {
            self.committed(trail, SandboxAction::Destroy, stored.as_ref(), next)?;
        }
        if let Some(stored) = &stored {
            let key = stored.record.instance_key();
            link.close(&key, Closing::Destroyed);
            self.destroy_instance(trail, SandboxAction::Destroy, &key, link)
                .await;
            if let Some(discarded) = &destroy.discarded {
                self.drop_snapshot(trail, SandboxAction::Destroy, &key, discarded)
                    .await;
            }
        }
        for listed in self.parts.provider.list(&sandbox).await? {
            link.close(&listed.key, Closing::Destroyed);
            self.destroy_instance(trail, SandboxAction::Destroy, &listed.key, link)
                .await;
        }
        Ok(())
    }

    async fn destroy_instance(
        &self,
        trail: &mut Trail,
        action: SandboxAction,
        key: &InstanceKey,
        link: &dyn RunnerLink,
    ) -> EffectOutcome {
        link.close(key, Closing::Superseded);
        self.forget_bootstrap(key);
        let outcome = match self.parts.provider.destroy(key).await {
            Ok(Destroyed::Confirmed) => EffectOutcome::Confirmed,
            Ok(Destroyed::Uncertain) => EffectOutcome::Uncertain,
            Err(error) => {
                tracing::info!(%error, sandbox = %key, "destroy not confirmed; the sweep asks again");
                EffectOutcome::Failed(error.to_string())
            }
        };
        self.effect(
            trail,
            action,
            key,
            EffectKind::DestroyInstance,
            outcome.clone(),
        );
        outcome
    }

    pub async fn sweep(&self, link: &dyn RunnerLink) -> Result<Swept, ControllerError> {
        let mut trail = Trail::new(Initiator::Leader);
        let swept = self.sweep_in(&mut trail, link).await;
        trail.finish(swept)
    }

    async fn sweep_in(
        &self,
        trail: &mut Trail,
        link: &dyn RunnerLink,
    ) -> Result<Swept, ControllerError> {
        let mut swept = Swept::default();
        for stored in self.parts.store.list()? {
            let sandbox = stored.record.sandbox.clone();
            if let Err(error) = self.sweep_record(trail, stored, link, &mut swept).await {
                swept.failed.push((sandbox, kept_going(error)?));
            }
        }
        let listed = self
            .parts
            .provider
            .list_deployment(&self.parts.term.deployment)
            .await?;
        let mut by_sandbox: BTreeMap<SandboxId, Vec<Listed>> = BTreeMap::new();
        for instance in listed {
            by_sandbox
                .entry(instance.key.sandbox.clone())
                .or_default()
                .push(instance);
        }
        for (sandbox, instances) in by_sandbox {
            let record = match self.parts.store.load(&sandbox) {
                Ok(stored) => stored.map(|stored| stored.record),
                Err(error) => {
                    swept.failed.push((sandbox, kept_going(error.into())?));
                    continue;
                }
            };
            for orphan in lifecycle::orphans(record.as_ref(), &instances) {
                let outcome = self
                    .destroy_instance(trail, SandboxAction::SweepOrphan, &orphan.key, link)
                    .await;
                if outcome == EffectOutcome::Confirmed {
                    swept.destroyed.push(orphan.key.clone());
                }
            }
        }
        self.end_unnamed_uploads(trail, &mut swept).await;
        Ok(swept)
    }

    async fn sweep_record(
        &self,
        trail: &mut Trail,
        stored: Stored,
        link: &dyn RunnerLink,
        swept: &mut Swept,
    ) -> Result<(), ControllerError> {
        let sandbox = stored.record.sandbox.clone();
        let decide = self.decide();
        if let Some(next) = lifecycle::roll_forward(&stored.record, decide) {
            swept.rolled_forward.push(sandbox.clone());
            self.write(trail, SandboxAction::RollForward, Some(&stored), &next)?;
            return Ok(());
        }
        if let Some(next) = lifecycle::wake_timeout(&stored.record, self.parts.budgets.wake, decide)
        {
            if let Write::Committed(_) =
                self.write(trail, SandboxAction::WakeTimedOut, Some(&stored), &next)?
            {
                swept.timed_out.push(sandbox.clone());
                self.forget_bootstrap(&stored.record.instance_key());
            }
            return Ok(());
        }
        let key = stored.record.instance_key();
        match stored.record.state {
            SandboxState::Stopping { .. } => {
                let state = self.parts.provider.state(&key).await?;
                if let Some(next) = lifecycle::settle(&stored.record, state) {
                    swept.settled.push(sandbox.clone());
                    self.write(trail, SandboxAction::Settled, Some(&stored), &next)?;
                    return Ok(());
                }
                if state != InstanceState::Stopping {
                    let _ = self.parts.provider.stop(&key).await;
                }
            }
            SandboxState::Awake { .. } => {
                let absent = match link.presence(&key) {
                    Presence::Connected => Duration::ZERO,
                    Presence::AbsentFor(absent) => absent,
                };
                let forfeits = self
                    .parts
                    .provider
                    .capabilities()
                    .snapshots
                    .needs_a_connected_runner();
                let budget = if forfeits {
                    self.parts.budgets.give_up
                } else {
                    self.parts.budgets.lost_runner
                };
                if !lifecycle::runner_lost(&stored.record, absent, budget, decide) {
                    return Ok(());
                }
                let state = self.parts.provider.state(&key).await?;
                if let Some(next) = lifecycle::settle(&stored.record, state) {
                    swept.settled.push(sandbox.clone());
                    self.write(trail, SandboxAction::Settled, Some(&stored), &next)?;
                    return Ok(());
                }
                let Some(hold) = link.hold_runs(&key) else {
                    return Ok(());
                };
                let held = HeldRuns {
                    link,
                    key: &key,
                    hold,
                };
                let stopped = if forfeits {
                    self.give_up(trail, &stored, link).await
                } else {
                    let upload = self.parts.uploads.presign(&key).await?;
                    let snapshot = self.provider_snapshot(trail, &key, upload).await?;
                    self.stop_with(trail, SandboxAction::RunnerLost, &stored, snapshot, link)
                        .await
                        .map(|_| ())
                };
                drop(held);
                match stopped {
                    Ok(()) => swept.abandoned.push(sandbox.clone()),
                    Err(ControllerError::Raced) => {}
                    Err(error) => return Err(error),
                }
            }
            _ => {}
        }
        Ok(())
    }
}

struct HeldRuns<'a> {
    link: &'a dyn RunnerLink,
    key: &'a InstanceKey,
    hold: RunHold,
}

impl Drop for HeldRuns<'_> {
    fn drop(&mut self) {
        self.link.release_runs(self.key, self.hold);
    }
}

fn kept_going(error: ControllerError) -> Result<ControllerError, ControllerError> {
    match error {
        ControllerError::NotLeading => Err(ControllerError::NotLeading),
        error => Ok(error),
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}
