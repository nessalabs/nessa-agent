use std::{env, io, path::Path, path::PathBuf, process::ExitCode};

use nessa_messages::{Library, Missing};
use nessa_messages_apple::{OnThisMac, ThroughMessages, OSASCRIPT, WAITS_FOR_A_YES};

use crate::{answer, MAY_READ, MESSAGES};

pub struct Asker<'a> {
    pub own: &'a Path,
    pub home: &'a Path,
    pub asker: &'a Path,
}

pub fn run_if_asked(is_nessas_server: impl FnOnce(Asker<'_>) -> bool) -> Option<ExitCode> {
    let asked = env::args_os().nth(1)?;
    let done = if asked == MAY_READ {
        may_read()
    } else if asked == MESSAGES {
        one_answer(is_nessas_server)
    } else {
        return None;
    };
    Some(match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    })
}

fn home() -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    crate::on_a_mac::answer_for_itself()?;
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "whose messages to read is not known".to_owned())
}

fn may_read() -> Result<(), String> {
    match OnThisMac::new(home()?).missing() {
        Ok(missing) if missing != Some(Missing::FullDiskAccess) => Ok(()),
        _ => Err("macOS does not let Nessa read the messages".to_owned()),
    }
}

fn one_answer(is_nessas_server: impl FnOnce(Asker<'_>) -> bool) -> Result<(), String> {
    let home = home()?;
    #[cfg(target_os = "macos")]
    let (own, asker) = crate::on_a_mac::own_and_asker()?;
    #[cfg(not(target_os = "macos"))]
    let (own, asker) = (PathBuf::new(), PathBuf::new());
    let real_home = home.canonicalize().map_err(|error| error.to_string())?;
    if !is_nessas_server(Asker {
        own: &own,
        home: &real_home,
        asker: &asker,
    }) {
        return Err(format!("only Nessa may ask, not {}", asker.display()));
    }
    let library = OnThisMac::new(home);
    let sender = ThroughMessages::new(OSASCRIPT.into(), library.clone(), WAITS_FOR_A_YES);
    answer(&library, &sender, io::stdin(), io::stdout()).map_err(|error| error.to_string())
}
