use futures_util::future::join_all;
use nessa_sdk::{
    sessions::SessionStorage, Actor, Agent, AgentBuilder, Applied, Claude, Close, NewTurn,
    SendError, StartError, Turn,
};
use std::{
    collections::HashMap,
    ops::Deref,
    path::PathBuf,
    sync::{Arc, Weak},
};
use tokio::sync::{oneshot, Mutex};

pub enum Refusal {
    Stopping,
    Open(StartError),
    Send(SendError),
}

impl Refusal {
    pub fn may_have_happened(&self) -> bool {
        match self {
            Self::Stopping | Self::Open(_) => true,
            Self::Send(error) => error.applied() != Applied::No,
        }
    }
}

pub struct InUse {
    agent: Agent,
    _until_dropped: oneshot::Sender<()>,
}

impl Deref for InUse {
    type Target = Agent;

    fn deref(&self) -> &Agent {
        &self.agent
    }
}

struct Kept {
    agent: Arc<InUse>,
    unused: oneshot::Receiver<()>,
}

type Agents = HashMap<String, Kept>;

pub struct Sessions {
    program: String,
    workspace: PathBuf,
    records: Arc<dyn SessionStorage>,
    agents: Mutex<Option<Agents>>,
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
        let _ = agent.start().await;
        let sent = agent.send(message).await;
        let broken = matches!(
            sent,
            Err(SendError::Closed | SendError::NeedsClose | SendError::NotReady(_))
        );
        let used = Arc::downgrade(&agent);
        drop(agent);
        if broken {
            self.let_go_of(session, &used).await;
        }
        sent.map_err(Refusal::Send)
    }

    pub async fn running(&self, session: &str) -> Option<Arc<InUse>> {
        let agents = self.agents.lock().await;
        Some(agents.as_ref()?.get(session)?.agent.clone())
    }

    pub async fn end(&self, session: &str) -> Result<(), String> {
        let mut agents = self.agents.lock().await;
        let agents = agents.as_mut().ok_or("the server stops")?;
        close(agents, session, Close::Now).await
    }

    pub async fn stop(&self) -> Vec<String> {
        let agents = self.agents.lock().await.take().unwrap_or_default();
        let closed = agents.into_iter().map(|(session, kept)| async move {
            let released = released(&session, &kept.agent, Close::ForRestart).await;
            released.is_err().then_some(session)
        });
        join_all(closed).await.into_iter().flatten().collect()
    }

    async fn open(&self, session: &str) -> Result<Arc<InUse>, Refusal> {
        let mut agents = self.agents.lock().await;
        let agents = agents.as_mut().ok_or(Refusal::Stopping)?;
        if let Some(kept) = agents.get(session) {
            return Ok(kept.agent.clone());
        }
        let agent = AgentBuilder::new(Claude::at(&self.program), &self.workspace)
            .sessions(self.records.clone())
            .session(session)
            .acting_as(Actor::new("owner", "outside-server").expect("names that records keep"))
            .open()
            .await
            .map_err(Refusal::Open)?;
        let (until_dropped, unused) = oneshot::channel();
        let agent = Arc::new(InUse {
            agent,
            _until_dropped: until_dropped,
        });
        let kept = Kept {
            agent: agent.clone(),
            unused,
        };
        agents.insert(session.to_owned(), kept);
        Ok(agent)
    }

    async fn let_go_of(&self, session: &str, broken: &Weak<InUse>) {
        let mut agents = self.agents.lock().await;
        let Some(agents) = agents.as_mut() else {
            return;
        };
        let same = |kept: &Kept| Arc::as_ptr(&kept.agent) == broken.as_ptr();
        if agents.get(session).is_some_and(same) {
            let _ = close(agents, session, Close::ForRestart).await;
        }
    }
}

async fn close(agents: &mut Agents, session: &str, how: Close) -> Result<(), String> {
    let Some(kept) = agents.get(session) else {
        return Ok(());
    };
    released(session, &kept.agent, how).await?;
    if let Some(Kept { agent, unused }) = agents.remove(session) {
        drop(agent);
        let _ = unused.await;
    }
    Ok(())
}

async fn released(session: &str, agent: &Agent, how: Close) -> Result<(), String> {
    let Err(error) = agent.close(how).await else {
        return Ok(());
    };
    eprintln!("{session}: {error}");
    if error.report().released() {
        Ok(())
    } else {
        Err(error.to_string())
    }
}

#[cfg(test)]
mod tests;
