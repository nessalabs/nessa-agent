use futures_util::future::join_all;
use nessa_sdk::{sessions::SessionStorage, Applied};
use nessa_sdk::{Agent, AgentBuilder, Claude, Close, NewTurn, SendError, StartError, Turn};
use std::{collections::HashMap, path::PathBuf, sync::Arc};
use tokio::sync::Mutex;

pub enum Refusal {
    Stopping,
    Start(StartError),
    Send(SendError),
}

impl Refusal {
    pub fn may_have_happened(&self) -> bool {
        matches!(self, Self::Send(error) if error.applied() != Applied::No)
    }
}

pub struct Sessions {
    program: String,
    workspace: PathBuf,
    records: Arc<dyn SessionStorage>,
    agents: Mutex<Option<HashMap<String, Arc<Agent>>>>,
}

impl Sessions {
    pub fn new(program: String, workspace: PathBuf, records: Arc<dyn SessionStorage>) -> Self {
        Self {
            program,
            workspace,
            records,
            agents: Mutex::new(Some(HashMap::new())),
        }
    }

    pub async fn send(&self, session: &str, message: NewTurn) -> Result<Turn, Refusal> {
        let agent = self.open(session).await?;
        if let Err(error) = agent.start().await {
            self.let_go_of(session, &agent).await;
            return Err(Refusal::Start(error));
        }
        match agent.send(message).await {
            Ok(turn) => Ok(turn),
            Err(error) => {
                if matches!(
                    error,
                    SendError::Closed | SendError::NeedsClose | SendError::NotReady(_)
                ) {
                    self.let_go_of(session, &agent).await;
                }
                Err(Refusal::Send(error))
            }
        }
    }

    pub async fn running(&self, session: &str) -> Option<Arc<Agent>> {
        self.agents.lock().await.as_ref()?.get(session).cloned()
    }

    pub async fn end(&self, session: &str) -> Result<(), String> {
        let mut agents = self.agents.lock().await;
        let Some(agents) = agents.as_mut() else {
            return Ok(());
        };
        if let Some(agent) = agents.get(session) {
            agent
                .close(Close::Now)
                .await
                .map_err(|error| error.to_string())?;
            agents.remove(session);
        }
        Ok(())
    }

    pub async fn stop(&self) -> Vec<String> {
        let agents = self.agents.lock().await.take().unwrap_or_default();
        let closed = agents.into_iter().map(|(session, agent)| async move {
            agent.close(Close::ForRestart).await.err().map(|error| {
                eprintln!("{session}: {error}");
                session
            })
        });
        join_all(closed).await.into_iter().flatten().collect()
    }

    async fn open(&self, session: &str) -> Result<Arc<Agent>, Refusal> {
        let mut agents = self.agents.lock().await;
        let agents = agents.as_mut().ok_or(Refusal::Stopping)?;
        if let Some(agent) = agents.get(session) {
            return Ok(agent.clone());
        }
        let agent = AgentBuilder::new(Claude::at(&self.program), &self.workspace)
            .sessions(self.records.clone())
            .session(session)
            .acting_as("owner", "outside-server")
            .open()
            .await
            .map_err(Refusal::Start)?;
        let agent = Arc::new(agent);
        agents.insert(session.to_owned(), agent.clone());
        Ok(agent)
    }

    async fn let_go_of(&self, session: &str, broken: &Arc<Agent>) {
        let mut agents = self.agents.lock().await;
        let Some(agents) = agents.as_mut() else {
            return;
        };
        if !agents
            .get(session)
            .is_some_and(|held| Arc::ptr_eq(held, broken))
        {
            return;
        }
        match broken.close(Close::ForRestart).await {
            Ok(_) => drop(agents.remove(session)),
            Err(error) => eprintln!("{session}: {error}"),
        }
    }
}
