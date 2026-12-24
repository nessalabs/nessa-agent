use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError, Weak},
    time::Duration,
};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::commands::MutationFailure;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    error_code, ConversationCaller, ConversationError, ConversationService, RequestedConversation,
    SubmissionMode, SubmittedMessage, ThreadTurn,
};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId};
use nessa_timer::clock;
use nessa_workflows::{
    application::{AgentWork, Agents, StepProblem},
    domain::{Owner, WorkName},
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const LOOK_AGAIN: Duration = Duration::from_secs(1);
const UNREADABLE_FOR: u32 = 60;
const SURFACE: &str = "workflows";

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
    turn: String,
    owner: Owner,
}

impl Session {
    fn of(owner: &Owner, name: &WorkName) -> Result<Self, StepProblem> {
        let id = ConversationId::new(&named(name, "session"));
        Ok(Self {
            id: id.map_err(|_| StepProblem::Broken("a session id".into()))?,
            turn: named(name, "turn"),
            owner: owner.clone(),
        })
    }

    fn caller(&self, action: &str) -> Result<ConversationCaller, StepProblem> {
        let refused = |_| StepProblem::Broken("whose work it is".into());
        Ok(ConversationCaller {
            organization_id: OrganizationId::new(&self.owner.organization).map_err(refused)?,
            principal_id: PrincipalId::new(&self.owner.person).map_err(refused)?,
            surface_id: SURFACE.into(),
            action_id: format!("{action}-{}", self.turn),
            person: None,
        })
    }
}

fn refused(error: &ConversationError) -> StepProblem {
    StepProblem::AgentUnavailable(error_code(error).as_str().into())
}

fn message(work: &AgentWork) -> Result<String, StepProblem> {
    let given = serde_json::to_string_pretty(&work.given);
    let given = given.map_err(|_| StepProblem::Broken("what the step was given".into()))?;
    Ok(format!(
        "{}\n\nThis is one step of the workflow \"{}\". Your last message is what the next steps get. \
         What the run started with and what the steps before this one gave:\n\n```json\n{given}\n```",
        work.asked, work.workflow
    ))
}

async fn begin(
    service: &ConversationService,
    session: &Session,
    text: String,
) -> Result<(), StepProblem> {
    let asked = RequestedConversation {
        approval_mode: Some(ConversationApprovalMode::Auto),
        ..RequestedConversation::default()
    };
    let opened = service.create(session.id.clone(), session.caller("open")?, asked);
    opened.await.map_err(|error| refused(&error))?;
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
                ThreadTurn::Unfinished => unreadable = 0,
                ThreadTurn::Unreadable => unreadable += 1,
            }
            if unreadable >= UNREADABLE_FOR {
                return Err(StepProblem::AgentFailed("session_unreadable".into()));
            }
            clock::sleep(LOOK_AGAIN).await;
        }
    }

    async fn put_away(&self, session: &Session) {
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
        let session = Session::of(&work.owner, &work.name)?;
        let text = message(&work)?;
        let alone = self.alone(&session).await;
        let service = self.service.clone();
        let starting = nessa_telemetry::spawn(async move {
            let begun = begin(&service, &session, text).await;
            drop(alone);
            begun.map(|()| session)
        });
        let session = starting
            .await
            .map_err(|_| StepProblem::AgentUnavailable("unavailable".into()))??;
        let ended = self.ended(&session).await;
        self.put_away(&session).await;
        ended
    }

    async fn stop(&self, owner: &Owner, name: &WorkName) -> Result<(), StepProblem> {
        let session = Session::of(owner, name)?;
        let _alone = self.alone(&session).await;
        let unavailable = || StepProblem::AgentUnavailable("unavailable".into());
        let commands = self.service.commands().ok_or_else(unavailable)?;
        let (id, caller) = (session.id.clone(), session.caller("stop")?);
        let stopped = self
            .service
            .stop_command(commands, id, caller, session.turn.clone());
        match stopped.await {
            Ok(_) => {}
            Err(MutationFailure::Target(ConversationError::NotFound)) => return Ok(()),
            Err(MutationFailure::Target(error)) => return Err(refused(&error)),
            Err(_) => return Err(unavailable()),
        }
        self.put_away(&session).await;
        Ok(())
    }

    fn session(&self, name: &WorkName) -> String {
        named(name, "session")
    }
}
