use std::{
    any::Any,
    ffi::OsStr,
    fs,
    io::{self, Write},
    panic,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use same_file::Handle;
use tracing_subscriber::{
    filter::filter_fn,
    fmt::{
        format::Writer,
        time::{FormatTime, SystemTime},
        MakeWriter,
    },
    layer::SubscriberExt,
    util::SubscriberInitExt,
    Layer,
};

const LIMIT: u64 = 1024 * 1024;
const FILE_NAME: &str = "host.log";
const MAX_PENDING: usize = 256;

static STARTED: OnceLock<Instant> = OnceLock::new();
static WINDOW_AT: Mutex<Option<Duration>> = Mutex::new(None);
static GATEWAY_AT: Mutex<Option<Duration>> = Mutex::new(None);
static ACTIVE: OnceLock<LogWriter> = OnceLock::new();

const LAUNCH_KEPT: usize = 32;
pub const LAUNCH_TO_GATEWAY_READY_FILE: &str = "launch-to-gateway-ready-ms";

pub trait LaunchTimingStore: Send + Sync {
    fn record(&self, elapsed_ms: u64);
}

pub struct FileLaunchTimings {
    path: PathBuf,
    gate: Mutex<()>,
}

impl FileLaunchTimings {
    pub fn at(path: PathBuf) -> Self {
        Self {
            path,
            gate: Mutex::new(()),
        }
    }
}

impl LaunchTimingStore for FileLaunchTimings {
    fn record(&self, elapsed_ms: u64) {
        let _held = lock(&self.gate);
        if let Err(error) = append_launch_sample(&self.path, elapsed_ms) {
            tracing::warn!(
                target: "nessa.timing",
                %error,
                "could not record launch to gateway ready"
            );
        }
    }
}

pub struct UnavailableLaunchTimings;

impl LaunchTimingStore for UnavailableLaunchTimings {
    fn record(&self, _elapsed_ms: u64) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SigningFacts {
    pub app_bundle: bool,
    pub app_translocated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartupDurations {
    pub since_process_start: Duration,
    pub since_other: Option<Duration>,
}

pub fn absolute_home(value: Option<&OsStr>) -> Option<PathBuf> {
    let path = PathBuf::from(value?);
    path.is_absolute().then_some(path)
}

pub fn signing_facts(executable: &Path) -> SigningFacts {
    let text = executable.to_string_lossy();
    SigningFacts {
        app_bundle: text.contains(".app/Contents/MacOS/")
            || text.contains(".app\\Contents\\MacOS\\"),
        app_translocated: crate::launch_location::is_app_translocated(executable),
    }
}

pub fn startup_durations(since_start: Duration, other_at: Option<Duration>) -> StartupDurations {
    StartupDurations {
        since_process_start: since_start,
        since_other: other_at.map(|other| since_start.saturating_sub(other)),
    }
}

pub fn install(directory: Option<&Path>, app: &'static str) {
    let _ = STARTED.set(nessa_timer::clock::os::now());
    let writer = LogWriter::new();
    let open_error = directory.and_then(|directory| writer.open(directory).err());
    let installed = tracing_subscriber::registry()
        .with(nessa_layer(writer.clone(), app))
        .try_init()
        .is_ok();
    let _ = ACTIVE.set(writer);
    if !installed {
        let _ = writeln!(
            io::stderr(),
            "[nessa] startup log subscriber was already installed"
        );
    }
    record_panics();
    if let Some(error) = open_error {
        tracing::warn!(
            target: "nessa.launch",
            %error,
            "could not open the startup log"
        );
    }
}

fn record_panics() {
    let shown = panic::take_hook();
    panic::set_hook(Box::new(move |panicked| {
        shown(panicked);
        let thread = std::thread::current();
        tracing::error!(
            target: "nessa.crash",
            thread = thread.name().unwrap_or("unnamed"),
            at = %panicked
                .location()
                .map_or_else(|| "unknown".to_owned(), ToString::to_string),
            words = words_in_the_program(panicked.payload()),
            "panicked"
        );
    }));
}

fn words_in_the_program(payload: &(dyn Any + Send)) -> &'static str {
    payload
        .downcast_ref::<&'static str>()
        .copied()
        .unwrap_or("not kept, they may hold what was being worked on")
}

pub fn open(directory: &Path) -> io::Result<PathBuf> {
    match ACTIVE.get() {
        Some(writer) => writer.open(directory),
        None => Err(io::Error::other("startup log is not installed")),
    }
}

pub fn current_path() -> Option<PathBuf> {
    ACTIVE.get().and_then(|writer| writer.path())
}

pub fn flush() {
    if let Some(writer) = ACTIVE.get() {
        writer.flush_file();
    }
}

pub fn since_process_start_ms() -> u64 {
    milliseconds(elapsed())
}

pub fn info(message: impl std::fmt::Display) {
    tracing::info!(target: "nessa", "{message}");
}

pub fn warn(message: impl std::fmt::Display) {
    tracing::warn!(target: "nessa", "{message}");
}

pub fn error(message: impl std::fmt::Display) {
    tracing::error!(target: "nessa", "{message}");
}

pub fn window_shown(label: &str) {
    let since_start = elapsed();
    let first = {
        let mut slot = lock(&WINDOW_AT);
        let first = slot.is_none();
        if first {
            *slot = Some(since_start);
        }
        first
    };
    let since_gateway = startup_durations(since_start, *lock(&GATEWAY_AT));
    tracing::info!(
        target: "nessa.window",
        label = %label,
        first,
        since_process_start_ms = milliseconds(since_start),
        "window shown"
    );
    if !first {
        return;
    }
    match since_gateway.since_other {
        Some(delta) => tracing::info!(
            target: "nessa.timing",
            mark = "window_shown",
            label = %label,
            since_process_start_ms = milliseconds(since_start),
            since_gateway_ready_ms = milliseconds(delta),
            "startup timing"
        ),
        None => tracing::info!(
            target: "nessa.timing",
            mark = "window_shown",
            label = %label,
            since_process_start_ms = milliseconds(since_start),
            "startup timing"
        ),
    }
}

pub fn gateway_ready(timings: Arc<dyn LaunchTimingStore>) {
    let since_start = elapsed();
    let first = {
        let mut slot = lock(&GATEWAY_AT);
        let first = slot.is_none();
        if first {
            *slot = Some(since_start);
        }
        first
    };
    tracing::info!(target: "nessa.launch", "gateway startup succeeded");
    if !first {
        return;
    }
    let timing = startup_durations(since_start, *lock(&WINDOW_AT));
    match timing.since_other {
        Some(delta) => tracing::info!(
            target: "nessa.timing",
            mark = "gateway_ready",
            since_process_start_ms = milliseconds(timing.since_process_start),
            since_window_shown_ms = milliseconds(delta),
            "startup timing"
        ),
        None => tracing::info!(
            target: "nessa.timing",
            mark = "gateway_ready",
            since_process_start_ms = milliseconds(timing.since_process_start),
            since_window_shown_ms = "not_shown",
            "startup timing"
        ),
    }
    let elapsed_ms = milliseconds(timing.since_process_start);
    let write = move || timings.record(elapsed_ms);
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => {
            handle.spawn_blocking(write);
        }
        Err(_) => write(),
    }
}

fn append_launch_sample(path: &Path, ms: u64) -> io::Result<()> {
    if path
        .symlink_metadata()
        .is_ok_and(|meta| meta.file_type().is_symlink())
    {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "timing file is a symlink",
        ));
    }
    let existing = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let mut values: Vec<u64> = existing
        .lines()
        .filter_map(|line| line.trim().parse().ok())
        .collect();
    let skip = values.len().saturating_sub(LAUNCH_KEPT - 1);
    values = values.into_iter().skip(skip).collect();
    values.push(ms);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("launch");
    let ticket = nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let temporary = path.with_file_name(format!(".{name}.{ticket}.{}.tmp", std::process::id()));
    {
        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&temporary)?;
        set_private_file(&file)?;
        for value in &values {
            writeln!(file, "{value}")?;
        }
        file.sync_all()?;
    }
    fs::rename(&temporary, path)?;
    Ok(())
}

