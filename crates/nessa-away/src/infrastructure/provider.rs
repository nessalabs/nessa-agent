use crate::{
    application::{Aways, Told, Turn},
    domain::AwayError,
};
use nessa_agent_domain::{
    agent_execution::{
        executions::{ExecutionId, ExecutionOutcome},
        prompts::UserMessage,
        sessions::ExecutionSessionId,
    },
    effective_capabilities::value_objects::EffectiveCapabilities,
    model_metadata::value_objects::EffortLevel,
};
use nessa_agent_ports::agent_execution::{
    agents::AgentError,
    executions::{ExecutionRequest, ExecutionUpdate},
    permissions::{
        PermissionAnswer, PermissionCancellation, PermissionCancellationRequest,
        PermissionResolution, PermissionSelectionState, QuestionAnswer,
    },
    providers::{
        AgentProvider, ApprovalMode, CleanupFuture, HarnessHostIdentity, NativeExecutionHandoff,
        ObservationFailureCause, OpenedProviderSession, ProviderExecutionFuture, ProviderIdentity,
        ProviderInputFuture, ProviderOpenError, ProviderOpenFuture, ProviderOpenRequest,
        ProviderOperationCapabilities, ProviderOperationFailure, ProviderOperationFuture,
        ProviderSession, ProviderSessionBackend, ProviderSessionState, SessionCloseRequest,
        SessionLine,
    },
    traces::LocalTraceStore,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
};
use tokio::sync::watch;

pub struct AwayProvider {
    binding: Arc<dyn AgentProvider>,
    aways: Arc<Aways>,
    thread: String,
    agent: String,
}

impl AwayProvider {
    pub fn new(
        binding: Arc<dyn AgentProvider>,
        aways: Arc<Aways>,
        thread: String,
        agent: String,
    ) -> Self {
        Self {
            binding,
            aways,
            thread,
            agent,
        }
    }

    fn session(
        &self,
        restore: Option<ExecutionSessionId>,
    ) -> Result<ExecutionSessionId, AgentError> {
        match restore {
            Some(saved) => Ok(saved),
            None => ExecutionSessionId::new(format!("away-{}", self.thread))
                .map_err(|error| AgentError::Configuration(format!("{error:?}"))),
        }
    }
}

impl AgentProvider for AwayProvider {
    fn approval_mode(&self) -> Option<ApprovalMode> {
        self.binding.approval_mode()
    }

    fn effort_level(&self) -> Option<EffortLevel> {
        self.binding.effort_level()
    }

    fn offered(&self) -> bool {
        self.binding.offered()
    }

    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }

    fn served_model_id(&self) -> Option<&str> {
        self.binding.served_model_id()
    }

    fn with_model_configuration(
        &self,
        mode: Option<ApprovalMode>,
        effort: Option<EffortLevel>,
        traces: Option<Arc<LocalTraceStore>>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        Ok(Arc::new(Self {
            binding: self
                .binding
                .with_model_configuration(mode, effort, traces)?,
            aways: self.aways.clone(),
            thread: self.thread.clone(),
            agent: self.agent.clone(),
        }))
    }

    fn launch_fingerprint(&self) -> String {
        self.binding.launch_fingerprint()
    }

    fn identity(&self) -> ProviderIdentity {
        self.binding.identity()
    }

    fn capabilities(&self) -> &EffectiveCapabilities {
        self.binding.capabilities()
    }

    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        let (_, restore, control) = request.into_parts();
        Box::pin(async move {
            if control.requested().is_some() {
                return Err(ProviderOpenError::no_resources(AgentError::Closed));
            }
            let id = self
                .session(restore)
                .map_err(ProviderOpenError::no_resources)?;
            let folder = self
                .aways
                .placed(&self.thread)
                .and_then(|placed| placed.ok_or(AwayError::NotPlaced))
                .map_err(|error| {
                    ProviderOpenError::no_resources(AgentError::Configuration(error.to_string()))
                })?
                .folder;
            let line = SessionLine::default();
            let connection = Connection {
                folder,
                aways: self.aways.clone(),
                line: line.clone(),
                stop: Mutex::default(),
                thread: self.thread.clone(),
                agent: self.agent.clone(),
                model: self.binding.identity().model_id().to_owned(),
                mode: self.binding.approval_mode().unwrap_or(ApprovalMode::Ask),
                brings_files: AtomicBool::new(false),
            };
            Ok(OpenedProviderSession {
                session: ProviderSession::new(
                    id,
                    Arc::new(connection),
                    self.binding.capabilities().clone(),
                ),
                events: line.reader(),
            })
        })
    }
}

