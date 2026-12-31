use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use flate2::{write::GzEncoder, Compression};
use sha2::{Digest, Sha256};

use nessa_https_archives::application::{ArchiveSource, SourceFailure, StagedArchive};

use super::application::{
    Hearing, Hears, Listener, Listening, ModelShelf, ModelTold, SpeechModel, ToldModel,
};
use super::domain::{HeardWords, ModelFile, NotFetched, NotHeard, SpeechFiles, SpeechModelState};
use super::infrastructure::FolderShelf;

type Between = Box<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Source {
    served: Mutex<Vec<Vec<u8>>>,
    between: Mutex<Option<Between>>,
}

impl ArchiveSource for Source {
    fn download(&self, url: &str, _: u64, staged: &mut StagedArchive) -> Result<(), SourceFailure> {
        let index: usize = url.parse().unwrap();
        let packed = self.served.lock().unwrap().get(index).cloned();
        let packed = packed.ok_or(SourceFailure::Refused(404))?;
        let mut written = 0;
        for piece in packed.chunks(packed.len().div_ceil(2)) {
            staged.file_mut().write_all(piece).unwrap();
            written += piece.len() as u64;
            staged.stored(written)?;
            let between = self.between.lock().unwrap().take();
            if let Some(between) = between {
                between();
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Told(Mutex<Vec<ToldModel>>);

impl ModelTold for Told {
    fn told(&self, told: ToldModel) {
        self.0.lock().unwrap().push(told);
    }
}

fn packed(bytes: &[u8]) -> Vec<u8> {
    let mut packer = GzEncoder::new(Vec::new(), Compression::none());
    packer.write_all(bytes).unwrap();
    packer.finish().unwrap()
}

fn file(name: &'static str, address: usize, pinned: &[u8], bytes: u64) -> ModelFile {
    let packed = packed(pinned);
    let digest = Sha256::digest(&packed)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    ModelFile {
        name,
        address: address.to_string(),
        packed_bytes: packed.len() as u64,
        sha256: Box::leak(digest.into_boxed_str()),
        bytes,
    }
}

struct Bench {
    root: PathBuf,
    files: SpeechFiles,
    source: Arc<Source>,
    told: Arc<Told>,
    model: Arc<SpeechModel>,
}

const MISSING: SpeechModelState = SpeechModelState::Missing { problem: None };

fn missing(problem: NotFetched) -> SpeechModelState {
    SpeechModelState::Missing {
        problem: Some(problem),
    }
}

fn shelf(root: Option<PathBuf>, files: &SpeechFiles, source: &Arc<Source>) -> FolderShelf {
    let source = source.clone();
    FolderShelf::new(root, files.clone(), Box::new(move || Ok(source.clone())))
}

impl Bench {
    fn new(served: [&[u8]; 2]) -> Self {
        let pinned = [b"the recognizer".as_slice(), b"the voice"];
        Self::pinning(pinned, served)
    }

    fn pinning(pinned: [&[u8]; 2], served: [&[u8]; 2]) -> Self {
        let mut name = [0u8; 8];
        getrandom::fill(&mut name).unwrap();
        let root =
            std::env::temp_dir().join(format!("nessa-speech-{:x}", u64::from_le_bytes(name)));
        let files = SpeechFiles {
            recognizer: file("recognizer", 0, pinned[0], 14),
            voice: file("voice", 1, pinned[1], 9),
        };
        let source = Arc::new(Source {
            served: Mutex::new(served.iter().map(|bytes| packed(bytes)).collect()),
            between: Mutex::default(),
        });
        let told = Arc::new(Told::default());
        let model = Self::opened(&root, &files, &source, &told);
        Self {
            root,
            files,
            source,
            told,
            model,
        }
    }

    fn opened(
        root: &std::path::Path,
        files: &SpeechFiles,
        source: &Arc<Source>,
        told: &Arc<Told>,
    ) -> Arc<SpeechModel> {
        Arc::new(SpeechModel::new(
            files.clone(),
            Arc::new(shelf(Some(root.to_owned()), files, source)),
            told.clone(),
        ))
    }

    fn whole() -> Self {
        Self::new([b"the recognizer", b"the voice"])
    }

    fn get(&self) {
        let (_, download) = self.model.begin();
        self.model.fetch(download.unwrap());
    }

    fn folders(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.root)
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name != ".placing")
            .collect();
        names.sort();
        names
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn both_files_are_placed_once_their_digests_match() {
    let bench = Bench::whole();
    assert_eq!(bench.model.told().state, MISSING);
    assert_eq!(bench.model.placed(), None);
    bench.get();
    assert_eq!(bench.model.told().state, SpeechModelState::Ready);
    assert_eq!(bench.folders(), [bench.files.folder()]);
    let placed = bench.model.placed().unwrap();
    assert_eq!(std::fs::read(placed.join("voice")).unwrap(), b"the voice");
    assert_eq!(bench.model.begin(), (bench.model.told(), None));
    let told = bench.told.0.lock().unwrap().clone();
    assert!(matches!(
        told[0].state,
        SpeechModelState::Getting { received: 0, .. }
    ));
    assert_eq!(told.last(), Some(&bench.model.told()));
    assert!(told.iter().is_sorted_by(|one, next| one.order < next.order));
}

#[test]
fn other_bytes_of_the_same_length_are_refused() {
    let bench = Bench::new([b"the recognizer", b"the vOice"]);
    bench.get();
    assert_eq!(bench.model.told().state, missing(NotFetched::Damaged));
    assert!(bench.folders().is_empty());
}

#[test]
fn a_file_that_unpacks_to_more_than_its_size_is_refused() {
    let longer: [&[u8]; 2] = [b"the recognizer and a lot more", b"the voice"];
    let bench = Bench::pinning(longer, longer);
    bench.get();
    assert_eq!(bench.model.told().state, missing(NotFetched::Damaged));
    assert!(bench.folders().is_empty());
}

#[test]
fn a_file_that_stops_short_is_refused() {
    let bench = Bench::whole();
    let mut served = bench.source.served.lock().unwrap();
    let short = served[1].len() - 9;
    served[1].truncate(short);
    drop(served);
    bench.get();
    assert_eq!(bench.model.told().state, missing(NotFetched::Damaged));
}

#[test]
fn a_failed_download_says_why_and_the_next_one_works() {
    let bench = Bench::whole();
    let voice = bench.source.served.lock().unwrap().pop().unwrap();
    bench.get();
    assert_eq!(bench.model.told().state, missing(NotFetched::Unreachable));
    assert!(bench.folders().is_empty());
    bench.source.served.lock().unwrap().push(voice);
    bench.get();
    assert_eq!(bench.model.told().state, SpeechModelState::Ready);
}

#[test]
fn a_second_press_joins_the_download_that_is_running() {
    let bench = Bench::whole();
    let (_, first) = bench.model.begin();
    assert!(first.is_some());
    let (told, second) = bench.model.begin();
    assert!(matches!(told.state, SpeechModelState::Getting { .. }));
    assert_eq!(second, None);
}

#[test]
fn a_cancelled_download_changes_nothing_and_leaves_no_part() {
    let bench = Bench::whole();
    let model = bench.model.clone();
    *bench.source.between.lock().unwrap() = Some(Box::new(move || model.cancel()));
    bench.get();
    assert_eq!(bench.model.told().state, MISSING);
    assert!(bench.folders().is_empty());
}

#[test]
fn a_cancelled_download_cannot_end_the_one_after_it() {
    let bench = Bench::whole();
    let model = bench.model.clone();
    let next = Arc::new(Mutex::new(None));
    let kept = next.clone();
    *bench.source.between.lock().unwrap() = Some(Box::new(move || {
        model.cancel();
        *kept.lock().unwrap() = model.begin().1;
    }));
    bench.get();
    assert!(matches!(
        bench.model.told().state,
        SpeechModelState::Getting { received: 0, .. }
    ));
    let next = next.lock().unwrap().unwrap();
    bench.model.fetch(next);
    assert_eq!(bench.model.told().state, SpeechModelState::Ready);
}

#[test]
fn parts_and_older_models_are_removed_when_the_app_opens() {
    let bench = Bench::whole();
    bench.get();
    for stray in ["part-0123", "an-older-model"] {
        std::fs::create_dir(bench.root.join(stray)).unwrap();
    }
    let long_ago = nessa_timer::clock::wall_now() - std::time::Duration::from_secs(2 * 60 * 60);
    std::fs::File::open(bench.root.join("part-0123"))
        .unwrap()
        .set_modified(long_ago)
        .unwrap();
    std::fs::create_dir(bench.root.join("part-9876")).unwrap();
    let again = Bench::opened(&bench.root, &bench.files, &bench.source, &bench.told);
    assert_eq!(again.told().state, SpeechModelState::Ready);
    let mut left = [bench.files.folder(), "part-9876".to_owned()];
    left.sort();
    let mut folders = bench.folders();
    folders.sort();
    assert_eq!(folders, left);
}

#[test]
fn a_model_the_other_app_placed_is_ready_without_another_download() {
    let bench = Bench::whole();
    let other = Bench::opened(&bench.root, &bench.files, &bench.source, &bench.told);
    assert_eq!(
        other.told().state,
        SpeechModelState::Missing { problem: None }
    );
    bench.get();
    let (told, download) = other.begin();
    assert_eq!(told.state, SpeechModelState::Ready);
    assert_eq!(download, None);
}

#[test]
fn two_apps_that_fetch_at_once_keep_the_model_the_first_one_placed() {
    let bench = Bench::whole();
    let other = Bench::opened(&bench.root, &bench.files, &bench.source, &bench.told);
    let mark = bench.root.join(bench.files.folder()).join("mark");
    let model = bench.model.clone();
    let placed = mark.clone();
    *bench.source.between.lock().unwrap() = Some(Box::new(move || {
        let (_, download) = model.begin();
        model.fetch(download.unwrap());
        std::fs::write(&placed, "first").unwrap();
    }));
    let (_, download) = other.begin();
    other.fetch(download.unwrap());
    assert_eq!(bench.model.told().state, SpeechModelState::Ready);
    assert_eq!(other.told().state, SpeechModelState::Ready);
    assert!(mark.exists());
    assert_eq!(bench.folders(), [bench.files.folder()]);
}

#[test]
fn a_model_is_not_placed_while_the_other_app_places_one() {
    let bench = Bench::whole();
    std::fs::create_dir_all(&bench.root).unwrap();
    let turn = std::fs::File::create(bench.root.join(".placing")).unwrap();
    turn.lock().unwrap();
    let placed = bench.root.join(bench.files.folder());
    let model = bench.model.clone();
    let (_, download) = model.begin();
    let fetching = std::thread::spawn(move || model.fetch(download.unwrap()));
    let full = |folder: &std::path::Path| {
        [("recognizer", 14), ("voice", 9)]
            .iter()
            .all(|(name, bytes)| {
                std::fs::metadata(folder.join(name)).is_ok_and(|found| found.len() == *bytes)
            })
    };
    while !bench
        .folders()
        .iter()
        .any(|part| full(&bench.root.join(part)))
    {
        std::thread::yield_now();
    }
    assert!(!placed.exists());
    std::fs::create_dir(&placed).unwrap();
    std::fs::write(placed.join("recognizer"), [0; 14]).unwrap();
    std::fs::write(placed.join("voice"), [0; 9]).unwrap();
    drop(turn);
    fetching.join().unwrap();
    assert_eq!(bench.model.told().state, SpeechModelState::Ready);
    assert_eq!(std::fs::read(placed.join("voice")).unwrap(), [0; 9]);
}

#[test]
fn a_model_without_a_place_to_keep_it_is_not_fetched() {
    let bench = Bench::whole();
    let shelf = shelf(None, &bench.files, &bench.source);
    assert_eq!(shelf.placed(), None);
    assert_eq!(shelf.begin().err(), Some(NotFetched::NotWritten));
}

struct Echo(Result<HeardWords, NotHeard>);

impl Listening for Echo {
    fn hear(&self, _: Vec<f32>) -> Hears {
        let answer = self.0.clone();
        Box::pin(async move { answer })
    }

    fn finish(&self, samples: Vec<f32>) -> Hears {
        self.hear(samples)
    }
}

impl Listener for Echo {
    fn listen(&self, _: PathBuf) -> Result<Arc<dyn Listening>, NotHeard> {
        Ok(Arc::new(Echo(self.0.clone())))
    }
}

fn said(words: &str) -> Result<HeardWords, NotHeard> {
    Ok(HeardWords {
        settled: words.into(),
        open: String::new(),
    })
}

fn hear(hearing: &Hearing, token: &str) -> Result<HeardWords, NotHeard> {
    tauri::async_runtime::block_on(hearing.hear(token, Vec::new()))
}

#[test]
fn only_the_attempt_that_is_open_is_heard() {
    let bench = Bench::whole();
    let hearing = Hearing::new(bench.model.clone(), Arc::new(Echo(said("go"))));
    assert_eq!(hearing.open("ask", "one".into()), Err(NotHeard::NoModel));
    bench.get();
    hearing.open("ask", "one".into()).unwrap();
    assert_eq!(hear(&hearing, "one"), said("go"));
    hearing.open("ask", "two".into()).unwrap();
    assert_eq!(hear(&hearing, "one"), Err(NotHeard::NotOpen));
    hearing.stop("one");
    assert_eq!(hear(&hearing, "two"), said("go"));
    assert_eq!(
        tauri::async_runtime::block_on(hearing.finish("two", Vec::new())),
        said("go")
    );
    assert_eq!(hear(&hearing, "two"), Err(NotHeard::NotOpen));
    hearing.open("ask", "three".into()).unwrap();
    hearing.page_reloading("main");
    assert_eq!(hear(&hearing, "three"), said("go"));
    hearing.page_reloading("ask");
    assert_eq!(hear(&hearing, "three"), Err(NotHeard::NotOpen));
}

#[test]
fn a_window_that_starts_to_listen_leaves_the_other_its_last_words() {
    let bench = Bench::whole();
    bench.get();
    let hearing = Hearing::new(bench.model.clone(), Arc::new(Echo(said("go"))));
    assert_eq!(hearing.open("main", "reply".into()), Ok(vec![]));
    assert_eq!(hearing.open("ask", "held".into()), Ok(vec!["main".into()]));
    let last = tauri::async_runtime::block_on(hearing.finish("reply", Vec::new()));
    assert_eq!(last, said("go"));
    assert_eq!(hear(&hearing, "held"), said("go"));
    assert_eq!(hearing.open("ask", "again".into()), Ok(vec![]));
}

#[test]
fn a_model_that_cannot_be_read_is_fetched_again() {
    let bench = Bench::whole();
    bench.get();
    let hearing = Hearing::new(bench.model.clone(), Arc::new(Echo(Err(NotHeard::NoModel))));
    hearing.open("ask", "one".into()).unwrap();
    assert_eq!(hear(&hearing, "one"), Err(NotHeard::NoModel));
    assert_eq!(bench.model.told().state, MISSING);
    assert!(bench.folders().is_empty());
    bench.get();
    assert_eq!(bench.model.told().state, SpeechModelState::Ready);
}