#[cfg(unix)]
fn set_private_file(file: &fs::File) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn set_private_file(_file: &fs::File) -> io::Result<()> {
    Ok(())
}

fn nessa_target(target: &str) -> bool {
    target == "nessa" || target.starts_with("nessa.")
}

struct TimeAndApp(&'static str);

impl FormatTime for TimeAndApp {
    fn format_time(&self, line: &mut Writer<'_>) -> std::fmt::Result {
        SystemTime.format_time(line)?;
        write!(line, " [{}]", self.0)
    }
}

fn nessa_layer<S>(writer: LogWriter, app: &'static str) -> impl Layer<S> + Send + Sync
where
    S: tracing::Subscriber + for<'span> tracing_subscriber::registry::LookupSpan<'span>,
{
    tracing_subscriber::fmt::layer()
        .with_timer(TimeAndApp(app))
        .with_ansi(false)
        .with_target(true)
        .with_thread_ids(false)
        .with_thread_names(false)
        .with_file(false)
        .with_line_number(false)
        .with_writer(writer)
        .with_filter(filter_fn(|meta| {
            nessa_target(meta.target()) && *meta.level() <= tracing::Level::INFO
        }))
}

fn elapsed() -> Duration {
    STARTED
        .get()
        .map(|started| nessa_timer::clock::os::now().saturating_duration_since(*started))
        .unwrap_or_default()
}

fn milliseconds(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Clone)]
struct LogWriter {
    state: Arc<Mutex<WriterState>>,
}

struct WriterState {
    file: Option<Handle>,
    pending: Vec<Vec<u8>>,
    dropped: usize,
    path: Option<PathBuf>,
}

impl WriterState {
    fn follow_the_name(&mut self) {
        let (Some(opened), Some(path)) = (&self.file, &self.path) else {
            return;
        };
        if Handle::from_path(path).is_ok_and(|named| named == *opened) {
            return;
        }
        if let Ok(reopened) = append_to(path) {
            self.file = Some(reopened);
        }
    }
}

fn append_to(path: &Path) -> io::Result<Handle> {
    refuse_symlink(path)?;
    let file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .read(true)
        .open(path)?;
    set_private_file(&file)?;
    Handle::from_file(file)
}

impl LogWriter {
    fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(WriterState {
                file: None,
                pending: Vec::new(),
                dropped: 0,
                path: None,
            })),
        }
    }

    fn path(&self) -> Option<PathBuf> {
        lock(&self.state).path.clone()
    }

    fn flush_file(&self) {
        if let Some(file) = lock(&self.state).file.as_mut() {
            let _ = file.as_file_mut().flush();
        }
    }

    fn open(&self, directory: &Path) -> io::Result<PathBuf> {
        let path = directory.join(FILE_NAME);
        if lock(&self.state)
            .path
            .as_deref()
            .is_some_and(|current| same_file(current, &path))
        {
            return Ok(path);
        }
        nessa_local_storage::create_directory(directory)?;
        roll(&path, LIMIT)?;
        let mut opened = append_to(&path)?;

        let mut state = lock(&self.state);
        if state
            .path
            .as_deref()
            .is_some_and(|current| same_file(current, &path))
        {
            return Ok(path);
        }
        let file = opened.as_file_mut();
        if let Some(previous) = state.path.clone() {
            match fs::read(&previous) {
                Ok(earlier) => {
                    let _ = file.write_all(&earlier);
                }
                Err(error) => {
                    let note = format!(
                        "earlier startup lines stayed in {}: {error}\n",
                        previous.display()
                    );
                    let _ = file.write_all(note.as_bytes());
                }
            }
            if let Some(old) = state.file.as_mut() {
                let note = format!("startup log continues in {}\n", path.display());
                let _ = old.as_file_mut().write_all(note.as_bytes());
                let _ = old.as_file_mut().flush();
            }
        }
        take_pending(file, &mut state);
        let _ = file.flush();
        state.file = Some(opened);
        state.path = Some(path.clone());
        Ok(path)
    }
}

