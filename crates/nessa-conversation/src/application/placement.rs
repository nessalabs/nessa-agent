//! Where each conversation runs: here, on this gateway's own machine. Every
//! gateway runs only its own agents (ADR 1417); another machine is another
//! gateway, which the person reaches directly.
//!
//! ```text
//! start_slot ──▶ Environments::for_lease(conversation) ──▶ ConversationPlaces::read
//!   ──▶ here ──▶ the in-process environment
//!   ──▶ placed elsewhere by an earlier build ──▶ EnvironmentNotConfigured
//! delete ──▶ Environments::erase ──▶ ConversationPlaces::erase
//! ```
//!
//! Arrows are calls, in order. Earlier builds could place a conversation on
//! an SSH host, a paired computer, any paired computer, or a cloud VM of its
//! own, and kept that in a place record. Such a conversation is never run
//! here instead: its working folder and provider session are on that other
//! machine. It stays readable, and refuses to open its agent. A record this
//! build cannot read refuses that conversation's opening alone (ADR 202,
//! record scope).
use super::{
    ConversationError, Environment, EnvironmentFuture, OrgSandboxes, OtherMachines, PlaceRefused,
};
use nessa_conversation_core::ConversationId;
use std::sync::Arc;

const MOVED: &str = "this chat runs on another machine now, so its agent isn't started here";

/// Why a placement could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(unix),
    allow(dead_code, reason = "raised by the Unix gateway's store")
)]
pub enum PlacementError {
    /// The placement exists and this build cannot read it.
    Unreadable,
    /// The store could not be used just now.
    Unavailable,
    /// An earlier build placed the conversation away from this machine.
    Elsewhere,
    Moved,
}

impl From<PlacementError> for ConversationError {
    fn from(error: PlacementError) -> Self {
        match error {
            PlacementError::Unreadable => Self::PlacementUnreadable,
            PlacementError::Unavailable => Self::Unavailable,
            PlacementError::Elsewhere => Self::EnvironmentNotConfigured,
            PlacementError::Moved => Self::PlaceRefused(PlaceRefused(MOVED.into())),
        }
    }
}

/// The place records earlier builds kept. Implemented in infrastructure.
pub trait ConversationPlaces: Send + Sync {
    /// `Ok` when `conversation` runs here: it has no record, or its record
    /// says here.
    ///
    /// # Errors
    /// [`PlacementError::Elsewhere`] for one an earlier build placed on
    /// another machine.
    fn read<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> EnvironmentFuture<'a, Result<(), PlacementError>>;
    /// Forget where `conversation` ran, once its history is erased.
    fn erase<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> EnvironmentFuture<'a, Result<(), PlacementError>>;
}

/// Where this gateway's conversations run: here.
pub struct Environments {
    here: Arc<dyn Environment>,
    places: Arc<dyn ConversationPlaces>,
    sandboxes: Option<(Arc<dyn OrgSandboxes>, Arc<dyn SandboxEnvironments>)>,
    team_here: Option<Arc<dyn SandboxEnvironments>>,
    other_machines: Option<Arc<dyn OtherMachines>>,
    moved: Option<Arc<dyn ConversationPlaces>>,
}

pub trait SandboxEnvironments: Send + Sync {
    fn environment(
        &self,
        conversation: &ConversationId,
        initiator: Option<&str>,
    ) -> Arc<dyn Environment>;
}

#[cfg(any(test, feature = "test-support"))]
impl From<Arc<dyn Environment>> for Environments {
    /// Here, with no place records. For tests.
    fn from(here: Arc<dyn Environment>) -> Self {
        Self::new(here, Arc::new(NoPlaces))
    }
}

/// A place store for tests built with [`Environments::from`]: every
/// conversation runs here.
#[cfg(any(test, feature = "test-support"))]
struct NoPlaces;

#[cfg(any(test, feature = "test-support"))]
impl ConversationPlaces for NoPlaces {
    fn read<'a>(
        &'a self,
        _conversation: &'a ConversationId,
    ) -> EnvironmentFuture<'a, Result<(), PlacementError>> {
        Box::pin(async { Ok(()) })
    }
    fn erase<'a>(
        &'a self,
        _conversation: &'a ConversationId,
    ) -> EnvironmentFuture<'a, Result<(), PlacementError>> {
        Box::pin(async { Ok(()) })
    }
}

