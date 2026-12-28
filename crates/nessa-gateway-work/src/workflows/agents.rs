use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError, Weak},
    time::Duration,
};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::commands::MutationFailure;
use nessa_auth_ports::application::app_credential::is_app_principal;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    error_code, ConversationCaller, ConversationError, ConversationService, RequestedConversation,
    SubmissionMode, SubmittedMessage, ThreadTurn, WORKFLOW_SURFACE_PREFIX,
};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId};
use nessa_timer::clock;
use nessa_workflows::{
    application::{AgentPlace, AgentWork, Agents, Given, StepProblem, MAX_GAVE_BYTES},
    domain::{Owner, WorkName},
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const LOOK_AGAIN: Duration = Duration::from_secs(1);
const UNREADABLE_FOR: u32 = 60;
const UNREADABLE: &str = "session_unreadable";

type OneAtATime = tokio::sync::Mutex<()>;

pub struct ServiceAgents {
    service: Arc<ConversationService>,
    starting: Mutex<HashMap<String, Weak<OneAtATime>>>,
}

fn named(name: &WorkName, what: &str) -> String {
    let (run, step) = (name.run.as_str(), name.step.as_str());
    let named = format!("workflow {what}\n{run}\n{step}\n{}", name.tries);
    let mut id = [0_u8; 16];
    id.copy_from_slice(&Sha256::digest(named.as_bytes())[..16]);
    Uuid::from_bytes(id).to_string()
}

struct Session {
    id: ConversationId,
    is_own: bool,
    turn: String,
    owner: Owner,
    surface: String,
    begun_by: String,
}

impl Session {
    fn of(place: &AgentPlace) -> Result<Self, StepProblem> {
        let AgentPlace {
            owner,
            workflow,
            name,
            session,
            begun_by,
        } = place;
        let own = || named(name, "session");
        let id = ConversationId::new(&session.clone().unwrap_or_else(own));
        Ok(Self {
            id: id.map_err(|_| StepProblem::Broken("a session id".into()))?,
            is_own: session.is_none(),
            turn: named(name, "turn"),
            owner: owner.clone(),
            surface: format!("{WORKFLOW_SURFACE_PREFIX}{}", workflow.as_str()),
            begun_by: begun_by.clone(),
        })
    }

    fn caller(&self, action: &str) -> Result<ConversationCaller, StepProblem> {
        let refused = |_| StepProblem::Broken("whose work it is".into());
        Ok(ConversationCaller {
            organization_id: OrganizationId::new(&self.owner.organization).map_err(refused)?,
            principal_id: PrincipalId::new(&self.owner.person).map_err(refused)?,
            surface_id: self.surface.clone(),
            action_id: format!("{action}-{}", self.turn),
            person: None,
        })
    }
}

fn refused(error: &ConversationError) -> StepProblem {
    StepProblem::AgentUnavailable(error_code(error).as_str().into())
}

fn shortened(value: &Value, most: usize) -> Value {
    let whole = value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned);
    if whole.len() <= most {
        return value.clone();
    }
    let mut at = most;
    while !whole.is_char_boundary(at) {
        at -= 1;
    }
    let shown = &whole[..at];
    let left = whole.len() - shown.len();
    Value::String(format!("{shown}… (cut here, {left} more bytes)"))
}

fn message(work: &AgentWork, most: usize) -> Result<String, StepProblem> {
    let Given { start, steps, now } = &work.given;
    let steps = steps
        .iter()
        .map(|(step, gave)| (step.clone(), shortened(gave, most)));
    let given = Given {
        start: shortened(start, most),
        steps: steps.collect(),
        now: *now,
    };
    let has_given = !given.start.is_null() || !given.steps.is_empty();
    let is_own = work.place.session.is_none();
    let (asked, called, id) = (&work.asked, &work.called, work.place.workflow.as_str());
    let told = if is_own {
        format!(
            "This is one step of the workflow \"{called}\". Your last message is what the next steps get."
        )
    } else {
        format!(
            "Sent by a workflow (scheduleId {id}), not typed by your person. \
             list_schedules, schedule_message and delete_schedule show, change and end its schedule."
        )
    };
    if !is_own && !has_given {
        return Ok(format!("{asked}\n\n{told}"));
    }
    let given = serde_json::to_string_pretty(&given);
    let given = given.map_err(|_| StepProblem::Broken("what the step was given".into()))?;
    Ok(format!(
        "{asked}\n\n{told} What the run started with and what the steps before this one gave:\n\n```json\n{given}\n```"
    ))
}

fn message_that_fits(work: &AgentWork, fits: impl Fn(&str) -> bool) -> Result<String, StepProblem> {
    let mut most = MAX_GAVE_BYTES;
    while most > 0 {
        let text = message(work, most)?;
        if fits(&text) {
            return Ok(text);
        }
        most /= 2;
    }
    Err(StepProblem::AgentUnavailable("message_too_large".into()))
}

async fn begin(
    service: &ConversationService,
    session: &Session,
    text: String,
) -> Result<(), StepProblem> {
    let begun_by = PrincipalId::new(&session.begun_by)
        .map_err(|_| StepProblem::Broken("who began the run".into()))?;
    if !is_app_principal(&begun_by) {
        return start(service, session, begun_by, text).await;
    }
    let app = ConversationCaller {
        principal_id: begun_by.clone(),
        ..session.caller("begin")?
    };
    service
        .while_unfenced(&app, start(service, session, begun_by, text))
        .await
        .map_err(|error| refused(&error))?
}

