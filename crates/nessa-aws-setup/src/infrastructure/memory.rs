use crate::application::{
    Change, ChangeAction, Evidence, Form, Release, Releases, SetupAudit, StackError, Stacks,
};
use crate::domain::{
    ChangeSetId, ExecuteAnswer, Made, MadeState, Offer, Progress, Run, Seen, Settled,
};
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone, Debug, Eq, PartialEq)]
enum Status {
    Missing,
    Foreign,
    InReview,
    Changing { by: Option<ChangeSetId> },
    Created,
    FirstCreationFailed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Done { boots: bool },
    Undone,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum SetStatus {
    Ready,
    Ran,
    Obsolete,
}

struct Set {
    base: u64,
    status: SetStatus,
    release: String,
    offer: Offer,
}

struct Cloud {
    status: Status,
    ever_created: bool,
    protected: bool,
    last: Option<ChangeSetId>,
    last_held: bool,
    stack_release: Option<String>,
    serving: Option<String>,
    revision: u64,
    sets: HashMap<ChangeSetId, Set>,
    made: u64,
    lose_execute_answers: u32,
    refuse_executes: u32,
    execute_asks: u32,
    executions: Vec<ChangeSetId>,
    plans: u32,
}

#[derive(Clone)]
pub struct MemoryCloud(Arc<Mutex<Cloud>>);

impl MemoryCloud {
    fn with(status: Status) -> Self {
        Self(Arc::new(Mutex::new(Cloud {
            status,
            ever_created: false,
            protected: false,
            last: None,
            last_held: true,
            stack_release: None,
            serving: None,
            revision: 0,
            sets: HashMap::new(),
            made: 0,
            lose_execute_answers: 0,
            refuse_executes: 0,
            execute_asks: 0,
            executions: Vec::new(),
            plans: 0,
        })))
    }

    pub fn empty() -> Self {
        Self::with(Status::Missing)
    }

    pub fn foreign() -> Self {
        Self::with(Status::Foreign)
    }

    pub fn created(release: &str, protected: bool) -> Self {
        let cloud = Self::with(Status::Created);
        {
            let mut held = cloud.cloud();
            held.ever_created = true;
            held.protected = protected;
            held.stack_release = Some(release.to_owned());
            held.serving = Some(release.to_owned());
        }
        cloud
    }

    fn cloud(&self) -> MutexGuard<'_, Cloud> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn lose_execute_answers(&self, count: u32) {
        self.cloud().lose_execute_answers = count;
    }

    pub fn refuse_executes(&self, count: u32) {
        self.cloud().refuse_executes = count;
    }

    pub fn execute_asks(&self) -> u32 {
        self.cloud().execute_asks
    }

    pub fn someone_else_updates(&self) -> bool {
        let mut cloud = self.cloud();
        if cloud.status != Status::Created {
            return false;
        }
        cloud.status = Status::Changing { by: None };
        cloud.revision += 1;
        for set in cloud.sets.values_mut() {
            if set.status == SetStatus::Ready {
                set.status = SetStatus::Obsolete;
            }
        }
        true
    }

    pub fn settle(&self, outcome: Outcome) -> bool {
        let mut cloud = self.cloud();
        let Status::Changing { by } = cloud.status.clone() else {
            return false;
        };
        match outcome {
            Outcome::Done { boots } => {
                cloud.status = Status::Created;
                cloud.ever_created = true;
                cloud.last_held = true;
                if let Some(release) = by.as_ref().and_then(|set| cloud.sets.get(set)) {
                    let release = release.release.clone();
                    if boots {
                        cloud.serving = Some(release.clone());
                    }
                    cloud.stack_release = Some(release);
                }
            }
            Outcome::Undone => {
                cloud.last_held = false;
                cloud.status = if cloud.ever_created {
                    Status::Created
                } else {
                    Status::FirstCreationFailed
                };
            }
        }
        cloud.last = by;
        true
    }

