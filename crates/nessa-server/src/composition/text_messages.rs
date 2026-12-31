use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use nessa_auth::application::ports::PolicyEvaluator;
use nessa_auth_adapters::local::SignInStore;
use nessa_gateway_messages::MessagesArea;
use nessa_messages::{Behind, Chat, Library, Message, Missing, Part, Person, Refused, Which};
use nessa_messages_apple::OnThisMac;
use nessa_messages_helper::{helper_beside, ByHelper, LONGEST};

use crate::core::RunError;

pub(super) fn compose(hosted: bool) -> MessagesArea {
    let elsewhere = std::env::var_os("NESSA_MESSAGES_HOME").map(PathBuf::from);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let server = std::env::current_exe().ok();
    if hosted {
        return MessagesArea {
            library: Arc::new(NobodysMac),
            program: None,
        };
    }
    let helper = server.as_deref().and_then(helper_of_the_app);
    read_from(elsewhere, home, server, helper)
}

fn helper_of_the_app(server: &Path) -> Option<PathBuf> {
    let packed = server.with_file_name("manifest.json").is_file();
    (cfg!(target_os = "macos") && packed).then(|| helper_beside(server))
}

fn read_from(
    elsewhere: Option<PathBuf>,
    home: Option<PathBuf>,
    server: Option<PathBuf>,
    helper: Option<PathBuf>,
) -> MessagesArea {
    let (library, program): (Arc<dyn Library>, _) = match (elsewhere, home, helper) {
        (None, Some(home), Some(helper)) => (
            Arc::new(ByHelper::new(helper.clone(), home, LONGEST)),
            Some(helper),
        ),
        (Some(home), ..) | (None, Some(home), None) => (Arc::new(OnThisMac::new(home)), server),
        (None, None, _) => (Arc::new(NobodysMac), None),
    };
    MessagesArea { library, program }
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
    fn missing(&self) -> Result<Option<Missing>, Refused> {
        Ok(Some(Missing::Mac))
    }

    fn people(&self, _: &str, _: usize) -> Result<(Vec<Person>, bool), Refused> {
        Err(NONE)
    }

    fn behind(&self, _: &str) -> Result<Behind, Refused> {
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
    fn spec_messages_015_the_helper_is_the_program_to_let_in_where_there_is_one() {
        let path = |name: &str| Some(PathBuf::from(name));
        let named = |elsewhere, helper| {
            read_from(elsewhere, path("/home"), path("/server"), helper).program
        };
        assert_eq!(named(None, path("/helper")), path("/helper"));
        assert_eq!(named(None, None), path("/server"));
        assert_eq!(named(path("/made-up"), path("/helper")), path("/server"));
    }

    #[test]
    fn spec_messages_015_the_apps_server_asks_the_helper_even_when_it_is_gone() {
        let folder = tempfile::tempdir().unwrap();
        let server = folder.path().join("nessa");
        assert_eq!(helper_of_the_app(&server), None);
        std::fs::write(folder.path().join("manifest.json"), "{}").unwrap();
        let on_a_mac = cfg!(target_os = "macos").then(|| helper_beside(&server));
        assert_eq!(helper_of_the_app(&server), on_a_mac);
    }

    #[test]
    fn spec_messages_014_a_hosted_server_reads_nobodys_messages() {
        let library = compose(true).library;
        assert_eq!(library.missing(), Ok(Some(Missing::Mac)));
        assert_eq!(library.people("mia", 5), Err(NONE));
        assert_eq!(library.chats(false, 5), Err(NONE));
        assert_eq!(library.messages(&Which::default()), Err(NONE));
    }
}