impl Environments {
    /// Here, and where earlier builds' place records are kept.
    #[cfg_attr(not(unix), allow(dead_code, reason = "the Unix gateway composes it"))]
    pub fn new(here: Arc<dyn Environment>, places: Arc<dyn ConversationPlaces>) -> Self {
        Self {
            here,
            places,
            sandboxes: None,
            team_here: None,
            other_machines: None,
            moved: None,
        }
    }

    pub fn with_sandboxes(
        mut self,
        sandboxes: Arc<dyn OrgSandboxes>,
        environments: Arc<dyn SandboxEnvironments>,
    ) -> Self {
        self.sandboxes = Some((sandboxes, environments));
        self
    }

    pub fn with_team_here(mut self, environments: Arc<dyn SandboxEnvironments>) -> Self {
        self.team_here = Some(environments);
        self
    }

    pub fn with_other_machines(mut self, machines: Arc<dyn OtherMachines>) -> Self {
        self.other_machines = Some(machines);
        self
    }

    pub fn with_moved_chats(mut self, moved: Arc<dyn ConversationPlaces>) -> Self {
        self.moved = Some(moved);
        self
    }

    pub async fn has_not_moved(
        &self,
        conversation: &ConversationId,
    ) -> Result<(), ConversationError> {
        match &self.moved {
            Some(moved) => moved.read(conversation).await.map_err(Into::into),
            None => Ok(()),
        }
    }

    async fn runs_here(&self, conversation: &ConversationId) -> Result<(), PlacementError> {
        self.places.read(conversation).await?;
        match &self.moved {
            Some(moved) => moved.read(conversation).await,
            None => Ok(()),
        }
    }

    pub fn starts_agents_here(
        &self,
        conversation: &ConversationId,
    ) -> Result<bool, ConversationError> {
        if self.sandboxes.is_some() {
            return Ok(false);
        }
        let placed = match &self.other_machines {
            Some(machines) => machines.placed(conversation)?,
            None => None,
        };
        Ok(placed.is_none())
    }

    pub fn other_machines(&self) -> Option<&Arc<dyn OtherMachines>> {
        self.other_machines.as_ref()
    }

    pub fn sandboxes(&self) -> Option<&Arc<dyn OrgSandboxes>> {
        self.sandboxes.as_ref().map(|(sandboxes, _)| sandboxes)
    }

    /// The environment `conversation`'s agent lease is asked of: here.
    ///
    /// # Errors
    /// [`ConversationError::EnvironmentNotConfigured`] for a conversation an
    /// earlier build placed on another machine; the placement store's own
    /// failures as [`PlacementError`] says.
    pub async fn for_lease(
        &self,
        conversation: &ConversationId,
        initiator: Option<&str>,
    ) -> Result<Arc<dyn Environment>, ConversationError> {
        self.runs_here(conversation).await?;
        if let Some(machines) = &self.other_machines {
            if let Some(there) = machines.environment(conversation)? {
                return Ok(there);
            }
        }
        Ok(match (&self.sandboxes, &self.team_here) {
            (Some((_, environments)), _) | (None, Some(environments)) => {
                environments.environment(conversation, initiator)
            }
            (None, None) => self.here.clone(),
        })
    }

    /// # Errors
    /// The placement store's own failures, as [`PlacementError`] says.
    pub async fn elsewhere(
        &self,
        conversation: &ConversationId,
    ) -> Result<bool, ConversationError> {
        match self.runs_here(conversation).await {
            Ok(()) => Ok(false),
            Err(PlacementError::Elsewhere | PlacementError::Moved) => Ok(true),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn began_elsewhere(
        &self,
        conversation: &ConversationId,
    ) -> Result<bool, ConversationError> {
        match self.places.read(conversation).await {
            Ok(()) => Ok(false),
            Err(PlacementError::Elsewhere) => Ok(true),
            Err(error) => Err(error.into()),
        }
    }

    /// Forget where `conversation` ran, once its history is erased.
    ///
    /// # Errors
    /// The placement store could not be used.
    pub async fn erase(&self, conversation: &ConversationId) -> Result<(), ConversationError> {
        if let Some(moved) = &self.moved {
            moved.erase(conversation).await?;
        }
        self.places.erase(conversation).await.map_err(Into::into)
    }
}
