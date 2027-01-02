use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::mcp_servers::{
    McpOwner, StandInGrant, StandInGrants, MCP_SESSION_VARIABLE,
};
use nessa_mcp_servers::domain::{session_token, TokenDigest};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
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

impl Grants {
    fn live(&self) -> MutexGuard<'_, HashMap<TokenDigest, Pass>> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }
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
        let live = self.inner.live();
        live.get(&TokenDigest::of(token))
            .map(|pass| pass.shell.clone())
            .unwrap_or_default()
    }

    fn opened_by(&self, token: &str, opens: Opens) -> Option<McpOwner> {
        let live = self.inner.live();
        let pass = live.get(&TokenDigest::of(token))?;
        (pass.opens == opens).then(|| pass.owner.clone())
    }

    #[cfg(all(any(test, feature = "test-support"), unix))]
    pub fn live(&self) -> usize {
        let live = self.inner.live();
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
        let mut live = self.inner.live();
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
        let mut live = self.grants.live();
        for digest in &self.digests {
            live.remove(digest);
        }
        drop(live);
        self.owner.revoke();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU8, Ordering};

    struct CountingTokens(AtomicU8);

    impl TokenSource for CountingTokens {
        fn fill(&self, bytes: &mut [u8; 32]) -> Result<(), String> {
            let next = self.0.fetch_add(1, Ordering::Relaxed);
            bytes.fill(next);
            Ok(())
        }
    }

    #[test]
    fn poisoned_grants_mutex_does_not_panic_on_drop_or_lookup() {
        let grants = ConversationGrants::new(Arc::new(CountingTokens(AtomicU8::new(1))));
        let session = SessionId::new("sess-poison").unwrap();
        let issued = grants.grant(&session);
        let token = issued
            .environment()
            .iter()
            .find(|(k, _)| k == MCP_SESSION_VARIABLE)
            .map(|(_, v)| v.clone())
            .expect("session token");

        let inner = grants.inner.clone();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _guard = inner.live.lock().unwrap();
            panic!("poison grants mutex");
        }));
        assert!(grants.inner.live.is_poisoned());

        assert!(grants.owner(&token).is_some());
        assert!(grants.shell_environment(&token).is_empty());
        drop(issued);
        assert!(grants.owner(&token).is_none());
    }
}
