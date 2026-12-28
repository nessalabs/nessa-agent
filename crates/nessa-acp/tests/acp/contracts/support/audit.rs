use super::*;

pub fn ordered_failures(errors: &[AgentError]) -> AgentError {
    match errors {
        [] => panic!("an ordered failure projection requires at least one fact"),
        [error] => error.clone(),
        errors => {
            let middle = errors.len() / 2;
            AgentError::MultipleOperationFailures {
                first_error: Box::new(ordered_failures(&errors[..middle])),
                subsequent_error: Box::new(ordered_failures(&errors[middle..])),
            }
        }
    }
}

pub fn rejected_audits(count: usize) -> AgentError {
    ordered_failures(&vec![AgentError::AuditFailure; count])
}

pub struct AcceptingLifecycleAudit;

impl ExecutionAudit for AcceptingLifecycleAudit {
    fn record(&self, _record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

pub type AuditPredicate = Arc<dyn Fn(&ExecutionAuditRecord) -> bool + Send + Sync>;
pub type AuditObserver = Arc<dyn Fn(&ExecutionAuditRecord) + Send + Sync>;

#[derive(Default)]
pub struct RecordingAudit {
    pub records: Mutex<Vec<PermissionCancellation>>,
    pub configuration: Mutex<Vec<ConfigurationControlRecord>>,
    pub closures: Mutex<Vec<SessionClosureRecord>>,
    pub finishes: Mutex<Vec<ExecutionFinish>>,
    pub answers: Mutex<Vec<PermissionAnswerRecord>>,
    pub reorders: Mutex<Vec<QueueOrderRecord>>,
    pub declines: Mutex<Vec<ReviewDeclineRecord>>,
    pub answered_questions: Mutex<Vec<QuestionAnswerRecord>>,
    pub refused_questions: Mutex<Vec<QuestionRefusalRecord>>,
    pub late_results: Mutex<Vec<LateProviderResultRecord>>,
    pub launches: Mutex<Vec<NativeHooksLaunchRecord>>,
    pub untested: Mutex<Vec<UntestedVersionLaunchRecord>>,
    pub reject_untested: bool,
    pub reject: bool,
    pub stall: bool,
    pub fail_on: Option<AuditPredicate>,
    pub on_record: Option<AuditObserver>,
}

impl RecordingAudit {
    pub fn with_fail_on(
        mut self,
        predicate: impl Fn(&ExecutionAuditRecord) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.fail_on = Some(Arc::new(predicate));
        self
    }

    pub fn with_on_record(
        mut self,
        observer: impl Fn(&ExecutionAuditRecord) + Send + Sync + 'static,
    ) -> Self {
        self.on_record = Some(Arc::new(observer));
        self
    }
}

impl ExecutionAudit for RecordingAudit {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        if let Some(observer) = &self.on_record {
            observer(&record);
        }
        let fail_custom = self
            .fail_on
            .as_ref()
            .is_some_and(|predicate| predicate(&record));
        Box::pin(async move {
            if fail_custom {
                return Err(AgentError::AuditFailure);
            }
            if let ExecutionAuditRecord::NativeHooksLaunch(launch) = record {
                self.launches.lock().unwrap().push(launch);
                return Ok(());
            }
            if let ExecutionAuditRecord::UntestedVersionLaunch(launch) = record {
                if self.reject_untested {
                    return Err(AgentError::Transport("fixture audit rejected".into()));
                }
                self.untested.lock().unwrap().push(launch);
                return Ok(());
            }
            if self.stall {
                return std::future::pending().await;
            }
            if self.reject {
                return Err(AgentError::Transport("fixture audit rejected".into()));
            }
            match record {
                ExecutionAuditRecord::Finished(record) => {
                    self.finishes.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::SessionClosed(record) => {
                    self.closures.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::Cancelled(record) => {
                    self.records.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::Answered(record) => self.answers.lock().unwrap().push(record),
                ExecutionAuditRecord::QueueReordered(record) => {
                    self.reorders.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::Attachment(_)
                | ExecutionAuditRecord::QueueAdmitted(_)
                | ExecutionAuditRecord::QueueSettled(_)
                | ExecutionAuditRecord::SteeringAcknowledged(_)
                | ExecutionAuditRecord::EffortLevelChanged(_) => {}
                ExecutionAuditRecord::ConfigurationControlled(record) => {
                    self.configuration.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::ReviewDeclined(record) => {
                    self.declines.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::QuestionAnswered(record) => {
                    self.answered_questions.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::LateProviderResult(record) => {
                    self.late_results.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::QuestionRefused(record) => {
                    self.refused_questions.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::NativeHooksLaunch(_)
                | ExecutionAuditRecord::UntestedVersionLaunch(_)
                | ExecutionAuditRecord::TurnResumed(_) => {}
            }
            Ok(())
        })
    }
}
