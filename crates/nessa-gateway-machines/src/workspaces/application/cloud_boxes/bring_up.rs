use super::{
    meets, now_ms, request, seen::Seen, CloudBoxAction, CloudBoxes, Placed, ENSURED_BOX_NAME, NESSA,
};
use crate::workspaces::domain::{
    BoxMachine, Cloud, CloudBoxEndpoint, CloudBoxEnrollment, CloudBoxError, CloudBoxId,
    CloudBoxName, CloudBoxRecord, MadeFor, Power, RefusedFor,
};
use nessa_cloud_box_core::{Answer, Event, Life, Phase, Why};
use nessa_timer::clock;
use std::{collections::VecDeque, sync::Arc};
use workspace_sdk::{
    domain::machines::{MachineError, MachineRef, MachineState, Made, RefusalCause, StopReason},
    ports::IConnection,
};

const TRIES: u32 = 3;

impl CloudBoxes {
    pub async fn ensure(
        &self,
        cloud: Cloud,
        who: &str,
    ) -> Result<CloudBoxEnrollment, CloudBoxError> {
        let lock = self.keyed_lock(&format!("ensure:{}", cloud.as_str())).await;
        let _held = lock.lock().await;
        let (_, connection) = self.load_connection(cloud).await?;
        let account = connection.account_name();
        let mut known: Vec<_> = self.store.list()?;
        known.retain(|record| {
            record.cloud == cloud
                && record.made_for == MadeFor::Person
                && record.stays()
                && account.could_be(&record.account)
        });
        known.sort_by_key(|record| {
            (
                record.account == account,
                !matches!(record.life.phase(), Phase::Failed),
                record.created_at_ms,
            )
        });
        let mut known = VecDeque::from(known);
        while let Some(record) = known.pop_back() {
            match self.create(record.box_id, record.name, cloud, who).await {
                Err(
                    CloudBoxError::OnAnotherAccount
                    | CloudBoxError::BeingRemoved
                    | CloudBoxError::NotFound,
                ) => {}
                answer => return answer,
            }
        }
        let box_id = CloudBoxId::parse(uuid::Uuid::new_v4().to_string())?;
        let name = CloudBoxName::new(ENSURED_BOX_NAME)?;
        self.create(box_id, name, cloud, who).await
    }

    pub async fn create(
        &self,
        box_id: CloudBoxId,
        name: CloudBoxName,
        cloud: Cloud,
        who: &str,
    ) -> Result<CloudBoxEnrollment, CloudBoxError> {
        self.create_for(MadeFor::Person, box_id, name, cloud, who)
            .await
    }

    pub async fn create_for(
        &self,
        made_for: MadeFor,
        box_id: CloudBoxId,
        name: CloudBoxName,
        cloud: Cloud,
        who: &str,
    ) -> Result<CloudBoxEnrollment, CloudBoxError> {
        let lock = self.box_lock(&box_id).await;
        let _held = lock.lock().await;
        let placed = match self.store.read(&box_id)? {
            None => self.begin(made_for, box_id, name, cloud, who).await?,
            Some(record) if record.cloud != cloud || record.made_for != made_for => {
                return Err(CloudBoxError::AlreadyExists)
            }
            Some(record) => match record.life.phase() {
                Phase::Removed => return Err(CloudBoxError::NotFound),
                Phase::Removing {
                    why: Why::PersonAsked,
                    ..
                } => return Err(CloudBoxError::BeingRemoved),
                Phase::Removing {
                    why: Why::NeverGood,
                    ..
                } => {
                    self.setup.check().await?;
                    let placed = self.offered(record).await?;
                    let left = self.removed(placed, who).await?;
                    self.look_again();
                    if !matches!(left.life.phase(), Phase::Failed) {
                        return Err(CloudBoxError::Machine(MachineError::ProvisioningUncertain));
                    }
                    match self.begin_again(left, who).await {
                        Err(error) if error.changed_nothing() => {
                            tracing::warn!(%error, "a box was cleaned up and not asked for again");
                            return Err(CloudBoxError::NotActive);
                        }
                        begun => begun?,
                    }
                }
                Phase::Failed => self.begin_again(record, who).await?,
                Phase::Asking | Phase::SettingUp(_) | Phase::Ready(_) | Phase::Refused(..) => {
                    self.placed(record).await?
                }
            },
        };
        let placed = self.asked(placed, who).await?;
        let placed = self.settled(placed, who).await?;
        self.enrolled(placed, who).await
    }