struct Connection {
    folder: PathBuf,
    aways: Arc<Aways>,
    line: SessionLine,
    stop: Mutex<watch::Sender<bool>>,
    thread: String,
    agent: String,
    model: String,
    mode: ApprovalMode,
    brings_files: AtomicBool,
}

struct ToLine {
    line: SessionLine,
    id: ExecutionId,
}

impl Told for ToLine {
    fn tell(&self, update: ExecutionUpdate) {
        self.line.change(|line| {
            if line.turn() == Some(&self.id) {
                line.say(&self.id, update);
            }
        });
    }
}

impl ToLine {
    fn settle(&self, ended: Result<ExecutionOutcome, AwayError>) {
        self.line.change(|line| {
            if line.turn() != Some(&self.id) {
                return;
            }
            match ended {
                Ok(outcome) => line.finish(outcome),
                Err(error) => {
                    let told = as_told(&error);
                    line.end(None, Some((told, ObservationFailureCause::ExecutionFailed)));
                }
            }
        });
    }
}

fn as_told(error: &AwayError) -> AgentError {
    match error {
        AwayError::Unreadable(_) => AgentError::Protocol(error.to_string()),
        AwayError::TurnFailed(_) => AgentError::Configuration(error.to_string()),
        _ => AgentError::Transport(error.to_string()),
    }
}

impl Connection {
    fn begin(&self, input: &ExecutionRequest) {
        let (stop, stopped) = watch::channel(false);
        let last = std::mem::replace(
            &mut *self.stop.lock().unwrap_or_else(PoisonError::into_inner),
            stop,
        );
        last.send_replace(true);
        let turn = Turn {
            thread: self.thread.clone(),
            execution: input.execution_id.as_str().to_owned(),
            text: text_with_files(&input.user_message, &self.folder).unwrap_or_default(),
            agent: self.agent.clone(),
            model: self.model.clone(),
            mode: self.mode.as_str().to_owned(),
        };
        let told = ToLine {
            line: self.line.clone(),
            id: input.execution_id.clone(),
        };
        let aways = self.aways.clone();
        nessa_telemetry::spawn(async move {
            let ended = aways.turn(&turn, &told, stopped).await;
            told.settle(ended);
        });
    }

    fn stop_there(&self) {
        self.stop
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send_replace(true);
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.stop_there();
        self.line.stop(&SessionCloseRequest::SessionHandlesDropped);
    }
}

fn text_with_files(message: &UserMessage, folder: &Path) -> Result<String, AgentError> {
    if !message.images().is_empty() {
        return Err(AgentError::Unsupported(
            "a thread on another machine takes no pictures: attach it as a file instead".into(),
        ));
    }
    if !message.person_words().is_empty() {
        return Err(AgentError::Unsupported(
            "a thread on another machine can't be given the person's words apart from the message: quote them in it".into(),
        ));
    }
    let mut text = message.text_str().to_owned();
    for (at, file) in message.files().iter().enumerate() {
        let Ok(within) = Path::new(file.path()).strip_prefix(folder) else {
            return Err(AgentError::Unsupported(format!(
                "a thread on another machine can't read {}: attach it instead",
                file.name()
            )));
        };
        text.push_str(if at == 0 {
            "\n\nFiles with this message, in this folder:\n- "
        } else {
            "\n- "
        });
        text.push_str(&within.to_string_lossy());
    }
    Ok(text)
}

fn unsupported<T>(what: &str) -> Result<T, ProviderOperationFailure> {
    Err(ProviderOperationFailure::before_effect(
        AgentError::Unsupported(format!(
            "a thread on another machine can't do this yet: {what}"
        )),
    ))
}

