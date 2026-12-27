use std::path::Path;
use std::time::Duration;

use super::super::files::answered_within;
use super::{MakeReadable, Readied, ReadyFuture};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Current,
    Coming,
    NotOurs,
}

pub trait ICloudService: Send + Sync {
    fn start(&self, path: &Path) -> Result<(), String>;

    fn status(&self, path: &Path) -> Status;
}

pub(super) struct ICloud;

impl MakeReadable for ICloud {
    fn make_ready<'a>(
        &'a self,
        path: &'a Path,
        within: Duration,
        poll: Duration,
    ) -> ReadyFuture<'a> {
        let asked = path.to_path_buf();
        Box::pin(async move {
            match answered_within(within, move || {
                fetch(&asked, &system::ICloudFileManager, within, poll)
            })
            .await
            {
                Ok(answer) => answer,
                Err(_) => Some(Readied::StillComing),
            }
        })
    }
}

pub(super) fn fetch(
    path: &Path,
    icloud: &dyn ICloudService,
    within: Duration,
    poll: Duration,
) -> Option<Readied> {
    match icloud.status(path) {
        Status::Current => return Some(Readied::Ready),
        Status::NotOurs => return None,
        Status::Coming => {}
    }
    if let Err(detail) = icloud.start(path) {
        return Some(Readied::Refused(detail));
    }
    let started = nessa_timer::clock::os::now();
    loop {
        match icloud.status(path) {
            Status::Current => return Some(Readied::Ready),
            Status::NotOurs => {
                return Some(Readied::Refused(
                    "the download stopped being one iCloud knows".to_string(),
                ))
            }
            Status::Coming => {}
        }
        if nessa_timer::clock::os::now().saturating_duration_since(started) >= within {
            return Some(Readied::StillComing);
        }
        nessa_timer::clock::os::sleep(poll);
    }
}

mod system {
    use std::path::Path;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{
        NSFileManager, NSString, NSURLUbiquitousItemDownloadingStatusCurrent,
        NSURLUbiquitousItemDownloadingStatusKey, NSURL,
    };

    use super::{ICloudService, Status};

    pub(super) struct ICloudFileManager;

    fn url_of(path: &Path) -> Option<Retained<NSURL>> {
        Some(NSURL::fileURLWithPath(&NSString::from_str(path.to_str()?)))
    }

    impl ICloudService for ICloudFileManager {
        fn start(&self, path: &Path) -> Result<(), String> {
            let Some(url) = url_of(path) else {
                return Err("the path is not text".to_string());
            };
            NSFileManager::defaultManager()
                .startDownloadingUbiquitousItemAtURL_error(&url)
                .map_err(|error| error.localizedDescription().to_string())
        }

        fn status(&self, path: &Path) -> Status {
            let Some(url) = url_of(path) else {
                return Status::NotOurs;
            };
            let mut found: Option<Retained<AnyObject>> = None;
            // SAFETY: the key is documented to answer with an
            let asked = unsafe {
                url.getResourceValue_forKey_error(
                    &mut found,
                    NSURLUbiquitousItemDownloadingStatusKey,
                )
            };
            if asked.is_err() {
                return Status::NotOurs;
            }
            let Some(found) = found else {
                return Status::NotOurs;
            };
            let Ok(status) = found.downcast::<NSString>() else {
                return Status::NotOurs;
            };
            if unsafe { status.isEqualToString(NSURLUbiquitousItemDownloadingStatusCurrent) } {
                Status::Current
            } else {
                Status::Coming
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::time::Instant;

    struct Staged {
        answers: Mutex<Vec<Status>>,
        last: Status,
        start: Result<(), String>,
        asked: Mutex<Vec<PathBuf>>,
    }

    impl Staged {
        fn answering(answers: &[Status], last: Status) -> Self {
            Self {
                answers: Mutex::new(answers.iter().rev().copied().collect()),
                last,
                start: Ok(()),
                asked: Mutex::new(Vec::new()),
            }
        }
        fn refusing(detail: &str) -> Self {
            Self {
                answers: Mutex::new(Vec::new()),
                last: Status::Coming,
                start: Err(detail.to_string()),
                asked: Mutex::new(Vec::new()),
            }
        }
    }

    impl ICloudService for Staged {
        fn start(&self, path: &Path) -> Result<(), String> {
            self.asked
                .lock()
                .expect("the requests made")
                .push(path.to_path_buf());
            self.start.clone()
        }
        fn status(&self, _path: &Path) -> Status {
            self.answers
                .lock()
                .expect("the answers")
                .pop()
                .unwrap_or(self.last)
        }
    }

    fn wait_for(icloud: &Staged, within: Duration) -> Option<Readied> {
        fetch(
            Path::new("/Users/dev/iCloud/amica-document 2.pdf"),
            icloud,
            within,
            Duration::from_millis(1),
        )
    }

    #[test]
    fn a_download_that_lands_inside_the_deadline_is_ready() {
        let icloud = Staged::answering(&[Status::Coming, Status::Coming], Status::Current);

        assert_eq!(
            wait_for(&icloud, Duration::from_secs(5)),
            Some(Readied::Ready)
        );
        assert_eq!(
            icloud.asked.lock().unwrap().as_slice(),
            [PathBuf::from("/Users/dev/iCloud/amica-document 2.pdf")]
        );
    }

    #[test]
    fn a_file_already_here_is_ready_without_asking_for_anything() {
        let icloud = Staged::answering(&[], Status::Current);

        assert_eq!(
            wait_for(&icloud, Duration::from_secs(5)),
            Some(Readied::Ready)
        );
        assert!(icloud.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn a_download_still_going_at_the_deadline_gives_up_rather_than_waiting() {
        let icloud = Staged::answering(&[], Status::Coming);
        let started = Instant::now();

        assert_eq!(
            wait_for(&icloud, Duration::from_millis(20)),
            Some(Readied::StillComing)
        );
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "waited {:?}, which is not a deadline",
            started.elapsed()
        );
    }

    #[test]
    fn a_service_that_refuses_the_request_is_reported_with_its_own_words() {
        let icloud = Staged::refusing("The operation couldn’t be completed.");

        assert_eq!(
            wait_for(&icloud, Duration::from_secs(5)),
            Some(Readied::Refused(
                "The operation couldn’t be completed.".to_string()
            ))
        );
    }

    #[test]
    fn a_file_icloud_does_not_keep_is_passed_over_without_a_request() {
        let icloud = Staged::answering(&[], Status::NotOurs);

        assert_eq!(wait_for(&icloud, Duration::from_secs(5)), None);
        assert!(icloud.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn a_download_that_stops_being_icloud_s_is_refused_rather_than_waited_out() {
        let icloud = Staged::answering(&[Status::Coming], Status::NotOurs);

        let answer = wait_for(&icloud, Duration::from_secs(30));

        assert!(matches!(answer, Some(Readied::Refused(_))), "{answer:?}");
    }
}