    pub async fn connected(&self) -> Result<Cloud, CloudBoxError> {
        self.setup.check().await?;
        let mut first = None;
        for cloud in [Cloud::Boat, Cloud::Agent37] {
            match self.load_connection(cloud).await {
                Ok(_) => return Ok(cloud),
                Err(error) => first = first.or(Some(error)),
            }
        }
        Err(first.unwrap_or(CloudBoxError::AccountDisconnected))
    }

    pub async fn wake(
        &self,
        box_id: &CloudBoxId,
        who: &str,
    ) -> Result<CloudBoxEndpoint, CloudBoxError> {
        self.woken(box_id, "client_wake", who)
            .await
            .map(|(endpoint, _)| endpoint)
    }

    pub async fn reach(
        &self,
        box_id: &CloudBoxId,
        who: &str,
    ) -> Result<Arc<dyn IConnection>, CloudBoxError> {
        self.woken(box_id, "thread_needs_it", who)
            .await
            .map(|(_, connection)| connection)
    }

    async fn woken(
        &self,
        box_id: &CloudBoxId,
        cause: &str,
        who: &str,
    ) -> Result<(CloudBoxEndpoint, Arc<dyn IConnection>), CloudBoxError> {
        let lock = self.box_lock(box_id).await;
        let _held = lock.lock().await;
        let record = self.known(box_id)?;
        if !record.stays() {
            return Err(CloudBoxError::BeingRemoved);
        }
        if record.url.is_none() || record.life.machine().is_none() {
            return Err(CloudBoxError::NotActive);
        }
        let placed = self.placed(record).await?;
        let placed = self.settled(placed, who).await?;
        self.record(super::event(
            Some(&placed.record),
            &placed.record,
            CloudBoxAction::WakeRequested,
            cause.into(),
            who,
        ))?;
        let (placed, connection) = self.reached(placed, who).await?;
        let started = match self.setup.start(connection.as_ref()).await {
            Ok(url) => url,
            Err(error) => {
                return Err(self.failed(
                    &placed.record,
                    CloudBoxAction::WakeFailed,
                    error.to_string(),
                    error,
                    who,
                ));
            }
        };
        let (own, _) = placed.record.owned()?;
        let url = self.address(&placed, &own.id, started).await;
        let ready = placed.record.ready_at(url.clone())?;
        self.change(&placed.record, ready, CloudBoxAction::Woken, cause, who)?;
        Ok((CloudBoxEndpoint { url }, connection))
    }