    pub fn is_changing(&self) -> bool {
        matches!(self.cloud().status, Status::Changing { .. })
    }

    pub fn is_missing(&self) -> bool {
        self.cloud().status == Status::Missing
    }

    pub fn is_protected(&self) -> bool {
        self.cloud().protected
    }

    pub fn executions(&self) -> Vec<ChangeSetId> {
        self.cloud().executions.clone()
    }

    pub fn change_sets(&self) -> usize {
        self.cloud().sets.len()
    }

    pub fn plans(&self) -> u32 {
        self.cloud().plans
    }
}

#[async_trait]
impl Stacks for MemoryCloud {
    async fn look(&self, release: &Release) -> Result<Seen, StackError> {
        let cloud = self.cloud();
        Ok(match cloud.status {
            Status::Missing => Seen::Missing,
            Status::Foreign => Seen::Foreign,
            Status::InReview => Seen::InReview,
            Status::Changing { .. } => Seen::Changing(Some(if cloud.ever_created {
                Offer::Update
            } else {
                Offer::Create
            })),
            Status::FirstCreationFailed => Seen::FirstCreationFailed,
            Status::Created => Seen::Created {
                protected: cloud.protected,
                on_this_release: cloud.stack_release.as_deref() == Some(&release.version),
            },
        })
    }

    async fn plan(
        &self,
        run: Run,
        offer: Offer,
        _form: Option<&Form>,
        release: &Release,
    ) -> Result<Option<ChangeSetId>, StackError> {
        let mut cloud = self.cloud();
        match cloud.status {
            Status::Changing { .. } | Status::FirstCreationFailed => return Ok(None),
            Status::Missing => cloud.status = Status::InReview,
            Status::Foreign | Status::InReview | Status::Created => {}
        }
        cloud.plans += 1;
        cloud.made += 1;
        let set = ChangeSetId::new(format!("nessa-{}-{}", run.get(), cloud.made));
        let base = cloud.revision;
        cloud.sets.insert(
            set.clone(),
            Set {
                base,
                status: SetStatus::Ready,
                release: release.version.clone(),
                offer,
            },
        );
        Ok(Some(set))
    }

    async fn shown(&self, set: &ChangeSetId) -> Result<Vec<Change>, StackError> {
        let cloud = self.cloud();
        let held = cloud
            .sets
            .get(set)
            .ok_or_else(|| StackError::Unavailable("the change set is gone".to_owned()))?;
        Ok(vec![Change {
            action: match held.offer {
                Offer::Create => ChangeAction::Add,
                Offer::Update => ChangeAction::Modify,
            },
            logical_id: "GatewayInstance".to_owned(),
            kind: "AWS::EC2::Instance".to_owned(),
            replaces: false,
        }])
    }

    async fn discard(&self, set: &ChangeSetId) -> Result<(), StackError> {
        self.cloud().sets.remove(set);
        Ok(())
    }

    async fn execute(&self, set: &ChangeSetId) -> Result<ExecuteAnswer, StackError> {
        let mut cloud = self.cloud();
        cloud.execute_asks += 1;
        if cloud.refuse_executes > 0 {
            cloud.refuse_executes -= 1;
            return Err(StackError::Unavailable("the call was not sent".to_owned()));
        }
        let revision = cloud.revision;
        let fits = matches!(cloud.status, Status::InReview | Status::Created);
        let answer = match cloud
            .sets
            .get(set)
            .map(|held| (held.base, held.status.clone()))
        {
            None => ExecuteAnswer::NoLongerFits,
            Some((_, SetStatus::Ran)) => ExecuteAnswer::AlreadyRan,
            Some((_, SetStatus::Obsolete)) => ExecuteAnswer::NoLongerFits,
            Some((base, SetStatus::Ready)) if base != revision || !fits => {
                ExecuteAnswer::NoLongerFits
            }
            Some((_, SetStatus::Ready)) => {
                cloud.status = Status::Changing {
                    by: Some(set.clone()),
                };
                cloud.revision += 1;
                cloud.sets.retain(|id, _| id == set);
                if let Some(held) = cloud.sets.get_mut(set) {
                    held.status = SetStatus::Ran;
                }
                cloud.executions.push(set.clone());
                ExecuteAnswer::Started
            }
        };
        if cloud.lose_execute_answers > 0 {
            cloud.lose_execute_answers -= 1;
            return Err(StackError::Unavailable("the answer was lost".to_owned()));
        }
        Ok(answer)
    }