async fn start(
    service: &ConversationService,
    session: &Session,
    app: PrincipalId,
    text: String,
) -> Result<(), StepProblem> {
    if session.is_own {
        let caller = session.caller("open")?;
        let asked = RequestedConversation {
            begun_by: Some(app),
            approval_mode: Some(ConversationApprovalMode::Auto),
            ..RequestedConversation::default()
        };
        let opened = service.create(session.id.clone(), caller, asked);
        opened.await.map_err(|error| refused(&error))?;
    }
    let begun = service.execution_saved(&session.id, &session.turn).await;
    if begun.map_err(|error| refused(&error))? {
        return Ok(());
    }
    let message = SubmittedMessage {
        text,
        ..SubmittedMessage::default()
    };
    let (id, caller) = (session.id.clone(), session.caller("ask")?);
    let sent = service.submit(
        id,
        caller,
        session.turn.clone(),
        message,
        SubmissionMode::Queue,
    );
    sent.await.map(drop).map_err(|error| refused(&error))
}

impl ServiceAgents {
    pub fn new(service: Arc<ConversationService>) -> Self {
        Self {
            service,
            starting: Mutex::default(),
        }
    }

    async fn alone(&self, session: &Session) -> tokio::sync::OwnedMutexGuard<()> {
        let one = {
            let mut starting = self.starting.lock().unwrap_or_else(PoisonError::into_inner);
            starting.retain(|_, one| one.strong_count() > 0);
            let kept = starting.get(&session.turn).and_then(Weak::upgrade);
            let one = kept.unwrap_or_default();
            starting.insert(session.turn.clone(), Arc::downgrade(&one));
            one
        };
        one.lock_owned().await
    }

    async fn ended(&self, session: &Session) -> Result<String, StepProblem> {
        let caller = session.caller("read")?;
        let mut unreadable = 0;
        loop {
            let turn = self
                .service
                .thread_turn_end(&session.id, &caller, &session.turn);
            match turn.await {
                ThreadTurn::Ended("completed", reply) => return Ok(reply.unwrap_or_default()),
                ThreadTurn::Ended(outcome, _) => {
                    return Err(StepProblem::AgentFailed(outcome.into()))
                }
                _ if self.is_gone(session).await? => {
                    return Err(StepProblem::AgentFailed("session_deleted".into()));
                }
                ThreadTurn::Unfinished => unreadable = 0,
                ThreadTurn::Unreadable => unreadable += 1,
            }
            if unreadable >= UNREADABLE_FOR {
                return Err(StepProblem::AgentFailed(UNREADABLE.into()));
            }
            clock::sleep(LOOK_AGAIN).await;
        }
    }

    async fn is_gone(&self, session: &Session) -> Result<bool, StepProblem> {
        let caller = session.caller("read")?;
        let read = self.service.authorize_read(&session.id, &caller).await;
        Ok(matches!(
            read,
            Err(ConversationError::Deleted | ConversationError::NotFound)
        ))
    }

    async fn halt(&self, session: &Session) -> Result<(), StepProblem> {
        let _alone = self.alone(session).await;
        let unavailable = || StepProblem::AgentUnavailable("unavailable".into());
        let commands = self.service.commands().ok_or_else(unavailable)?;
        let (id, caller) = (session.id.clone(), session.caller("stop")?);
        let stopped = self
            .service
            .stop_command(commands, id, caller, session.turn.clone());
        match stopped.await {
            Ok(_)
            | Err(MutationFailure::Target(
                ConversationError::Deleted | ConversationError::NotFound,
            )) => Ok(()),
            Err(MutationFailure::Target(error)) => Err(refused(&error)),
            Err(_) => Err(unavailable()),
        }
    }

    async fn put_away(&self, session: &Session) {
        if !session.is_own {
            return;
        }
        let Ok(caller) = session.caller("archive") else {
            return;
        };
        if let Err(error) = self.service.archive(session.id.clone(), caller, true).await {
            tracing::warn!(%error, "a workflow step's session stays in the list");
        }
    }
}

#[async_trait]
impl Agents for ServiceAgents {
    async fn work(&self, work: AgentWork) -> Result<String, StepProblem> {
        let session = Session::of(&work.place)?;
        let turn = session.turn.clone();
        let text = message_that_fits(&work, |text| {
            self.service.check_message(&turn, text).is_ok()
        })?;
        let alone = self.alone(&session).await;
        let service = self.service.clone();
        let starting = nessa_telemetry::spawn(async move {
            let begun = begin(&service, &session, text).await;
            drop(alone);
            (session, begun)
        });
        let starting = starting.await;
        let unavailable = |_| StepProblem::AgentUnavailable("unavailable".into());
        let (session, begun) = starting.map_err(unavailable)?;
        let has_begun = begun.is_ok();
        let ended = match begun {
            Ok(()) => self.ended(&session).await,
            Err(problem) => Err(problem),
        };
        if ended.is_err() && self.service.is_retiring() {
            return std::future::pending().await;
        }
        match &ended {
            Ok(_) => self.put_away(&session).await,
            Err(problem)
                if !has_begun || *problem == StepProblem::AgentFailed(UNREADABLE.into()) =>
            {
                if let Err(problem) = self.halt(&session).await {
                    tracing::warn!(?problem, "a failed workflow step's agent was not stopped");
                }
            }
            Err(_) => {}
        }
        ended
    }

    async fn stop(&self, place: &AgentPlace) -> Result<(), StepProblem> {
        let session = Session::of(place)?;
        self.halt(&session).await?;
        self.put_away(&session).await;
        Ok(())
    }

    fn session(&self, name: &WorkName) -> String {
        named(name, "session")
    }
}
