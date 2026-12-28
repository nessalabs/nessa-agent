use std::path::Path;

use nessa_browser_session_store::JournalOpenError;

use crate::core::{Dataset, RunError};

pub(super) fn not_opened(path: &Path, cause: JournalOpenError) -> RunError {
    match cause {
        JournalOpenError::Open(error) => RunError::opening(Dataset::BrowserSessions, path, error),
        JournalOpenError::Unreadable { .. } | JournalOpenError::SweepRefused { .. } => {
            RunError::dataset_refused(Dataset::BrowserSessions, path, cause)
        }
        JournalOpenError::Deposed | JournalOpenError::Unavailable => {
            RunError::Authentication(cause.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{
        exit_code::reason,
        restart::{restart, Restart},
    };
    use nessa_browser_session_store::{journal_fixture::*, PersistentSessions};

    #[test]
    fn a_browser_session_journal_replay_refuses_stops_the_gateway_for_good() {
        let directory = private_directory();
        let path = directory.path().join("browser-sessions.sqlite3");
        write_journal(&path, "not a record\n").unwrap();
        let journal = journal(&path);
        let Err(cause) = PersistentSessions::open(journal, 100) else {
            panic!("the journal opened");
        };
        let error = not_opened(&path, cause);
        assert!(
            matches!(&error, RunError::Dataset(refusal)
                if refusal.dataset() == Dataset::BrowserSessions),
            "{error}"
        );
        assert_eq!(reason(&error), "datasetRefused");
        assert_eq!(restart(&error), Restart::Pointless);
        assert!(error.to_string().contains("line 1"), "{error}");
        assert_eq!(journal_text(&path).unwrap(), "not a record\n");
    }

    #[test]
    fn a_browser_session_journal_held_by_a_newer_leader_is_still_retried() {
        let directory = private_directory();
        let path = directory.path().join("browser-sessions.sqlite3");
        drop(journal(&path));
        let at = |epoch| opened_at(&path, epoch);
        let _newer = at(2).unwrap();
        let Err(cause) = at(1) else {
            panic!("an older leader raised the fence");
        };
        let error = not_opened(&path, cause);
        assert!(matches!(error, RunError::Authentication(_)), "{error}");
        assert_eq!(restart(&error), Restart::Worthwhile);
    }

    #[test]
    fn a_browser_session_journal_at_another_schema_version_stops_the_gateway_for_good() {
        let cause = schema_mismatch();
        let error = not_opened(Path::new("browser-sessions"), cause);
        assert!(matches!(&error, RunError::Dataset(_)), "{error}");
        assert_eq!(restart(&error), Restart::Pointless);
    }

    #[test]
    fn a_journal_with_no_room_for_its_own_sweep_stops_the_gateway_for_good() {
        let cause = JournalOpenError::SweepRefused {
            problem: "the journal has no room left for it",
        };
        let error = not_opened(Path::new("browser-sessions"), cause);
        assert!(matches!(&error, RunError::Dataset(_)), "{error}");
    }
}
