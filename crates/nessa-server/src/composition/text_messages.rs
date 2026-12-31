use std::{path::PathBuf, sync::Arc};

use nessa_auth::application::ports::PolicyEvaluator;
use nessa_auth_adapters::local::SignInStore;
use nessa_gateway_messages::MessagesArea;
use nessa_messages::{Chat, Library, Message, Missing, Part, Person, Refused, Which};
use nessa_messages_apple::OnThisMac;

use crate::core::RunError;

pub(super) fn compose(hosted: bool) -> MessagesArea {
    let home = std::env::var_os("NESSA_MESSAGES_HOME").or_else(|| std::env::var_os("HOME"));
    let library: Arc<dyn Library> = match home {
        Some(home) if !hosted => Arc::new(OnThisMac::new(PathBuf::from(home))),
        _ => Arc::new(NobodysMac),
    };
    MessagesArea {
        library,
        program: std::env::current_exe().ok(),
    }
}

pub(super) fn asking_whose(
    store: &SignInStore,
    policy: Arc<dyn PolicyEvaluator>,
) -> Result<Arc<dyn PolicyEvaluator>, RunError> {
    store.asking_whose(policy).map_err(|error| {
        RunError::Authentication(format!("whose server this is could not be read: {error}"))
    })
}

struct NobodysMac;

const NONE: Refused = Refused::NotReady(Missing::Mac);

impl Library for NobodysMac {
    fn missing(&self) -> Option<Missing> {
        Some(Missing::Mac)
    }

    fn people(&self, _: &str, _: usize) -> Result<(Vec<Person>, bool), Refused> {
        Err(NONE)
    }

    fn chats(&self, _: bool, _: usize) -> Result<(Vec<Chat>, bool), Refused> {
        Err(NONE)
    }

    fn messages(&self, _: &Which) -> Result<Part<Message>, Refused> {
        Err(NONE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_messages_014_a_hosted_server_reads_nobodys_messages() {
        let library = compose(true).library;
        assert_eq!(library.missing(), Some(Missing::Mac));
        assert_eq!(library.people("mia", 5), Err(NONE));
        assert_eq!(library.chats(false, 5), Err(NONE));
        assert_eq!(library.messages(&Which::default()), Err(NONE));
    }
}