    async fn begin(
        &self,
        made_for: MadeFor,
        box_id: CloudBoxId,
        name: CloudBoxName,
        cloud: Cloud,
        who: &str,
    ) -> Result<Placed<'_>, CloudBoxError> {
        self.setup.check().await?;
        let (backend, connection) = self.load_connection(cloud).await?;
        let made_from = backend.machines.new_box(&connection);
        let now = now_ms();
        let record = CloudBoxRecord {
            box_id,
            name,
            cloud,
            account: connection.account_name(),
            made_from,
            made_for,
            life: Life::begun(),
            url: None,
            power: Power::MayRun,
            created_at_ms: now,
            updated_at_ms: now,
        };
        let placed = self.offered(record).await?;
        self.store.save(&placed.record)?;
        self.record(super::event(
            None,
            &placed.record,
            CloudBoxAction::CreateRequested,
            match made_for {
                MadeFor::Person => "user_request".into(),
                MadeFor::Thread => "thread_needs_it".into(),
            },
            who,
        ))?;
        Ok(placed)
    }

    async fn begin_again(
        &self,
        failed: CloudBoxRecord,
        who: &str,
    ) -> Result<Placed<'_>, CloudBoxError> {
        self.setup.check().await?;
        let (backend, connection) = self.load_connection(failed.cloud).await?;
        let again = CloudBoxRecord {
            account: connection.account_name(),
            made_from: backend.machines.new_box(&connection),
            life: failed.life.after(Event::TriedAgain)?,
            url: None,
            power: Power::MayRun,
            ..failed.clone()
        };
        let mut placed = self.offered(again).await?;
        placed.record = self.change(
            &failed,
            placed.record,
            CloudBoxAction::CreateRequested,
            "tried_again",
            who,
        )?;
        Ok(placed)
    }

    async fn offered(&self, record: CloudBoxRecord) -> Result<Placed<'_>, CloudBoxError> {
        let placed = self.placed(record).await?;
        meets(
            placed.machines.as_ref(),
            &request(&placed.record, self.timing.machine_stops_after)?,
        )
        .map_err(CloudBoxError::Machine)?;
        Ok(placed)
    }

    async fn asked<'a>(
        &self,
        mut placed: Placed<'a>,
        who: &str,
    ) -> Result<Placed<'a>, CloudBoxError> {
        if !matches!(placed.record.life.phase(), Phase::Asking) {
            return Ok(placed);
        }
        let answer = self.answer(&placed).await?;
        let error = match answer {
            Ok(made) if made.refusal().is_none() => {
                let id = made
                    .machine()
                    .id()
                    .ok_or(CloudBoxError::Machine(MachineError::ProvisioningUncertain))?;
                let machine = BoxMachine {
                    id: id.to_owned(),
                    proven: made.proven().clone(),
                };
                let good = CloudBoxRecord {
                    life: placed
                        .record
                        .life
                        .after(Event::Answered(Answer::Good(machine)))?,
                    ..placed.record.clone()
                };
                placed.record = self.change(
                    &placed.record,
                    good,
                    CloudBoxAction::MachineSaved,
                    "admitted",
                    who,
                )?;
                return Ok(placed);
            }
            Ok(made) => {
                let refused = made
                    .refusal()
                    .cloned()
                    .ok_or(CloudBoxError::Machine(MachineError::Provider))?;
                if refused.cause == RefusalCause::Pending {
                    self.stop_unused(&placed, made.machine()).await;
                }
                MachineError::AdmissionRejected(refused)
            }
            Err(error) => error,
        };
        let gives_up = match &error {
            MachineError::AdmissionRejected(refused) if refused.cause != RefusalCause::Pending => {
                Some(Answer::RefusedForGood)
            }
            MachineError::Ambiguous => Some(Answer::Several),
            MachineError::KeyRetired => Some(Answer::RefusedForGood),
            _ => None,
        };
        let told = match &error {
            MachineError::Missing => CloudBoxError::ImageMissing,
            MachineError::KeyRetired => CloudBoxError::Machine(MachineError::ProvisioningUncertain),
            other => CloudBoxError::Machine(other.clone()),
        };
        let told = self.failed(
            &placed.record,
            CloudBoxAction::MachineNotAnswered,
            error.to_string(),
            told,
            who,
        );
        if let Some(answer) = gives_up {
            if let Err(error) = self.gives_up(placed, answer, &error).await {
                tracing::warn!(%error, "a machine that was never used is not removed yet");
            }
        }
        Err(told)
    }

    async fn answer(
        &self,
        placed: &Placed<'_>,
    ) -> Result<Result<Made, MachineError>, CloudBoxError> {
        let request = request(&placed.record, self.timing.machine_stops_after)?;
        let key = placed.record.key()?;
        let mut tried = 1;
        loop {
            match placed.machines.create(&request, &key).await {
                Err(
                    MachineError::ProvisioningUncertain
                    | MachineError::Timeout
                    | MachineError::Provider,
                ) if tried < TRIES => {
                    clock::sleep(self.timing.ask_again * tried).await;
                    tried += 1;
                }
                answer => return Ok(answer),
            }
        }
    }

    async fn enrolled(
        &self,
        placed: Placed<'_>,
        who: &str,
    ) -> Result<CloudBoxEnrollment, CloudBoxError> {
        let (placed, connection) = self.reached(placed, who).await?;
        let new = placed.record.url.is_none();
        let set_up = async {
            if new {
                self.setup
                    .install(connection.as_ref(), placed.record.made_for)
                    .await?;
            }
            self.setup.enroll(connection.as_ref()).await
        };
        let set_up = match set_up.await {
            Ok(set_up) => set_up,
            Err(error) => {
                return Err(self.failed(
                    &placed.record,
                    CloudBoxAction::SetupFailed,
                    error.to_string(),
                    error,
                    who,
                ));
            }
        };
        let (own, _) = placed.record.owned()?;
        let url = self.address(&placed, &own.id, set_up.url).await;
        let ready = placed.record.ready_at(url.clone())?;
        let (action, cause) = if new {
            (CloudBoxAction::SetUp, "gateway_answered")
        } else {
            (CloudBoxAction::EnrolledAgain, "enrollment_reissued")
        };
        let ready = self.change(&placed.record, ready, action, cause, who)?;
        Ok(CloudBoxEnrollment {
            summary: self.summary(&ready),
            url,
            credential: set_up.credential,
        })
    }

    async fn reached<'a>(
        &self,
        mut placed: Placed<'a>,
        who: &str,
    ) -> Result<(Placed<'a>, Arc<dyn IConnection>), CloudBoxError> {
        let starts = self.own_machine(&placed, who).await? != MachineState::Running;
        if starts || placed.record.power == Power::Rests {
            placed.record = self.powered(
                &placed.record,
                Power::MayRun,
                CloudBoxAction::Starting,
                "asked",
                who,
            )?;
        }
        let (own, machine) = placed.record.owned()?;
        let asked = request(&placed.record, self.timing.machine_stops_after)?;
        if let Err(error) = placed.machines.ready(&asked, &machine, &own.proven).await {
            let told = self.not_ready(&placed, error, who).await;
            if starts {
                self.look_again();
            }
            return Err(told);
        }
        self.own_machine(&placed, who).await?;
        match placed.machines.connect(&machine, None).await {
            Ok(connection) => Ok((placed, connection)),
            Err(error) => Err(self.failed(
                &placed.record,
                CloudBoxAction::NotReached,
                error.to_string(),
                about_the_box(error),
                who,
            )),
        }
    }

    async fn own_machine(
        &self,
        placed: &Placed<'_>,
        who: &str,
    ) -> Result<MachineState, CloudBoxError> {
        let seen = match self.seen(placed).await {
            Ok(seen) => seen,
            Err(error) => {
                let cause = error.to_string();
                return Err(self.failed(
                    &placed.record,
                    CloudBoxAction::NotRead,
                    cause,
                    error,
                    who,
                ));
            }
        };
        let why = match seen {
            Seen::Own(state) => return Ok(state),
            Seen::GivenUp => return Err(CloudBoxError::BeingRemoved),
            Seen::Another => RefusedFor::AnotherMachine,
            Seen::LostItsLabel => RefusedFor::LostItsLabel,
            Seen::Nothing => RefusedFor::Gone,
        };
        Err(self.not_its_own(placed, why, who))
    }

    async fn not_ready(
        &self,
        placed: &Placed<'_>,
        error: MachineError,
        who: &str,
    ) -> CloudBoxError {
        match &error {
            MachineError::Missing => {
                return self.not_its_own(placed, RefusedFor::Gone, who);
            }
            MachineError::AdmissionRejected(refused) if refused.cause != RefusalCause::Pending => {
                let told = CloudBoxError::Machine(error);
                let told = self.refuse(placed, RefusedFor::NotAsAgreed, told, who);
                self.stop_refused(placed).await;
                self.look_again();
                return told;
            }
            MachineError::AdmissionRejected(_) => self.stop_refused(placed).await,
            _ => {}
        }
        self.failed(
            &placed.record,
            CloudBoxAction::NotReady,
            error.to_string(),
            about_the_box(error),
            who,
        )
    }

    fn not_its_own(&self, placed: &Placed<'_>, why: RefusedFor, who: &str) -> CloudBoxError {
        let told = match why {
            RefusedFor::Gone => CloudBoxError::MachineGone,
            RefusedFor::LostItsLabel => CloudBoxError::LostItsLabel,
            RefusedFor::AnotherMachine | RefusedFor::NotAsAgreed => CloudBoxError::AnotherMachine,
        };
        self.look_again();
        self.refuse(placed, why, told, who)
    }

    fn refuse(
        &self,
        placed: &Placed<'_>,
        why: RefusedFor,
        told: CloudBoxError,
        who: &str,
    ) -> CloudBoxError {
        let refused = placed
            .record
            .refused(why)
            .and_then(|refused| self.save(&placed.record, refused, CloudBoxAction::Refused, who));
        match refused {
            Err(error) => error,
            Ok(refused) => {
                let refusal = super::CloudBoxAuditEvent {
                    failure: Some(told.word()),
                    ..super::event(
                        Some(&placed.record),
                        &refused,
                        CloudBoxAction::Refused,
                        told.to_string(),
                        who,
                    )
                };
                match self.record(refusal) {
                    Ok(()) => told,
                    Err(CloudBoxError::AuditDeliveryFailed { audit, .. }) => {
                        CloudBoxError::AuditDeliveryFailed {
                            operation: Some(Box::new(told)),
                            audit,
                        }
                    }
                    Err(error) => error,
                }
            }
        }
    }

    pub(super) async fn stop_refused(&self, placed: &Placed<'_>) {
        if let Ok((_, machine)) = placed.record.owned() {
            self.stop_unused(placed, &machine).await;
        }
    }

    async fn stop_unused(&self, placed: &Placed<'_>, machine: &MachineRef) {
        let about = |cause: &str| match machine.id() {
            Some(id) => format!("{cause}; machine={id}"),
            None => cause.to_owned(),
        };
        let told = |action, cause: String| {
            super::event(Some(&placed.record), &placed.record, action, cause, NESSA)
        };
        let stopped = async {
            self.record(told(
                CloudBoxAction::StopRefusedRequested,
                about("not_admitted"),
            ))?;
            if let Err(error) = placed.machines.stop(machine, StopReason::NotAdmitted).await {
                let cause = about(&error.to_string());
                let error = CloudBoxError::Machine(error);
                return Err(self.failed(
                    &placed.record,
                    CloudBoxAction::StopRefusedFailed,
                    cause,
                    error,
                    NESSA,
                ));
            }
            self.record(told(
                CloudBoxAction::StopRefusedTaken,
                about("cloud_answered"),
            ))
        };
        if let Err(error) = stopped.await {
            tracing::warn!(%error, box_id = %placed.record.box_id, "a machine that is not used may still run; it may cost money");
        }
    }
}

pub(super) fn about_the_box(error: MachineError) -> CloudBoxError {
    match error {
        MachineError::Missing => CloudBoxError::MachineGone,
        MachineError::KeyRetired => CloudBoxError::BeingRemoved,
        other => CloudBoxError::Machine(other),
    }
}
