use super::AuthenticatedSession;
use crate::application::ports::PortFuture;

pub trait SignedIn: Send + Sync {
    fn session(&self) -> &AuthenticatedSession;

    fn may_still_call(&self, method: &'static str) -> PortFuture<'_, bool>;
}