impl Write for LogWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stderr().write_all(buf);
        let mut state = lock(&self.state);
        state.follow_the_name();
        if let Some(opened) = state.file.as_mut() {
            let file = opened.as_file_mut();
            let _ = file.write_all(buf);
            let _ = file.flush();
        } else if state.pending.len() < MAX_PENDING {
            state.pending.push(buf.to_vec());
        } else {
            state.dropped = state.dropped.saturating_add(1);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flush_file();
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for LogWriter {
    type Writer = LogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

fn take_pending(file: &mut fs::File, state: &mut WriterState) {
    for line in state.pending.drain(..) {
        let _ = file.write_all(&line);
    }
    if state.dropped > 0 {
        let note = format!(
            "dropped {} startup lines before the log file opened\n",
            state.dropped
        );
        let _ = file.write_all(note.as_bytes());
        state.dropped = 0;
    }
}

fn same_file(current: &Path, next: &Path) -> bool {
    if current == next {
        return true;
    }
    match (fs::canonicalize(current), fs::canonicalize(next)) {
        (Ok(current), Ok(next)) => current == next,
        _ => false,
    }
}

fn refuse_symlink(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
        Ok(metadata) if metadata.file_type().is_symlink() => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "startup log path is a symbolic link",
        )),
        Ok(_) => Ok(()),
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Roll {
    Kept,
    Rolled,
}

fn previous_path(log: &Path) -> PathBuf {
    let mut name = log.file_name().unwrap_or_default().to_os_string();
    name.push(".1");
    log.with_file_name(name)
}

fn lock_path(log: &Path) -> PathBuf {
    log.with_extension("log.lock")
}

fn roll(log: &Path, limit: u64) -> io::Result<Roll> {
    let turn =
        nessa_local_storage::open(&lock_path(log), nessa_local_storage::OpenMode::OpenOrCreate)?;
    turn.lock()?;
    roll_in_turn(log, limit)
}

fn roll_in_turn(log: &Path, limit: u64) -> io::Result<Roll> {
    let metadata = match fs::symlink_metadata(log) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Roll::Kept),
        Err(error) => return Err(error),
        Ok(metadata) => metadata,
    };
    if metadata.file_type().is_symlink() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "startup log path is a symbolic link",
        ));
    }
    if !metadata.is_file() || metadata.len() < limit {
        return Ok(Roll::Kept);
    }
    let previous = previous_path(log);
    refuse_symlink(&previous)?;
    let _ = fs::remove_file(&previous);
    fs::rename(log, &previous)?;
    set_private(&previous)?;
    Ok(Roll::Rolled)
}

