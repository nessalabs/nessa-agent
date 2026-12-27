use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use flate2::read::GzDecoder;
use nessa_https_archives::application::{
    download_pinned, ArchiveSource, Pin, PinnedFailure, StagedArchive,
};
use nessa_local_storage::create_directory;
use nessa_simulators::application::{Cancel, NotInstalled};
use tar::Archive;

pub const SERVE_SIM_VERSION: &str = "0.1.50";
const INSTALLING: &str = "installing";

struct Package {
    inside: &'static str,
    name: &'static str,
    version: &'static str,
    bytes: u64,
    sha256: &'static str,
}

const PACKAGES: [Package; 2] = [
    Package {
        inside: "",
        name: "serve-sim",
        version: SERVE_SIM_VERSION,
        bytes: 2_583_940,
        sha256: "a87a73d9435fd2dd7a245779bba6842491d6b03f0390ae3ce3180c368fe6f7f0",
    },
    Package {
        inside: "node_modules/ws",
        name: "ws",
        version: "8.21.3",
        bytes: 35_016,
        sha256: "df3454ef205791ce50b5b9241762dcf9bfe1aa9f7f01d3057229be7dac0c2dc3",
    },
];

pub type MakeArchives = Arc<dyn Fn() -> Option<Box<dyn ArchiveSource>> + Send + Sync>;

pub struct ServeSim {
    pub folder: PathBuf,
    pub archives: MakeArchives,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Stage {
    #[default]
    Getting,
    Cancelled,
    Placed,
}

#[derive(Default)]
struct Getting(Mutex<Stage>);

impl Getting {
    fn stage(&self) -> MutexGuard<'_, Stage> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn cancel(&self) -> Stage {
        let mut stage = self.stage();
        if *stage == Stage::Getting {
            *stage = Stage::Cancelled;
        }
        *stage
    }
}

impl Package {
    fn url(&self) -> String {
        let (name, version) = (self.name, self.version);
        format!("https://registry.npmjs.org/{name}/-/{name}-{version}.tgz")
    }
}

fn why(failure: PinnedFailure) -> String {
    match failure {
        PinnedFailure::Source(failure) => failure.to_string(),
        PinnedFailure::Storage(error) => error.to_string(),
        PinnedFailure::Unverified => {
            "what was downloaded is not the serve-sim this Nessa was built with".to_owned()
        }
    }
}

fn get(archives: &dyn ArchiveSource, package: &Package, into: &Path) -> Result<(), String> {
    let pin = Pin {
        url: &package.url(),
        bytes: package.bytes,
        sha256: package.sha256,
    };
    let words = |error: std::io::Error| error.to_string();
    let staged = tempfile::NamedTempFile::new_in(into).map_err(words)?;
    let file = staged.reopen().map_err(words)?;
    let mut staged = StagedArchive::new(file, staged.path().to_owned());
    download_pinned(archives, pin, &mut staged).map_err(why)?;
    Archive::new(GzDecoder::new(staged.file_mut()))
        .unpack(into)
        .map_err(words)
}

fn put(
    at: &Path,
    archives: &dyn ArchiveSource,
    packages: &[Package],
    getting: &Getting,
) -> Result<(), NotInstalled> {
    let failed = |error: std::io::Error| NotInstalled::Failed(error.to_string());
    let folder = at
        .parent()
        .ok_or_else(|| NotInstalled::Failed("serve-sim has no folder to be in".to_owned()))?;
    let all = folder.join(INSTALLING);
    let work = {
        let stage = getting.stage();
        if *stage == Stage::Cancelled {
            return Err(NotInstalled::Cancelled);
        }
        if all.exists() {
            fs::remove_dir_all(&all).map_err(failed)?;
        }
        create_directory(&all).map_err(failed)?;
        tempfile::tempdir_in(&all).map_err(failed)?
    };
    let whole = work.path().join("whole");
    for package in packages {
        if *getting.stage() == Stage::Cancelled {
            return Err(NotInstalled::Cancelled);
        }
        let unpacked = tempfile::tempdir_in(work.path()).map_err(failed)?;
        get(archives, package, unpacked.path()).map_err(NotInstalled::Failed)?;
        let to = whole.join(package.inside);
        fs::create_dir_all(to.parent().unwrap_or(&whole)).map_err(failed)?;
        fs::rename(unpacked.path().join("package"), &to).map_err(failed)?;
    }
    let mut stage = getting.stage();
    if *stage == Stage::Cancelled {
        return Err(NotInstalled::Cancelled);
    }
    if at.exists() {
        fs::rename(at, work.path().join("before")).map_err(failed)?;
    }
    fs::rename(&whole, at).map_err(failed)?;
    *stage = Stage::Placed;
    Ok(())
}

