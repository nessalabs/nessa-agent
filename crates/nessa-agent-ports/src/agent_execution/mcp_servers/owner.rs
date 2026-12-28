//! Whose an MCP session is: the grant a host makes for one provider open.
use super::{CallGate, ForwardedResults, McpError, StandInGrant};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use std::sync::{Arc, Mutex, Weak};

/// A session opened under a grant, as revoking the grant ends it.
pub trait GrantedSession: Send + Sync {
    /// End the session with [`McpError::Closed`]. Its calls have ended when
    /// this returns; stopping what was started for it may still run.
    fn grant_revoked(self: Arc<Self>);
}

/// Whose a session is: the SDK session (a conversation's) its harness was
/// opened for, under one grant of the host's for that open. Each
/// [`McpOwner::new`] is a grant of its own, shared by its clones; sessions of
/// one grant are closed together when the host revokes it
/// ([`McpOwner::revoke`]), and none opens under it after.
#[derive(Clone)]
pub struct McpOwner {
    session: SessionId,
    grant: Arc<Grant>,
    gate: Option<Arc<dyn CallGate>>,
    environment: Vec<(String, String)>,
}

/// One grant. Whether it is revoked and which sessions were opened under it
/// share one lock, so registering a session (check, then add) and revoking
/// (set, then take) are each one step: a session either is registered
/// before the revocation, and is taken by it, or sees it and is refused —
/// whichever client it is opened through.
struct Grant {
    state: Mutex<GrantState>,
    /// What its sessions' stand-ins forwarded, until the binding holding the
    /// grant takes each for the tool call it was reported under.
    forwarded: ForwardedResults,
}
impl Default for Grant {
    fn default() -> Self {
        Self {
            state: Mutex::default(),
            forwarded: ForwardedResults::new(),
        }
    }
}
#[derive(Default)]
struct GrantState {
    revoked: bool,
    /// The sessions opened under it, so revoking it visits only its own.
    /// Each registration first drops those already ended, so between
    /// registrations it holds the open ones and those ended since the last.
    sessions: Vec<Weak<dyn GrantedSession>>,
}
impl McpOwner {
    /// A new grant for sessions opened for `session`.
    pub fn new(session: SessionId) -> Self {
        Self {
            session,
            grant: Arc::default(),
            gate: None,
            environment: Vec::new(),
        }
    }
    /// The same grant, with `environment` given to the process started for
    /// each session opened for it, on top of the server's configuration. It
    /// is no part of that configuration, so a value may be this grant's own
    /// secret.
    #[must_use]
    pub fn handing(self, environment: Vec<(String, String)>) -> Self {
        Self {
            environment,
            ..self
        }
    }
    /// What the process of a session opened for this owner is given besides
    /// its server's configuration.
    pub fn environment(&self) -> &[(String, String)] {
        &self.environment
    }
    /// The same grant, with `gate` asked before each request on its sessions.
    #[must_use]
    pub fn gated(self, gate: Arc<dyn CallGate>) -> Self {
        Self {
            gate: Some(gate),
            ..self
        }
    }
    /// What is asked before each request on a session opened for this owner.
    pub fn gate(&self) -> Option<Arc<dyn CallGate>> {
        self.gate.clone()
    }
    /// The SDK session these sessions belong to.
    pub fn session(&self) -> &SessionId {
        &self.session
    }
    /// The results this grant's stand-ins forwarded to their harness, shared,
    /// for comparing: only the SDK writes and takes them.
    pub fn forwarded(&self) -> ForwardedResults {
        self.grant.forwarded.clone()
    }
    /// The grant a host gives the binding for this owner's open: its stand-ins'
    /// `environment`, `held` until the grant is dropped (the host's revocation
    /// of this owner), and this owner's forwarded results — its own, so a
    /// grant cannot carry another owner's.
    pub fn stand_in_grant(
        &self,
        environment: Vec<(String, String)>,
        held: Box<dyn Send + Sync>,
    ) -> StandInGrant {
        StandInGrant::new(environment, held).with_forwarded(self.forwarded())
    }
    /// Whether `other` is this same grant.
    fn same_grant(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.grant, &other.grant)
    }
    /// Whether the grant was revoked. Only a hint before opening: a session is
    /// registered with [`Self::admit`], which decides.
    pub fn revoked(&self) -> bool {
        self.grant.state.lock().expect("grant").revoked
    }

    /// Make a session with `open` and hold it under the grant, in one step
    /// with the check that the grant still lives: a revocation either takes
    /// this session or is seen here. `open` runs under the grant's lock, so it
    /// must not wait or touch this grant.
    ///
    /// # Errors
    ///
    /// [`McpError::Closed`] once the grant is revoked, without calling `open`.
    pub fn admit<S: GrantedSession + 'static>(
        &self,
        open: impl FnOnce() -> Arc<S>,
    ) -> Result<Arc<S>, McpError> {
        let mut state = self.grant.state.lock().expect("grant");
        if state.revoked {
            return Err(McpError::Closed);
        }
        let session = open();
        let granted: Arc<dyn GrantedSession> = session.clone();
        state.sessions.retain(|each| each.strong_count() > 0);
        state.sessions.push(Arc::downgrade(&granted));
        Ok(session)
    }

    /// Run `check` while the grant is held as it is: it cannot be revoked
    /// until `check` returns. `check` must not wait or touch this grant.
    ///
    /// # Errors
    ///
    /// [`McpError::Closed`] once the grant is revoked, without calling
    /// `check`, and what `check` fails with.
    pub fn while_granted<T>(
        &self,
        check: impl FnOnce() -> Result<T, McpError>,
    ) -> Result<T, McpError> {
        let state = self.grant.state.lock().expect("grant");
        if state.revoked {
            return Err(McpError::Closed);
        }
        check()
    }

    /// Revoke the grant: no session opens under it from now on — one opening
    /// now is refused [`McpError::Closed`] — and each open one is ended
    /// ([`GrantedSession::grant_revoked`]).
    pub fn revoke(&self) {
        let granted = {
            let mut state = self.grant.state.lock().expect("grant");
            state.revoked = true;
            std::mem::take(&mut state.sessions)
        };
        for session in granted.iter().filter_map(Weak::upgrade) {
            session.grant_revoked();
        }
    }

    /// How many sessions the grant holds now, ended ones not yet dropped
    /// among them.
    #[cfg(any(test, feature = "test-support"))]
    pub fn held(&self) -> usize {
        self.grant.state.lock().expect("grant").sessions.len()
    }
}
impl PartialEq for McpOwner {
    fn eq(&self, other: &Self) -> bool {
        self.session == other.session && self.same_grant(other)
    }
}
impl Eq for McpOwner {}
impl std::fmt::Debug for McpOwner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpOwner")
            .field("session", &self.session)
            .field("revoked", &self.revoked())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
#[path = "../../../tests/application/agent_execution/mcp_servers/owner.rs"]
mod tests;
