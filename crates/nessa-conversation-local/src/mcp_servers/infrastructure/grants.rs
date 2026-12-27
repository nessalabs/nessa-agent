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

pub const LENT_TOOLS_SOCKET_VARIABLE: &str = "NESSA_TOOL_SOCKET";
pub const LENT_TOOLS_PASS_VARIABLE: &str = "NESSA_TOOL_PASS";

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
        let pass = |opens| Pass {
            owner: owner.clone(),
            opens,
        };
        live.insert(digest, pass(Opens::Servers));
        if let Some((socket, token)) = self.lending_pass() {
            let digest = TokenDigest::of(&token);
            live.insert(digest, pass(Opens::LentTools));
            digests.push(digest);
            agent_environment = vec![
                (LENT_TOOLS_SOCKET_VARIABLE.to_owned(), socket),
                (LENT_TOOLS_PASS_VARIABLE.to_owned(), token),
            ];
        }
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