impl ServeSim {
    pub(crate) fn at(&self) -> PathBuf {
        self.folder.join(format!("serve-sim-{SERVE_SIM_VERSION}"))
    }

    pub(crate) async fn install(&self, mut cancel: Cancel) -> Result<(), NotInstalled> {
        let (at, archives) = (self.at(), self.archives.clone());
        let getting = Arc::new(Getting::default());
        let shared = getting.clone();
        let mut done = tokio::task::spawn_blocking(move || {
            let archives = archives().ok_or_else(|| {
                NotInstalled::Failed("Nessa could not start a secure connection".to_owned())
            })?;
            put(&at, archives.as_ref(), &PACKAGES, &shared)
        });
        let done = tokio::select! {
            done = &mut done => done,
            () = cancel.asked() => match getting.cancel() {
                Stage::Placed => done.await,
                Stage::Getting | Stage::Cancelled => return Err(NotInstalled::Cancelled),
            },
        };
        done.map_err(|error| NotInstalled::Failed(error.to_string()))?
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, io::Write};

    use flate2::{write::GzEncoder, Compression};
    use nessa_https_archives::application::SourceFailure;
    use sha2::{Digest, Sha256};

    use super::*;

    const SERVED: [&str; 2] = [
        "https://registry.npmjs.org/main/-/main-1.tgz",
        "https://registry.npmjs.org/ws/-/ws-1.tgz",
    ];

    struct Serves(HashMap<String, Vec<u8>>);

    impl ArchiveSource for Serves {
        fn download(
            &self,
            url: &str,
            _: u64,
            staged: &mut StagedArchive,
        ) -> Result<(), SourceFailure> {
            let bytes = self.0.get(url);
            let bytes = bytes.ok_or_else(|| SourceFailure::Unreachable("no network".to_owned()))?;
            staged.file_mut().write_all(bytes).unwrap();
            Ok(())
        }
    }

    fn package(file: &str, text: &str) -> Vec<u8> {
        let mut all = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        let path = format!("package/{file}");
        all.append_data(&mut header, path, text.as_bytes()).unwrap();
        all.into_inner().unwrap().finish().unwrap()
    }

    fn sha256(bytes: &[u8]) -> &'static str {
        let hash = Sha256::digest(bytes);
        let words: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
        words.leak()
    }

    fn names(folder: &Path) -> Vec<String> {
        fs::read_dir(folder)
            .unwrap()
            .map(|each| each.unwrap().file_name().into_string().unwrap())
            .collect()
    }

    #[test]
    fn spec_simsetup_006_it_is_put_in_place_whole_or_not_at_all() {
        let (main, ws) = (
            package("dist/middleware.js", "main"),
            package("index.js", "ws"),
        );
        let (main_hash, ws_hash) = (sha256(&main), sha256(&ws));
        let cut = ws[..ws.len() / 2].to_vec();
        let served = |ws: Option<&Vec<u8>>| {
            let mut all = HashMap::from([(SERVED[0].to_owned(), main.clone())]);
            all.extend(ws.map(|ws| (SERVED[1].to_owned(), ws.clone())));
            Serves(all)
        };
        for (ws_served, hash, is_cancelled, works) in [
            (Some(&ws), ws_hash, false, true),
            (Some(&ws), main_hash, false, false),
            (Some(&cut), ws_hash, false, false),
            (None, ws_hash, false, false),
            (Some(&ws), ws_hash, true, false),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let at = folder.path().join("simulators").join("serve-sim");
            let left_by_a_crash = at.parent().unwrap().join(INSTALLING).join("half");
            fs::create_dir_all(&left_by_a_crash).unwrap();
            let package = |inside, name, bytes: &Vec<u8>, sha256| Package {
                inside,
                name,
                version: "1",
                bytes: bytes.len() as u64,
                sha256,
            };
            let packages = [
                package("", "main", &main, main_hash),
                package("node_modules/ws", "ws", &ws, hash),
            ];
            let getting = Getting::default();
            if is_cancelled {
                assert_eq!(getting.cancel(), Stage::Cancelled);
            }
            let done = put(&at, &served(ws_served), &packages, &getting);
            assert_eq!(done.is_ok(), works, "{done:?}");
            assert_eq!(done == Err(NotInstalled::Cancelled), is_cancelled);
            let left = names(&at.parent().unwrap().join(INSTALLING));
            assert_eq!(left.is_empty(), !is_cancelled, "{left:?}");
            assert_eq!(at.exists(), works);
            if works {
                assert_eq!(getting.cancel(), Stage::Placed);
                assert_eq!(fs::read(at.join("dist/middleware.js")).unwrap(), b"main");
                assert_eq!(
                    fs::read(at.join("node_modules/ws/index.js")).unwrap(),
                    b"ws"
                );
            }
        }
    }
}
