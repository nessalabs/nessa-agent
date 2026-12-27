use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use super::batch::Batch;

#[cfg(target_os = "macos")]
pub(super) mod icloud;

pub(super) const LONGEST_READY_WAIT: Duration = Duration::from_secs(45);

pub(super) const READY_POLL: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Readied {
    #[cfg(target_os = "macos")]
    Ready,
    #[cfg(target_os = "macos")]
    StillComing,
    Refused(String),
}

pub type ReadyFuture<'a> = Pin<Box<dyn Future<Output = Option<Readied>> + Send + 'a>>;

pub trait MakeReadable: Send + Sync {
    fn make_ready<'a>(
        &'a self,
        path: &'a Path,
        within: Duration,
        poll: Duration,
    ) -> ReadyFuture<'a>;
}

pub struct Readiness {
    handlers: Vec<Arc<dyn MakeReadable>>,
}

impl Readiness {
    pub fn new(handlers: Vec<Arc<dyn MakeReadable>>) -> Self {
        Self { handlers }
    }

    pub(super) async fn make_ready(
        &self,
        path: &Path,
        within: Duration,
        poll: Duration,
    ) -> Readied {
        for handler in &self.handlers {
            if let Some(readied) = handler.make_ready(path, within, poll).await {
                return readied;
            }
        }
        Readied::Refused("nothing here can make this file readable".to_string())
    }
}

pub trait Announce: Send + Sync {
    fn began(&self, batch: &Batch, gesture: Gesture);
    fn readying(&self, id: &str, name: &str);
    fn settled(&self, id: &str);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Gesture {
    Picked,
    Dropped,
}

pub(super) const READYING_EVENT: &str = "nessa://attachment-readying";

pub(super) const BATCH_EVENT: &str = "nessa://attachment-batch";

pub(super) struct Telling<'a>(pub &'a AppHandle);

pub(super) fn beginning(batch: &Batch, gesture: Gesture) -> serde_json::Value {
    serde_json::json!({ "batch": batch, "gesture": gesture })
}

impl Announce for Telling<'_> {
    fn began(&self, batch: &Batch, gesture: Gesture) {
        self.tell(BATCH_EVENT, beginning(batch, gesture));
    }
    fn readying(&self, id: &str, name: &str) {
        self.say(id, name, true);
    }
    fn settled(&self, id: &str) {
        self.say(id, "", false);
    }
}

impl Telling<'_> {
    fn say(&self, id: &str, name: &str, readying: bool) {
        self.tell(
            READYING_EVENT,
            serde_json::json!({ "id": id, "name": name, "readying": readying }),
        );
    }
    fn tell(&self, event: &str, payload: serde_json::Value) {
        let _ = self.0.emit_to(crate::panel::MAIN_WINDOW, event, payload);
    }
}

#[cfg(test)]
pub struct Untold;

#[cfg(test)]
impl Announce for Untold {
    fn began(&self, _batch: &Batch, _gesture: Gesture) {}
    fn readying(&self, _id: &str, _name: &str) {}
    fn settled(&self, _id: &str) {}
}

pub(super) struct Unhandled;

impl MakeReadable for Unhandled {
    fn make_ready<'a>(
        &'a self,
        _path: &'a Path,
        _within: Duration,
        _poll: Duration,
    ) -> ReadyFuture<'a> {
        Box::pin(async {
            Some(Readied::Refused(
                "the file is kept by a service Nessa cannot make it ready from".to_string(),
            ))
        })
    }
}

pub fn readiness() -> Arc<Readiness> {
    Arc::new(Readiness::new(vec![
        #[cfg(target_os = "macos")]
        Arc::new(icloud::ICloud),
        Arc::new(Unhandled),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Mutex;

    #[test]
    fn an_attach_begins_with_the_names_and_the_words_the_panel_reads() {
        let batch = Batch::next();

        assert_eq!(
            serde_json::to_string(&beginning(&batch, Gesture::Picked))
                .expect("a beginning serializes"),
            format!(r#"{{"batch":"{batch}","gesture":"picked"}}"#)
        );
        assert_eq!(
            serde_json::to_string(&beginning(&batch, Gesture::Dropped))
                .expect("a beginning serializes"),
            format!(r#"{{"batch":"{batch}","gesture":"dropped"}}"#)
        );
    }

    struct Staged {
        claims: bool,
        answer: Readied,
        asked: Mutex<Vec<PathBuf>>,
    }

    impl Staged {
        fn new(claims: bool, answer: Readied) -> Arc<Self> {
            Arc::new(Self {
                claims,
                answer,
                asked: Mutex::new(Vec::new()),
            })
        }
    }

    impl MakeReadable for Staged {
        fn make_ready<'a>(
            &'a self,
            path: &'a Path,
            _within: Duration,
            _poll: Duration,
        ) -> ReadyFuture<'a> {
            if !self.claims {
                return Box::pin(async { None });
            }
            self.asked
                .lock()
                .expect("the paths asked about")
                .push(path.to_path_buf());
            let answer = self.answer.clone();
            Box::pin(async move { Some(answer) })
        }
    }

    fn bring(handlers: Vec<Arc<dyn MakeReadable>>) -> Readied {
        tauri::async_runtime::block_on(Readiness::new(handlers).make_ready(
            Path::new("/Users/dev/iCloud/report.pdf"),
            Duration::from_millis(10),
            Duration::from_millis(1),
        ))
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_first_handler_that_claims_a_file_is_the_one_that_runs() {
        let first = Staged::new(true, Readied::Ready);
        let second = Staged::new(true, Readied::Refused("not me".to_string()));

        assert_eq!(bring(vec![first.clone(), second.clone()]), Readied::Ready);
        assert_eq!(first.asked.lock().unwrap().len(), 1);
        assert!(second.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn a_handler_that_does_not_claim_a_file_is_passed_over() {
        let icloud = Staged::new(false, Readied::Refused("not me".to_string()));
        let unhandled = Staged::new(true, Readied::Refused("nothing to be done".to_string()));

        assert_eq!(
            bring(vec![icloud.clone(), unhandled.clone()]),
            Readied::Refused("nothing to be done".to_string())
        );
        assert!(icloud.asked.lock().unwrap().is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn every_outcome_reaches_the_caller_as_itself() {
        for answer in [
            Readied::Ready,
            Readied::StillComing,
            Readied::Refused("because".to_string()),
        ] {
            assert_eq!(bring(vec![Staged::new(true, answer.clone())]), answer);
        }
    }

    #[test]
    fn the_shipped_handlers_always_answer() {
        let answer = tauri::async_runtime::block_on(readiness().make_ready(
            Path::new("/nowhere/at/all.pdf"),
            Duration::from_secs(5),
            Duration::from_millis(1),
        ));

        assert!(matches!(answer, Readied::Refused(_)), "{answer:?}");
    }

    #[test]
    fn the_fallback_refuses_immediately_rather_than_waiting() {
        let started = std::time::Instant::now();

        let answer = tauri::async_runtime::block_on(Unhandled.make_ready(
            Path::new("/Users/dev/Dropbox/report.pdf"),
            Duration::from_secs(45),
            READY_POLL,
        ));

        assert!(matches!(answer, Some(Readied::Refused(_))), "{answer:?}");
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}
