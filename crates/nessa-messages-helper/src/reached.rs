use std::path::{Path, PathBuf};
use std::sync::Arc;

use nessa_messages::{Library, NobodysMac, Sender};
use nessa_messages_apple::{OnThisMac, ThroughMessages, OSASCRIPT, WAITS_FOR_A_YES};

use crate::{helper_beside, ByHelper, LONGEST};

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

pub fn helper_of_the_app(server: &Path) -> Option<PathBuf> {
    let packed = server.with_file_name("manifest.json").is_file();
    (cfg!(target_os = "macos") && packed).then(|| helper_beside(server))
}

pub fn reached_from(
    elsewhere: Option<PathBuf>,
    home: Option<PathBuf>,
    server: Option<PathBuf>,
    helper: Option<PathBuf>,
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
    match (elsewhere, home, helper) {
        (None, Some(home), Some(helper)) => {
            let by_helper = Arc::new(ByHelper::new(helper.clone(), home, LONGEST));
            Reached {
                library: by_helper.clone(),
                sender: by_helper,
                program: Some(helper),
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
    use super::*;

    #[test]
    fn spec_messages_015_the_helper_is_the_program_to_let_in_where_there_is_one() {
        let path = |name: &str| Some(PathBuf::from(name));
        let named = |elsewhere, helper| {
            reached_from(elsewhere, path("/home"), path("/server"), helper).program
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
}
