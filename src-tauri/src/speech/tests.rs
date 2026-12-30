use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use flate2::{write::GzEncoder, Compression};
use sha2::{Digest, Sha256};

use super::application::{
    Chunk, Fetching, Hearing, Hears, Listener, Listening, ModelShelf, ModelSource, ModelTold,
    SpeechModel,
};
use super::domain::{HeardWords, ModelFile, NotFetched, NotHeard, SpeechFiles, SpeechModelState};
use super::infrastructure::FolderShelf;

type Between = Box<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Source {
    served: Mutex<Vec<Vec<u8>>>,
    between: Mutex<Option<Between>>,
}

impl ModelSource for Source {
    fn fetch<'a>(&'a self, address: &'a str, chunk: Chunk<'a>) -> Fetching<'a> {
        Box::pin(async move {
            let index: usize = address.parse().unwrap();
            let packed = self.served.lock().unwrap().get(index).cloned();
            let packed = packed.ok_or(NotFetched::Unreachable)?;
            for piece in packed.chunks(packed.len().div_ceil(2)) {
                chunk(piece)?;
                let between = self.between.lock().unwrap().take();
                if let Some(between) = between {
                    between();
                }
            }
            Ok(())
        })
    }
}

#[derive(Default)]
struct Told(Mutex<Vec<SpeechModelState>>);

impl ModelTold for Told {
    fn told(&self, state: SpeechModelState) {
        self.0.lock().unwrap().push(state);
    }
}

fn packed(bytes: &[u8]) -> Vec<u8> {
    let mut packer = GzEncoder::new(Vec::new(), Compression::none());
    packer.write_all(bytes).unwrap();
    packer.finish().unwrap()
}

fn file(name: &'static str, address: usize, bytes: &[u8]) -> ModelFile {
    let digest = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    ModelFile {
        name,
        address: address.to_string(),
        bytes: bytes.len() as u64,
        sha256: Box::leak(digest.into_boxed_str()),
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

impl Bench {
    fn new(served: [&[u8]; 2]) -> Self {
        let mut name = [0u8; 8];
        getrandom::fill(&mut name).unwrap();
        let root =
            std::env::temp_dir().join(format!("nessa-speech-{:x}", u64::from_le_bytes(name)));
        let files = SpeechFiles {
            recognizer: file("recognizer", 0, b"the recognizer"),
            voice: file("voice", 1, b"the voice"),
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
            Arc::new(FolderShelf::new(Some(root.to_owned()), files.clone())),
            source.clone(),
            told.clone(),
        ))
    }

    fn whole() -> Self {
        Self::new([b"the recognizer", b"the voice"])
    }

    fn get(&self) {
        let (_, download) = self.model.begin();
        tauri::async_runtime::block_on(self.model.fetch(download.unwrap()));
    }

    fn folders(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.root)
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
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
    assert_eq!(bench.model.state(), MISSING);
    assert_eq!(bench.model.placed(), None);
    bench.get();
    assert_eq!(bench.model.state(), SpeechModelState::Ready);
    assert_eq!(bench.folders(), [bench.files.folder()]);
    let placed = bench.model.placed().unwrap();
    assert_eq!(std::fs::read(placed.join("voice")).unwrap(), b"the voice");
    assert_eq!(bench.model.begin(), (SpeechModelState::Ready, None));
    let told = bench.told.0.lock().unwrap().clone();
    assert!(matches!(
        told[0],
        SpeechModelState::Getting { received: 0, .. }
    ));
    assert_eq!(told.last(), Some(&SpeechModelState::Ready));
}

#[test]
fn other_bytes_of_the_same_length_are_refused() {
    let bench = Bench::new([b"the recognizer", b"the vOice"]);
    bench.get();
    assert_eq!(bench.model.state(), missing(NotFetched::Damaged));
    assert!(bench.folders().is_empty());
}

#[test]
fn a_file_that_unpacks_to_more_than_its_size_is_refused() {
    let bench = Bench::new([b"the recognizer and a lot more", b"the voice"]);
    bench.get();
    assert_eq!(bench.model.state(), missing(NotFetched::Damaged));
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
    assert_eq!(bench.model.state(), missing(NotFetched::Damaged));
}

#[test]
fn a_failed_download_says_why_and_the_next_one_works() {
    let bench = Bench::whole();
    let voice = bench.source.served.lock().unwrap().pop().unwrap();
    bench.get();
    assert_eq!(bench.model.state(), missing(NotFetched::Unreachable));
    assert!(bench.folders().is_empty());
    bench.source.served.lock().unwrap().push(voice);
    bench.get();
    assert_eq!(bench.model.state(), SpeechModelState::Ready);
}

#[test]
fn a_second_press_joins_the_download_that_is_running() {
    let bench = Bench::whole();
    let (_, first) = bench.model.begin();
    assert!(first.is_some());
    let (state, second) = bench.model.begin();
    assert!(matches!(state, SpeechModelState::Getting { .. }));
    assert_eq!(second, None);
}

#[test]
fn a_cancelled_download_changes_nothing_and_leaves_no_part() {
    let bench = Bench::whole();
    let model = bench.model.clone();
    *bench.source.between.lock().unwrap() = Some(Box::new(move || model.cancel()));
    bench.get();
    assert_eq!(bench.model.state(), MISSING);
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
        bench.model.state(),
        SpeechModelState::Getting { received: 0, .. }
    ));
    let next = next.lock().unwrap().unwrap();
    tauri::async_runtime::block_on(bench.model.fetch(next));
    assert_eq!(bench.model.state(), SpeechModelState::Ready);
}

#[test]
fn parts_and_older_models_are_removed_when_the_app_opens() {
    let bench = Bench::whole();
    bench.get();
    for stray in ["part-0123", "an-older-model"] {
        std::fs::create_dir(bench.root.join(stray)).unwrap();
    }
    let again = Bench::opened(&bench.root, &bench.files, &bench.source, &bench.told);
    assert_eq!(again.state(), SpeechModelState::Ready);
    assert_eq!(bench.folders(), [bench.files.folder()]);
}

#[test]
fn a_model_without_a_place_to_keep_it_is_not_fetched() {
    let bench = Bench::whole();
    let shelf = FolderShelf::new(None, bench.files.clone());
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
    assert_eq!(hearing.open("one".into()), Err(NotHeard::NoModel));
    bench.get();
    hearing.open("one".into()).unwrap();
    assert_eq!(hear(&hearing, "one"), said("go"));
    hearing.open("two".into()).unwrap();
    assert_eq!(hear(&hearing, "one"), Err(NotHeard::NotOpen));
    hearing.stop("one");
    assert_eq!(hear(&hearing, "two"), said("go"));
    assert_eq!(
        tauri::async_runtime::block_on(hearing.finish("two", Vec::new())),
        said("go")
    );
    assert_eq!(hear(&hearing, "two"), Err(NotHeard::NotOpen));
    hearing.open("three".into()).unwrap();
    hearing.page_reloading();
    assert_eq!(hear(&hearing, "three"), Err(NotHeard::NotOpen));
}

#[test]
fn a_model_that_cannot_be_read_is_fetched_again() {
    let bench = Bench::whole();
    bench.get();
    let hearing = Hearing::new(bench.model.clone(), Arc::new(Echo(Err(NotHeard::NoModel))));
    hearing.open("one".into()).unwrap();
    assert_eq!(hear(&hearing, "one"), Err(NotHeard::NoModel));
    assert_eq!(bench.model.state(), MISSING);
    assert!(bench.folders().is_empty());
    bench.get();
    assert_eq!(bench.model.state(), SpeechModelState::Ready);
}