#[cfg(unix)]
fn set_private(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn set_private(_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct MemoryLaunch(Arc<Mutex<Vec<u64>>>);

    impl LaunchTimingStore for MemoryLaunch {
        fn record(&self, elapsed_ms: u64) {
            self.0.lock().unwrap().push(elapsed_ms);
        }
    }
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    fn logs(directory: &Path) -> PathBuf {
        directory.join(FILE_NAME)
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    #[test]
    fn absolute_home_keeps_only_an_absolute_path() {
        assert_eq!(absolute_home(None), None);
        assert_eq!(absolute_home(Some(OsStr::new(""))), None);
        assert_eq!(absolute_home(Some(OsStr::new("relative"))), None);
        let home = if cfg!(windows) {
            r"C:\Users\nessa"
        } else {
            "/Users/nessa"
        };
        assert_eq!(
            absolute_home(Some(OsStr::new(home))),
            Some(PathBuf::from(home))
        );
    }

    #[test]
    fn signing_facts_come_from_the_executable_path() {
        assert_eq!(
            signing_facts(Path::new("/Applications/Nessa.app/Contents/MacOS/Nessa")),
            SigningFacts {
                app_bundle: true,
                app_translocated: false,
            }
        );
        assert_eq!(
            signing_facts(Path::new(
                "/private/var/folders/ab/AppTranslocation/XYZ/d/Nessa.app/Contents/MacOS/Nessa"
            )),
            SigningFacts {
                app_bundle: true,
                app_translocated: true,
            }
        );
        assert_eq!(
            signing_facts(Path::new("/usr/local/bin/nessa")),
            SigningFacts {
                app_bundle: false,
                app_translocated: false,
            }
        );
        assert!(
            !signing_facts(Path::new(
                "/Applications/AppTranslocation/Nessa.app/Contents/MacOS/Nessa"
            ))
            .app_translocated
        );
    }

    #[test]
    fn startup_durations_subtract_an_earlier_mark_and_saturate() {
        let start = Duration::from_millis(1_000);
        assert_eq!(
            startup_durations(start, Some(Duration::from_millis(400))),
            StartupDurations {
                since_process_start: start,
                since_other: Some(Duration::from_millis(600)),
            }
        );
        assert_eq!(
            startup_durations(start, None),
            StartupDurations {
                since_process_start: start,
                since_other: None,
            }
        );
        assert_eq!(
            startup_durations(Duration::from_millis(100), Some(Duration::from_millis(250)))
                .since_other,
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn nessa_records_are_the_nessa_targets_at_info_or_louder() {
        assert!(nessa_target("nessa"));
        assert!(nessa_target("nessa.launch"));
        assert!(!nessa_target("hyper"));
        assert!(!nessa_target("nessabot"));
    }

    #[test]
    fn the_limit_is_the_size_an_open_will_no_longer_leave_alone() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let log = logs(directory.path());
        for (size, expected) in [
            (0, Roll::Kept),
            (LIMIT - 1, Roll::Kept),
            (LIMIT, Roll::Rolled),
            (LIMIT + 1, Roll::Rolled),
        ] {
            fs::write(&log, vec![b'x'; size as usize]).expect("log contents");
            assert_eq!(
                roll(&log, LIMIT).expect("roll"),
                expected,
                "at {size} bytes"
            );
            if expected == Roll::Rolled {
                assert_eq!(read(&previous_path(&log)).len() as u64, size);
                assert!(!log.exists());
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_previous_file_stays_private() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let log = logs(directory.path());
        fs::write(&log, vec![b'x'; LIMIT as usize]).expect("log contents");
        assert_eq!(roll(&log, LIMIT).expect("roll"), Roll::Rolled);
        let mode = fs::metadata(previous_path(&log))
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "{mode:o}");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_place_of_the_log_is_refused() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let target = directory.path().join("elsewhere");
        fs::write(&target, "keep").expect("target");
        let log = logs(directory.path());
        std::os::unix::fs::symlink(&target, &log).expect("link");
        let error = roll(&log, 1).expect_err("symlink");
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(read(&target), "keep");

        let logs = directory.path().join("logs");
        LogWriter::new().open(&logs).expect("create the log");
        fs::remove_file(logs.join(FILE_NAME)).expect("remove log");
        std::os::unix::fs::symlink(&target, logs.join(FILE_NAME)).expect("link");
        let error = LogWriter::new().open(&logs).expect_err("open symlink");
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(read(&target), "keep");
    }

    #[test]
    fn lines_written_before_open_land_in_the_file() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let mut writer = LogWriter::new();
        writer.write_all(b"process started\n").expect("buffer");
        let path = writer.open(&directory.path().join("logs")).expect("open");
        assert_eq!(path, logs(&directory.path().join("logs")));
        assert!(read(&path).contains("process started\n"));
        #[cfg(unix)]
        {
            let mode = fs::metadata(&path).expect("metadata").permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{mode:o}");
        }
    }

    #[test]
    fn opening_again_appends_and_a_new_directory_keeps_the_earlier_lines() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let mut writer = LogWriter::new();
        let first = writer.open(&directory.path().join("one")).expect("first");
        writer.write_all(b"process started\n").expect("write");
        let again = writer.open(&directory.path().join("one")).expect("again");
        assert_eq!(again, first);
        writer.write_all(b"still here\n").expect("append");
        let text = read(&first);
        assert!(text.contains("process started\n"));
        assert!(text.contains("still here\n"));
        assert_eq!(text.matches("process started").count(), 1);

        let second = writer.open(&directory.path().join("two")).expect("second");
        assert!(read(&second).contains("process started\n"));
        assert!(read(&second).contains("still here\n"));
        assert!(read(&first).contains("startup log continues in"));
        assert!(read(&first).contains(&second.display().to_string()));
    }

    #[test]
    fn spec_hostlog_003_every_line_stays_when_another_app_rolls_the_log_twice() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let mut nessa = LogWriter::new();
        let log = nessa.open(&directory.path().join("logs")).expect("open");

        for line in ["after the first roll\n", "after the second roll\n"] {
            fs::OpenOptions::new()
                .append(true)
                .open(&log)
                .and_then(|mut file| file.write_all(&vec![b'x'; LIMIT as usize]))
                .expect("a full log");
            let mut panel = LogWriter::new();
            panel
                .open(&directory.path().join("logs"))
                .expect("the panel starts");
            panel.write_all(b"panel started\n").expect("panel line");
            nessa.write_all(line.as_bytes()).expect("nessa line");
            assert_eq!(read(&log), format!("panel started\n{line}"));
        }
        assert!(read(&previous_path(&log)).contains("after the first roll\n"));
    }

    #[test]
    fn spec_hostlog_003_apps_that_start_at_once_roll_a_full_log_once() {
        for _ in 0..20 {
            let directory = tempfile::tempdir().expect("temporary directory");
            let logs = directory.path().join("logs");
            nessa_local_storage::create_directory(&logs).expect("log folder");
            let log = logs.join(FILE_NAME);
            fs::write(&log, vec![b'x'; LIMIT as usize]).expect("a full log");

            let together = std::sync::Barrier::new(4);
            std::thread::scope(|scope| {
                for number in 0..4 {
                    let (logs, together) = (&logs, &together);
                    scope.spawn(move || {
                        together.wait();
                        let mut writer = LogWriter::new();
                        writer.open(logs).expect("open");
                        writer
                            .write_all(format!("app {number}\n").as_bytes())
                            .expect("write");
                    });
                }
            });

            assert_eq!(read(&previous_path(&log)).len(), LIMIT as usize);
            assert_eq!(read(&log).lines().count(), 4);
        }
    }

    #[test]
    fn spec_hostlog_003_a_log_that_was_deleted_is_made_again() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let mut writer = LogWriter::new();
        let log = writer.open(&directory.path().join("logs")).expect("open");
        fs::remove_file(&log).expect("delete the log");
        writer.write_all(b"still heard\n").expect("write");
        assert_eq!(read(&log), "still heard\n");
    }

    #[test]
    fn spec_hostlog_001_a_panic_is_one_line_that_names_the_app_and_the_place() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let writer = LogWriter::new();
        let log = writer.open(&directory.path().join("logs")).expect("open");
        let subscriber = tracing_subscriber::registry().with(nessa_layer(writer, "Nessa Panel"));
        let before = panic::take_hook();
        record_panics();
        tracing::subscriber::with_default(subscriber, || {
            let word = "private";
            let _ = panic::catch_unwind(|| panic!("could not keep {word}"));
        });
        drop(panic::take_hook());
        panic::set_hook(before);

        let text = read(&log);
        assert_eq!(text.lines().count(), 1, "{text}");
        for part in [
            "nessa.crash",
            "[Nessa Panel] ERROR",
            "thread=",
            "host_log.rs:",
        ] {
            assert!(text.contains(part), "{part} is missing: {text}");
        }
        assert!(!text.contains("private"), "{text}");
    }

    #[test]
    fn spec_hostlog_001_only_words_written_in_the_program_are_kept_of_a_panic() {
        let written = panic::catch_unwind(|| panic!("the list was empty")).unwrap_err();
        assert_eq!(words_in_the_program(&*written), "the list was empty");
        let said = "a private message";
        let filled = panic::catch_unwind(|| panic!("could not read {said}")).unwrap_err();
        assert!(!words_in_the_program(&*filled).contains(said));
    }

    #[test]
    fn a_nessa_record_is_timestamped_and_other_targets_stay_out() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let writer = LogWriter::new();
        writer.open(&directory.path().join("logs")).expect("open");
        let subscriber = tracing_subscriber::registry().with(nessa_layer(writer.clone(), "Nessa"));
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(target: "nessa.launch", "process started");
            tracing::info!(target: "hyper", "noise");
            tracing::debug!(target: "nessa.launch", "hidden");
        });
        let text = read(&logs(&directory.path().join("logs")));
        assert!(text.contains("process started"), "{text}");
        assert!(text.contains("Z [Nessa]  INFO"), "{text}");
        assert!(text.contains("nessa.launch"), "{text}");
        assert!(
            text.contains("20"),
            "a timestamp should be on the line: {text}"
        );
        assert!(!text.contains("noise"), "{text}");
        assert!(!text.contains("hidden"), "{text}");
    }

    #[test]
    fn the_first_window_and_gateway_marks_are_logged_once() {
        *lock(&WINDOW_AT) = None;
        *lock(&GATEWAY_AT) = None;
        let _ = STARTED.set(Instant::now());
        let directory = tempfile::tempdir().expect("temporary directory");
        let writer = LogWriter::new();
        writer.open(&directory.path().join("logs")).expect("open");
        let subscriber = tracing_subscriber::registry().with(nessa_layer(writer.clone(), "Nessa"));
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let timings: Arc<dyn LaunchTimingStore> = Arc::new(MemoryLaunch(Arc::clone(&recorded)));
        tracing::subscriber::with_default(subscriber, || {
            window_shown("main");
            gateway_ready(Arc::clone(&timings));
            gateway_ready(Arc::clone(&timings));
            window_shown("main");
        });
        assert_eq!(recorded.lock().unwrap().len(), 1);
        let text = read(&logs(&directory.path().join("logs")));
        assert_eq!(text.matches("window shown").count(), 2, "{text}");
        assert_eq!(
            text.matches("gateway startup succeeded").count(),
            2,
            "{text}"
        );
        assert_eq!(text.matches("startup timing").count(), 2, "{text}");
        assert!(text.contains("nessa.window"), "{text}");
        assert!(text.contains("nessa.timing"), "{text}");
        assert!(text.contains("window_shown"), "{text}");
        assert!(text.contains("gateway_ready"), "{text}");
        assert!(text.contains("since_process_start_ms"), "{text}");
        assert!(text.contains("since_window_shown_ms"), "{text}");
        *lock(&WINDOW_AT) = None;
        *lock(&GATEWAY_AT) = None;
    }

    #[test]
    fn launch_samples_keep_the_newest_durations_and_ignore_a_symlink() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let path = directory.path().join(LAUNCH_TO_GATEWAY_READY_FILE);
        for ms in 1..=LAUNCH_KEPT + 2 {
            append_launch_sample(&path, ms as u64).expect("append");
        }
        let text = read(&path);
        let numbers: Vec<u64> = text.lines().map(|line| line.parse().unwrap()).collect();
        assert_eq!(numbers.len(), LAUNCH_KEPT);
        assert_eq!(numbers[0], 3);
        assert_eq!(*numbers.last().unwrap(), (LAUNCH_KEPT + 2) as u64);
        #[cfg(unix)]
        {
            let target = directory.path().join("elsewhere");
            fs::write(&target, "1\n").unwrap();
            let link = directory.path().join("linked");
            std::os::unix::fs::symlink(&target, &link).unwrap();
            assert!(append_launch_sample(&link, 9).is_err());
            assert_eq!(fs::read_to_string(target).unwrap(), "1\n");
        }
    }

    #[test]
    fn concurrent_launch_records_keep_every_sample() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let timings = FileLaunchTimings::at(directory.path().join("launch"));
        let timings = &timings;
        std::thread::scope(|scope| {
            for ms in 0..8u64 {
                scope.spawn(move || timings.record(ms));
            }
        });
        let mut numbers: Vec<u64> = read(&directory.path().join("launch"))
            .lines()
            .map(|line| line.parse().unwrap())
            .collect();
        numbers.sort_unstable();
        assert_eq!(numbers, (0..8).collect::<Vec<_>>());
    }
}
