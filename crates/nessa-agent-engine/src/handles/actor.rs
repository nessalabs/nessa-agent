//! Who acts through a handle.

use crate::agent_execution::{agents::AgentError, permissions::ActionContext};
use std::{error::Error, fmt};
use uuid::Uuid;

/// Who acts through the handles of an agent, as the records name them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Actor {
    principal: String,
    surface: String,
    request: Option<String>,
}

/// A name that no record can hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidActor(String);

impl fmt::Display for InvalidActor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "nobody can act under that name: {}", self.0)
    }
}
impl Error for InvalidActor {}

impl Actor {
    /// `principal` is the person or program that asks, and `surface` the program that
    /// it asks through.
    ///
    /// # Errors
    /// One of the names is empty, too long, or has a character that is not kept.
    pub fn new(
        principal: impl Into<String>,
        surface: impl Into<String>,
    ) -> Result<Self, InvalidActor> {
        let actor = Self {
            principal: principal.into(),
            surface: surface.into(),
            request: None,
        };
        match actor.asks("check") {
            Ok(_) => Ok(actor),
            Err(error) => Err(InvalidActor(error.to_string())),
        }
    }

    /// Who asks.
    pub fn principal(&self) -> &str {
        &self.principal
    }

    /// The program they ask through.
    pub fn surface(&self) -> &str {
        &self.surface
    }

    /// The request named `id`, unless a host named it.
    pub(super) fn asks(&self, id: &str) -> Result<ActionContext, AgentError> {
        let id = self.request.as_deref().unwrap_or(id);
        ActionContext::new(self.principal.as_str(), self.surface.as_str(), id)
    }

    /// A new act, under a request id of its own.
    pub(super) fn acts(&self) -> ActionContext {
        self.asks(&Uuid::new_v4().to_string())
            .expect("the names were checked")
    }
}

/// For a host that names its requests itself: what is asked in this actor's name is
/// recorded under this one's id.
impl From<ActionContext> for Actor {
    fn from(request: ActionContext) -> Self {
        Self {
            principal: request.principal_id().to_owned(),
            surface: request.surface_id().to_owned(),
            request: Some(request.request_id().to_owned()),
        }
    }
}
