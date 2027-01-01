use std::path::PathBuf;
use std::sync::Arc;

use nessa_messages::{Library, NobodysMac, Sender};
use nessa_messages_apple::{OnThisMac, ThroughMessages, OSASCRIPT, WAITS_FOR_A_YES};

use crate::{executable_of, ByTheApp, LONGEST};

pub struct Reached {
    pub library: Arc<dyn Library>,
    pub sender: Arc<dyn Sender>,
    pub program: Option<PathBuf>,
}

impl Reached {
    pub fn nobodys() -> Self {
        Self {
            library: Arc::new(NobodysMac),
            sender: Arc::new(NobodysMac),
            program: None,
        }
    }
}

pub fn reached_from(
    elsewhere: Option<PathBuf>,
    home: Option<PathBuf>,
    server: Option<PathBuf>,
    app: Option<PathBuf>,
) -> Reached {
    let itself = |home: PathBuf, osascript: PathBuf| {
        let library = OnThisMac::new(home);
        Reached {
            sender: Arc::new(ThroughMessages::new(
                osascript,
                library.clone(),
                WAITS_FOR_A_YES,
            )),
            library: Arc::new(library),
            program: server,
        }
    };
    match (elsewhere, home, app) {
        (None, Some(home), Some(app)) => {
            let by_the_app = Arc::new(ByTheApp::new(executable_of(&app), home, LONGEST));
            Reached {
                library: by_the_app.clone(),
                sender: by_the_app,
                program: Some(app),
            }
        }
        (Some(home), ..) => {
            let stand_in = home.join("osascript");
            itself(home, stand_in)
        }
        (None, Some(home), None) if cfg!(target_os = "macos") => itself(home, OSASCRIPT.into()),
        (None, Some(home), None) => Reached {
            sender: Arc::new(NobodysMac),
            ..itself(home, OSASCRIPT.into())
        },
        (None, None, _) => Reached::nobodys(),
    }
}

#[cfg(test)]
mod tests {
    use nessa_messages::Refused;

    use super::*;

    #[test]
    fn spec_messages_015_the_app_is_the_program_to_let_in_where_it_started_the_server() {
        let path = |name: &str| Some(PathBuf::from(name));
        let named =
            |elsewhere, app| reached_from(elsewhere, path("/home"), path("/server"), app).program;
        let app = || path("/Applications/Nessa.app");
        assert_eq!(named(None, app()), app());
        assert_eq!(named(None, None), path("/server"));
        assert_eq!(named(path("/made-up"), app()), path("/server"));
    }

    #[test]
    fn spec_messages_015_an_app_that_is_gone_is_a_failure_and_the_server_never_reads_instead() {
        let home = tempfile::tempdir().unwrap();
        let gone = home.path().join("Nessa.app");
        let reached = reached_from(None, Some(home.path().into()), None, Some(gone.clone()));
        match reached.library.missing() {
            Err(Refused::Failed(why)) => {
                assert!(
                    why.contains(&*executable_of(&gone).to_string_lossy()),
                    "{why}"
                );
            }
            other => panic!("{other:?}"),
        }
    }
}