impl ProviderSessionBackend for Connection {
    fn validate_input(
        &self,
        input: &ExecutionRequest,
        _: &EffectiveCapabilities,
    ) -> Result<(), AgentError> {
        let uploads = !input.user_message.uploads().is_empty();
        self.brings_files.store(uploads, Ordering::SeqCst);
        text_with_files(&input.user_message, &self.folder).map(drop)
    }

    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async { self.line.live() })
    }

    fn operation_capabilities(&self) -> ProviderOperationCapabilities {
        ProviderOperationCapabilities {
            negotiated: true,
            session_resume: true,
            ..ProviderOperationCapabilities::default()
        }
    }

    fn supports_turn_cancel(&self) -> bool {
        true
    }

    fn cancel_turn(&self, id: ExecutionId) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move {
            self.line.cancel(&id, ExecutionOutcome::Cancelled)?;
            self.stop_there();
            Ok(())
        })
    }

    fn execute(
        &self,
        input: ProviderInputFuture,
        handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        let (aways, thread) = (self.aways.clone(), self.thread.clone());
        let runs = self.line.change(|line| line.turn().is_some());
        let brings_files = self.brings_files.load(Ordering::SeqCst);
        let input = Box::pin(async move {
            let home = runs
                || aways
                    .files_home(&thread)
                    .await
                    .map_err(|error| AgentError::Transport(error.to_string()))?;
            if !home && brings_files {
                return Err(AgentError::Unsupported(
                    "the files of this thread are still on the other machine, so it takes no new ones: ask it to work without them".into(),
                ));
            }
            input.await
        });
        Box::pin(
            self.line
                .execute(input, handoff, |_, input| self.begin(input)),
        )
    }

    fn close(&self, request: SessionCloseRequest) -> CleanupFuture<'_> {
        Box::pin(async move {
            self.stop_there();
            self.line.stop(&request).0
        })
    }

    fn answer_question(&self, _: QuestionAnswer) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async { unsupported("answer a question") })
    }

    fn answer_permission(
        &self,
        _: PermissionAnswer,
    ) -> ProviderOperationFuture<'_, PermissionResolution> {
        Box::pin(async {
            Err(ProviderOperationFailure::permission_answer(
                AgentError::StalePermission,
                ProviderSessionState::Usable,
                PermissionSelectionState::Pending,
            ))
        })
    }

    fn cancel_permission(
        &self,
        _: PermissionCancellationRequest,
    ) -> ProviderOperationFuture<'_, PermissionCancellation> {
        Box::pin(async {
            Err(ProviderOperationFailure::before_effect(
                AgentError::StalePermission,
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{as_told, text_with_files};
    use crate::domain::AwayError;
    use nessa_agent_domain::agent_execution::{
        executions::ExecutionId,
        prompts::{LinkedFile, PersonWords, PromptText, UserMessage},
    };
    use std::path::Path;

    fn asked(paths: &[&str]) -> Option<String> {
        let files = paths
            .iter()
            .map(|path| LinkedFile::new((*path).to_owned()).unwrap())
            .collect();
        let text = Some(PromptText::new("Read these").unwrap());
        let message = UserMessage::new(text, Vec::new(), files, Vec::new()).unwrap();
        text_with_files(&message, Path::new("/work/app")).ok()
    }

    #[test]
    fn spec_words_005_words_a_machine_would_not_hear_are_refused() {
        let words = PersonWords::new(
            ExecutionId::new("theirs").unwrap(),
            PromptText::new("Keep it").unwrap(),
        )
        .unwrap();
        let message = UserMessage::text_only(PromptText::new("Read this").unwrap())
            .passing_on(vec![words])
            .unwrap();
        assert!(text_with_files(&message, Path::new("/work/app")).is_err());
    }

    #[test]
    fn spec_away_010_only_the_gateway_there_sends_its_failed_turn_again() {
        let failed = AwayError::TurnFailed("overloaded".into());
        assert!(!as_told(&failed).leaves_work_owed());
        assert!(as_told(&AwayError::Lost("no answer".into())).leaves_work_owed());
    }

    #[test]
    fn spec_away_009_attached_files_are_named_as_the_other_machine_sees_them() {
        assert_eq!(asked(&[]).unwrap(), "Read these");
        assert_eq!(
            asked(&["/work/app/a.txt", "/work/app/docs/b.md"]).unwrap(),
            "Read these\n\nFiles with this message, in this folder:\n- a.txt\n- docs/b.md"
        );
        assert_eq!(asked(&["/work/app/a.txt", "/home/me/b.md"]), None);
    }
}
