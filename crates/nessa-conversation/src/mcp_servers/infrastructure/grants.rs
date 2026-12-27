//! The tokens the gateway issues to open conversations' harnesses: one for
//! each provider open of an SDK session (a conversation's), revoked when that
//! provider session ends. A stand-in's hello names one, and the session it
//! opens is that conversation's. The grant handed to the binding is the
//! owner's own (`McpOwner::stand_in_grant`), so it also carries the results
//! that open's stand-ins forward (#435).
use crate::mcp_servers::domain::{session_token, TokenDigest};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::mcp_servers::{
    McpOwner, StandInGrant, StandInGrants, MCP_SESSION_VARIABLE,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

pub const LENT_TOOLS_SOCKET_VARIABLE: &str = "NESSA_TOOL_SOCKET";
pub const LENT_TOOLS_PASS_VARIABLE: &str = "NESSA_TOOL_PASS";

/// Where tokens' random bytes come from.
pub trait TokenSource: Send + Sync {
    /// Fill `bytes` with fresh random bytes, or say why not.
    fn fill(&self, bytes: &mut [u8; 32]) -> Result<(), String>;
}

/// The operating system's random source.
pub struct OsTokens;
impl TokenSource for OsTokens {
    fn fill(&self, bytes: &mut [u8; 32]) -> Result<(), String> {
        getrandom::fill(bytes).map_err(|error| error.to_string())
    }
}

/// The grants live now, by the digest of each one's token.
#[derive(Clone)]
pub struct ConversationGrants {
    inner: Arc<Grants>,
}

struct Grants {
    tokens: Arc<dyn TokenSource>,
    live: Mutex<HashMap<TokenDigest, Pass>>,
    lending_at: Option<PathBuf>,
    /// Counts revocations, so what the gateway serves itself under a grant
    /// can look again whether its grant still lives.
    revocations: tokio::sync::watch::Sender<u64>,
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
                revocations: tokio::sync::watch::Sender::new(0),
            }),
        }
    }

    /// Whose a stand-in naming `token` is: the open it was issued for, while
    /// that grant lives. `None` for a token never issued, or revoked.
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

    pub fn lives(&self, token: &str) -> bool {
        let live = self.inner.live.lock().expect("grants");
        live.contains_key(&TokenDigest::of(token))
    }

    /// A watch that changes on every revocation: whoever holds a token
    /// looks again with [`Self::owner`] whether its grant lives.
    pub fn revocations(&self) -> tokio::sync::watch::Receiver<u64> {
        self.inner.revocations.subscribe()
    }

    /// How many grants are live now.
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
            // Without a token, this open's stand-ins are refused: its MCP
            // servers fail to start, and nothing else does.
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
        // The owner's own grant: it carries what this open's stand-ins
        // forward, for the binding to attach to the calls they answer.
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

/// Revokes one grant when dropped: its token is no longer let through, no
/// session opens under it, and the sessions opened with it are closed.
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
        self.grants
            .revocations
            .send_modify(|count| *count = count.wrapping_add(1));
    }
}