    async fn settled(&self) -> Result<Option<Settled>, StackError> {
        let cloud = self.cloud();
        Ok(match cloud.status {
            Status::Changing { .. } => None,
            Status::Created if cloud.last_held => Some(Settled::Applied(cloud.last.clone())),
            _ => Some(Settled::Undone(cloud.last.clone())),
        })
    }

    async fn asked(&self) -> Result<Vec<Change>, StackError> {
        let running = {
            let cloud = self.cloud();
            match &cloud.status {
                Status::Changing { by } => by.clone(),
                _ => cloud.last.clone(),
            }
        };
        match running {
            Some(set) => self.shown(&set).await,
            None => Ok(Vec::new()),
        }
    }

    async fn progress(&self) -> Result<Progress, StackError> {
        let cloud = self.cloud();
        let state = match cloud.status {
            Status::Changing { .. } => MadeState::Working,
            Status::Created if cloud.last_held => MadeState::Done,
            Status::Created | Status::FirstCreationFailed => MadeState::Failed,
            Status::Missing | Status::Foreign | Status::InReview => return Ok(Progress::default()),
        };
        let made = vec![Made {
            logical_id: "GatewayInstance".to_owned(),
            kind: "AWS::EC2::Instance".to_owned(),
            state,
            failure: (state == MadeState::Failed).then(|| "no room in this zone".to_owned()),
            began_at_ms: 1,
            ended_at_ms: (state != MadeState::Working).then_some(2),
            reason: None,
        }];
        Ok(Progress {
            made,
            undoing: state == MadeState::Failed,
        })
    }

    async fn protect(&self) -> Result<(), StackError> {
        let mut cloud = self.cloud();
        match cloud.status {
            Status::Created | Status::Changing { .. } => {
                cloud.protected = true;
                Ok(())
            }
            _ => Err(StackError::Unavailable("there is no stack".to_owned())),
        }
    }

    async fn remove(&self) -> Result<(), StackError> {
        let mut cloud = self.cloud();
        if cloud.status != Status::FirstCreationFailed {
            return Err(StackError::Denied(
                "only a stack whose first creation failed is removed".to_owned(),
            ));
        }
        cloud.status = Status::Missing;
        cloud.last = None;
        cloud.last_held = true;
        Ok(())
    }
}

#[async_trait]
impl Releases for MemoryCloud {
    async fn serves(&self, release: &Release) -> Result<bool, StackError> {
        Ok(self.cloud().serving.as_deref() == Some(&release.version))
    }
}

#[derive(Clone, Default)]
pub struct MemoryAudit(Arc<Mutex<MemoryAuditHeld>>);

#[derive(Default)]
struct MemoryAuditHeld {
    kept: Vec<Evidence>,
    refusing: bool,
}

impl MemoryAudit {
    fn held(&self) -> std::sync::MutexGuard<'_, MemoryAuditHeld> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn kept(&self) -> Vec<Evidence> {
        self.held().kept.clone()
    }

    pub fn refuse(&self, refusing: bool) {
        self.held().refusing = refusing;
    }
}

impl SetupAudit for MemoryAudit {
    fn record(&self, evidence: &Evidence) -> Result<(), String> {
        let mut held = self.held();
        if held.refusing {
            return Err("the audit store refuses".to_owned());
        }
        held.kept.push(evidence.clone());
        Ok(())
    }
}
