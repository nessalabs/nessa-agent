use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::mcp_servers::{
    McpOwner, StandInGrant, StandInGrants, MCP_SESSION_VARIABLE,
};
use nessa_mcp_servers::domain::{session_token, TokenDigest};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

pub use nessa_types::mcp::{LENT_TOOLS_PASS_VARIABLE, LENT_TOOLS_SOCKET_VARIABLE};

pub trait TokenSource: Send + Sync {
    fn fill(&self, bytes: &mut [u8; 32]) -> Result<(), String>;
}

pub struct OsTokens;
impl TokenSource for OsTokens {
    fn fill(&self, bytes: &mut [u8; 32]) -> Result<(), String> {
        getrandom::fill(bytes).map_err(|error| error.to_string())
    }
}

#[derive(Clone)]
pub struct ConversationGrants {
    inner: Arc<Grants>,
}

struct Grants {
    tokens: Arc<dyn TokenSource>,
    live: Mutex<HashMap<TokenDigest, Pass>>,
    lending_at: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Opens {
    Servers,
    LentTools,
}

#[derive(Clone)]
struct Pass {
    owner: McpOwner,
    opens: Opens,
    shell: Vec<(String, String)>,
}

impl ConversationGrants {
    pub fn new(tokens: Arc<dyn TokenSource>) -> Self {
        Self::built(tokens, None)
    }

    pub fn lending(tokens: Arc<dyn TokenSource>, socket: PathBuf) -> Self {
        Self::built(tokens, Some(socket))
    }

    fn built(tokens: Arc<dyn TokenSource>, lending_at: Option<PathBuf>) -> Self {
        Self {
            inner: Arc::new(Grants {
                tokens,
                lending_at,
                live: Mutex::default(),
            }),
        }
    }

    pub fn owner(&self, token: &str) -> Option<McpOwner> {
        self.opened_by(token, Opens::Servers)
    }

    pub fn borrower(&self, token: &str) -> Option<McpOwner> {
        self.opened_by(token, Opens::LentTools)
    }

    pub fn shell_environment(&self, token: &str) -> Vec<(String, String)> {
        let live = self.inner.live.lock().expect("grants");
        live.get(&TokenDigest::of(token))
            .map(|pass| pass.shell.clone())
            .unwrap_or_default()
    }

    fn opened_by(&self, token: &str, opens: Opens) -> Option<McpOwner> {
        let live = self.inner.live.lock().expect("grants");
        let pass = live.get(&TokenDigest::of(token))?;
        (pass.opens == opens).then(|| pass.owner.clone())
    }

    #[cfg(all(any(test, feature = "test-support"), unix))]
    pub fn live(&self) -> usize {
        let live = self.inner.live.lock().expect("grants");
        live.values()
            .filter(|pass| pass.opens == Opens::Servers)
            .count()
    }
}

impl ConversationGrants {
    fn lending_pass(&self) -> Option<(String, String)> {
        let socket = self.inner.lending_at.as_ref()?.to_str()?.to_owned();
        let mut bytes = [0; 32];
        if let Err(error) = self.inner.tokens.fill(&mut bytes) {
            tracing::error!(%error, "no pass could be made; this session's agent uses no lent tools");
            return None;
        }
        Some((socket, session_token(bytes)))
    }
}

impl StandInGrants for ConversationGrants {
    fn grant(&self, session: &SessionId) -> StandInGrant {
        let mut bytes = [0; 32];
        if let Err(error) = self.inner.tokens.fill(&mut bytes) {
            tracing::error!(%error, "no MCP session token could be made; this session's MCP servers are off");
            return StandInGrant::new(Vec::new(), Box::new(()));
        }
        let token = session_token(bytes);
        let digest = TokenDigest::of(&token);
        let owner = McpOwner::new(session.clone());
        let mut digests = vec![digest];
        let mut agent_environment = Vec::new();
        let mut live = self.inner.live.lock().expect("grants");
        let pass = |opens, shell| Pass {
            owner: owner.clone(),
            opens,
            shell,
        };
        if let Some((socket, token)) = self.lending_pass() {
            let digest = TokenDigest::of(&token);
            live.insert(digest, pass(Opens::LentTools, Vec::new()));
            digests.push(digest);
            agent_environment = vec![
                (LENT_TOOLS_SOCKET_VARIABLE.to_owned(), socket),
                (LENT_TOOLS_PASS_VARIABLE.to_owned(), token),
            ];
        }
        live.insert(digest, pass(Opens::Servers, agent_environment.clone()));
        drop(live);
        let grant = owner.stand_in_grant(
            vec![(MCP_SESSION_VARIABLE.to_owned(), token)],
            Box::new(Revoke {
                grants: self.inner.clone(),
                digests,
                owner: owner.clone(),
            }),
        );
        grant.with_agent_environment(agent_environment)
    }
}

struct Revoke {
    grants: Arc<Grants>,
    digests: Vec<TokenDigest>,
    owner: McpOwner,
}
impl Drop for Revoke {
    fn drop(&mut self) {
        let mut live = self.grants.live.lock().expect("grants");
        for digest in &self.digests {
            live.remove(digest);
        }
        drop(live);
        self.owner.revoke();
    }
}
