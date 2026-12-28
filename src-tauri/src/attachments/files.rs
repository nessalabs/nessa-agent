use std::fs::{File, Metadata};
use std::io::{self, Read};
#[cfg(target_os = "macos")]
use std::os::macos::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tauri::async_runtime::channel;

pub const LONGEST_LOOK_WAIT: Duration = Duration::from_secs(5);

pub const LONGEST_READ_WAIT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Regular,
    Directory,
    Other,
}

impl Kind {
    fn of(found: &Metadata) -> Self {
        if found.is_file() {
            Self::Regular
        } else if found.is_dir() {
            Self::Directory
        } else {
            Self::Other
        }
    }

    pub fn described(self) -> &'static str {
        match self {
            Self::Regular => "an ordinary file",
            Self::Directory => "a directory, not a file",
            Self::Other => "not an ordinary file — a pipe, socket, device or broken link",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stored {
    Locally,
    #[cfg(target_os = "macos")]
    Elsewhere,
}

impl Stored {
    fn of(found: &Metadata) -> Self {
        #[cfg(target_os = "macos")]
        {
            const SF_DATALESS: u32 = 0x4000_0000;

            if found.st_flags() & SF_DATALESS != 0 {
                return Self::Elsewhere;
            }
        }
        let _ = found;
        Self::Locally
    }

    pub fn described(self) -> &'static str {
        match self {
            Self::Locally => "on this disk",
            #[cfg(target_os = "macos")]
            Self::Elsewhere => "a placeholder with no contents on this disk",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnDisk {
    pub kind: Kind,
    pub size: u64,
    pub stored: Stored,
}

pub trait ChosenFiles: Send + Sync {
    fn look(&self, path: &Path) -> io::Result<OnDisk>;

    fn entries(&self, path: &Path, remaining: usize) -> io::Result<DirectoryEntries>;

    fn bytes(&self, path: &Path, most: u64) -> io::Result<Vec<u8>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoAnswer {
    pub detail: String,
}

pub async fn answered_within<T: Send + 'static>(
    wait: Duration,
    ask: impl FnOnce() -> T + Send + 'static,
) -> Result<T, NoAnswer> {
    let (answered, mut answer) = channel(1);
    let started = std::thread::Builder::new()
        .name("nessa-attachment".to_string())
        .spawn(move || {
            let _ = answered.try_send(ask());
        });
    if let Err(error) = started {
        return Err(NoAnswer {
            detail: format!("the host could not start a thread to ask the filesystem on: {error}"),
        });
    }

    match nessa_timer::clock::timeout(wait, answer.recv()).await {
        Ok(Some(answered)) => Ok(answered),
        Ok(None) => Err(NoAnswer {
            detail: "the filesystem was asked on a thread that ended without answering".to_string(),
        }),
        Err(_) => Err(NoAnswer {
            detail: format!(
                "nothing came back from the filesystem in {} ms",
                wait.as_millis()
            ),
        }),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DirectoryEntries {
    Within(Vec<PathBuf>),
    TooMany,
}

fn bounded_entries(
    entries: impl IntoIterator<Item = io::Result<PathBuf>>,
    remaining: usize,
) -> io::Result<DirectoryEntries> {
    let mut held = Vec::new();
    for entry in entries {
        let path = entry?;
        if held.len() == remaining {
            return Ok(DirectoryEntries::TooMany);
        }
        held.push(path);
    }
    held.sort();
    Ok(DirectoryEntries::Within(held))
}

struct FilesOnDisk<F>(F);

impl<F, I> ChosenFiles for FilesOnDisk<F>
where
    F: Fn(&Path) -> io::Result<I> + Send + Sync,
    I: Iterator<Item = io::Result<PathBuf>>,
{
    fn look(&self, path: &Path) -> io::Result<OnDisk> {
        let found = std::fs::metadata(path)?;
        Ok(OnDisk {
            kind: Kind::of(&found),
            size: found.len(),
            stored: Stored::of(&found),
        })
    }

    fn entries(&self, path: &Path, remaining: usize) -> io::Result<DirectoryEntries> {
        bounded_entries((self.0)(path)?, remaining)
    }

    fn bytes(&self, path: &Path, most: u64) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        File::open(path)?.take(most).read_to_end(&mut bytes)?;
        Ok(bytes)
    }
}

fn read_directory(path: &Path) -> io::Result<impl Iterator<Item = io::Result<PathBuf>>> {
    Ok(std::fs::read_dir(path)?.map(|entry| entry.map(|entry| entry.path())))
}

pub fn chosen_files() -> Arc<dyn ChosenFiles> {
    Arc::new(FilesOnDisk(read_directory))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    };
    use std::time::Instant;

    #[test]
    fn wide_directory_consumption_stops_at_budget_plus_overflow() {
        let consumed = Cell::new(0);
        let entries = (0..100_000).map(|index| {
            consumed.set(consumed.get() + 1);
            Ok(PathBuf::from(format!("{index:06}")))
        });
        assert_eq!(
            bounded_entries(entries, 17).unwrap(),
            DirectoryEntries::TooMany
        );
        assert_eq!(consumed.get(), 18);
    }

    #[test]
    fn bounded_directory_sorts_exact_limit_and_preserves_read_errors() {
        let entries = [Ok(PathBuf::from("z")), Ok(PathBuf::from("a"))];
        assert_eq!(
            bounded_entries(entries, 2).unwrap(),
            DirectoryEntries::Within(vec![PathBuf::from("a"), PathBuf::from("z")])
        );
        let entries = [Err(io::Error::from(io::ErrorKind::PermissionDenied))];
        assert_eq!(
            bounded_entries(entries, 0).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        assert_eq!(
            bounded_entries([Ok(PathBuf::from("a"))], 0).unwrap(),
            DirectoryEntries::TooMany
        );
    }

    #[test]
    fn disk_directory_iterator_observes_only_budget_plus_one_entries() {
        let directory = tempfile::tempdir().unwrap();
        for index in 0..4096 {
            std::fs::write(directory.path().join(format!("{index:06}")), []).unwrap();
        }
        let consumed = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&consumed);
        let adapter = FilesOnDisk(move |path: &Path| {
            let count = Arc::clone(&count);
            Ok(read_directory(path)?.inspect(move |_| {
                count.fetch_add(1, Ordering::Relaxed);
            }))
        });
        assert_eq!(
            adapter.entries(directory.path(), 31).unwrap(),
            DirectoryEntries::TooMany
        );
        assert_eq!(consumed.load(Ordering::Relaxed), 32);
        consumed.store(0, Ordering::Relaxed);
        let DirectoryEntries::Within(paths) = adapter.entries(directory.path(), 4096).unwrap()
        else {
            panic!("exact limit is admitted");
        };
        assert_eq!(consumed.load(Ordering::Relaxed), 4096);
        assert_eq!(paths.len(), 4096);
        assert!(paths.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn an_answer_inside_the_wait_is_the_answer() {
        let answered =
            tauri::async_runtime::block_on(answered_within(Duration::from_secs(5), || {
                "a paragraph of bytes"
            }));

        assert_eq!(answered, Ok("a paragraph of bytes"));
    }

    #[test]
    fn an_ask_that_never_returns_is_abandoned_at_the_deadline() {
        let (release, blocked) = mpsc::channel::<()>();
        let started = Instant::now();

        let answered =
            tauri::async_runtime::block_on(answered_within(Duration::from_millis(50), move || {
                blocked.recv()
            }));

        let refused = answered.expect_err("nothing came back in time");
        assert!(
            refused.detail.contains("50 ms"),
            "the diagnostic says how long it waited: {refused:?}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "the caller was answered at the deadline, not at the ask's convenience"
        );
        drop(release);
    }

    #[test]
    fn an_abandoned_ask_finishes_on_its_own_and_takes_nothing_with_it() {
        let (release, blocked) = mpsc::channel::<()>();
        let (finished, watch) = mpsc::channel();

        let answered =
            tauri::async_runtime::block_on(answered_within(Duration::from_millis(50), move || {
                let _ = blocked.recv();
                finished
                    .send("the ask ran to its end")
                    .expect("a live watch");
            }));
        assert!(answered.is_err(), "the caller had already been answered");

        release.send(()).expect("the ask is still parked");
        assert_eq!(
            watch
                .recv_timeout(Duration::from_secs(5))
                .expect("the abandoned ask finishes"),
            "the ask ran to its end"
        );
    }

    #[test]
    fn an_ask_runs_on_a_thread_of_its_own_rather_than_a_slot_in_a_pool() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .max_blocking_threads(1)
            .build()
            .expect("a runtime with room for one piece of blocking work");
        let (release, blocked) = mpsc::channel::<()>();

        runtime.block_on(async move {
            let asked_on = answered_within(Duration::from_secs(5), || {
                std::thread::current().name().map(str::to_string)
            })
            .await;
            assert_eq!(asked_on, Ok(Some("nessa-attachment".to_string())));

            let abandoned = answered_within(Duration::from_millis(50), move || blocked.recv());
            assert!(abandoned.await.is_err(), "the ask never returns");

            assert_eq!(
                answered_within(Duration::from_millis(500), || "answered anyway").await,
                Ok("answered anyway"),
                "the abandoned ask was holding the only slot the next one could have had"
            );
        });

        drop(release);
    }

    #[test]
    fn an_ask_that_panics_is_reported_rather_than_left_pending() {
        let answered = tauri::async_runtime::block_on(answered_within(
            Duration::from_secs(5),
            || -> &'static str { panic!("the filesystem call blew up") },
        ));

        let refused = answered.expect_err("a thread that ended has no answer");
        assert!(
            refused.detail.contains("ended without answering"),
            "{refused:?}"
        );
    }

    #[test]
    fn the_ways_to_get_no_answer_read_differently() {
        let stalled =
            tauri::async_runtime::block_on(answered_within(Duration::from_millis(10), || {
                std::thread::sleep(Duration::from_secs(30))
            }))
            .expect_err("nothing came back");
        let ended =
            tauri::async_runtime::block_on(answered_within(Duration::from_secs(5), || -> bool {
                panic!("gone")
            }))
            .expect_err("the thread ended");

        assert_ne!(stalled.detail, ended.detail);
    }

    #[test]
    fn each_kind_describes_itself_differently() {
        let described = [Kind::Regular, Kind::Directory, Kind::Other].map(Kind::described);
        let mut sorted = described.to_vec();
        sorted.sort();
        sorted.dedup();

        assert_eq!(sorted.len(), described.len(), "{described:?}");
        assert!(described[1].contains("directory"), "{described:?}");
    }
}
