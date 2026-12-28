#![allow(clippy::disallowed_types)]

use crate::reader::{modified_nanos, trimmed, Git, GitRepositoryReader};
use nessa_changes::application::{
    BranchFacts, Branches, FilePart, FolderFuture, FolderRefusal, Found, FoundEntry, FoundFolder,
    FoundLine, Opened, ProjectFolderReader, SourceError,
};
use nessa_changes::domain::{
    is_binary, is_repository_data, EntryKind, FolderPath, NameMatch, SearchWords,
    BINARY_SNIFF_BYTES,
};
use nessa_local_storage::open_in_folder;
use std::collections::{HashSet, VecDeque};
use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{mpsc, Mutex, PoisonError};
use std::time::Duration;
use tempfile::TempDir;

const SEARCH_WAIT: Duration = Duration::from_secs(10);
const MOST_LINES_OF_A_FILE: usize = 20;
const MOST_LINE_BYTES: usize = 64 * 1024;
const MOST_WALKED: usize = 50_000;
const READS_OF_A_CHANGING_FILE: usize = 3;
const MOST_IGNORED_SEARCHED: usize = 1_000;
const MOST_IGNORED_BYTES: usize = 128 * 1024;

type Told<T> = Result<T, FolderRefusal>;

fn broken(_: SourceError) -> FolderRefusal {
    FolderRefusal::Unavailable
}

fn is_gone(error: &std::io::Error) -> bool {
    #[cfg(unix)]
    if matches!(
        error.raw_os_error(),
        Some(libc::ELOOP | libc::ENXIO | libc::ENAMETOOLONG)
    ) {
        return true;
    }
    matches!(
        error.kind(),
        ErrorKind::NotFound | ErrorKind::NotADirectory | ErrorKind::PermissionDenied
    )
}

fn real_inside(folder: &Path, path: &FolderPath) -> Told<Option<PathBuf>> {
    let resolve = |path: &Path| match std::fs::canonicalize(path) {
        Ok(real) => Ok(Some(real)),
        Err(error) if is_gone(&error) => Ok(None),
        Err(_) => Err(FolderRefusal::Unavailable),
    };
    let Some(root) = resolve(folder)? else {
        return Ok(None);
    };
    let mut asked = root.clone();
    asked.extend(path.parts());
    Ok(resolve(&asked)?.filter(|real| is_shown(&root, real)))
}

fn is_shown(root: &Path, real: &Path) -> bool {
    real.strip_prefix(root).is_ok_and(|within| {
        within
            .components()
            .all(|part| !is_repository_data(&part.as_os_str().to_string_lossy()))
    })
}

enum Kept {
    Repository,
    Plain,
    Unknown,
}

impl Git {
    fn kept(&self, folder: &Path) -> Told<Kept> {
        match self.open_now(folder) {
            Ok(Opened::Repository(_)) => Ok(Kept::Repository),
            Ok(Opened::NotRepository | Opened::FolderMissing) => Ok(Kept::Plain),
            Err(SourceError::GitUnavailable) => Ok(Kept::Unknown),
            Err(error) => Err(broken(error)),
        }
    }

    fn entries_now(&self, folder: &Path, path: &FolderPath) -> Told<FoundFolder> {
        let root = std::fs::canonicalize(folder).map_err(|_| FolderRefusal::NotFound)?;
        let Some(real) = real_inside(folder, path)? else {
            let mut real = root;
            real.extend(path.parts());
            return Ok(FoundFolder {
                real,
                is_there: false,
                entries: Vec::new(),
            });
        };
        let read = match std::fs::read_dir(&real) {
            Ok(read) => read,
            Err(_) if real.is_file() => return Err(FolderRefusal::NotAFolder),
            Err(error) if is_gone(&error) => return Err(FolderRefusal::NotFound),
            Err(_) => return Err(FolderRefusal::Unavailable),
        };
        let mut entries = Vec::new();
        for entry in read {
            let entry = entry.map_err(|_| FolderRefusal::Unavailable)?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if is_repository_data(&name) {
                continue;
            }
            let Some(metadata) = metadata_inside(&root, &entry) else {
                continue;
            };
            let kind = if metadata.is_dir() {
                EntryKind::Folder
            } else if metadata.is_file() {
                EntryKind::File
            } else {
                continue;
            };
            entries.push(FoundEntry {
                name,
                kind,
                size: (kind == EntryKind::File).then_some(metadata.len()),
            });
        }
        let ignored = match self.kept(&real)? {
            Kept::Repository => self.ignored(self.command(&real, None), &entries)?,
            Kept::Plain => {
                let history = self.empty_history()?;
                self.ignored(self.with_history(&history, &root, &real), &entries)?
            }
            Kept::Unknown => HashSet::new(),
        };
        entries.retain(|entry| !ignored.contains(&entry.name));
        if real_inside(folder, path)?.as_ref() != Some(&real) {
            return Err(FolderRefusal::NotFound);
        }
        Ok(FoundFolder {
            real,
            is_there: true,
            entries,
        })
    }

    fn empty_history(&self) -> Told<TempDir> {
        let history = TempDir::new().map_err(|_| FolderRefusal::Unavailable)?;
        let made = self
            .command(history.path(), None)
            .args(["init", "-q", "--template=", "."])
            .output()
            .is_ok_and(|output| output.status.success());
        made.then_some(history).ok_or(FolderRefusal::Unavailable)
    }

    fn with_history(&self, history: &TempDir, root: &Path, at: &Path) -> Command {
        let mut command = self.command(at, None);
        command
            .env("GIT_DIR", history.path().join(".git"))
            .env("GIT_WORK_TREE", root);
        command
    }

    fn ignored(&self, mut asking: Command, entries: &[FoundEntry]) -> Told<HashSet<String>> {
        if entries.is_empty() {
            return Ok(HashSet::new());
        }
        let asked: Vec<u8> = entries
            .iter()
            .flat_map(|entry| ["./", &entry.name, "\0"])
            .flat_map(str::bytes)
            .collect();
        let mut child = asking
            .args(["check-ignore", "-z", "--stdin"])
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| FolderRefusal::Unavailable)?;
        let writer = child
            .stdin
            .take()
            .map(|mut stdin| std::thread::spawn(move || stdin.write_all(&asked)));
        let output = child
            .wait_with_output()
            .map_err(|_| FolderRefusal::Unavailable)?;
        if let Some(writer) = writer {
            let _ = writer.join();
        }
        if !matches!(output.status.code(), Some(0 | 1)) {
            return Err(FolderRefusal::Unavailable);
        }
        Ok(output
            .stdout
            .split(|byte| *byte == 0)
            .filter_map(|name| std::str::from_utf8(name).ok()?.strip_prefix("./"))
            .map(str::to_owned)
            .collect())
    }

    fn kept_names(mut command: Command, mut take: impl FnMut(&str) -> bool) -> Told<bool> {
        command.args([
            "ls-files",
            "-co",
            "--exclude-standard",
            "--deduplicate",
            "-z",
        ]);
        let ended = records(command, &[0], |name| {
            std::str::from_utf8(name).map_or(true, &mut take)
        })?;
        ended.is_cut(&[0])
    }

    fn plain_names(&self, root: &Path, mut consider: impl FnMut(&str)) -> Told<bool> {
        let history = self.empty_history()?;
        let mut repositories = VecDeque::new();
        let mut listed = 0;
        let mut more = Self::kept_names(self.with_history(&history, root, root), |name| {
            listed += 1;
            match name.strip_suffix('/') {
                Some(_) => repositories.push_back(name.to_owned()),
                None => consider(name),
            }
            listed < MOST_WALKED
        })?;
        while let Some(prefix) = repositories.pop_front() {
            if listed >= MOST_WALKED {
                return Ok(true);
            }
            let inside = self.command(&root.join(&prefix), None);
            more |= Self::kept_names(inside, |name| {
                listed += 1;
                let path = format!("{prefix}{name}");
                match name.strip_suffix('/') {
                    Some(_) => repositories.push_back(path),
                    None => consider(&path),
                }
                listed < MOST_WALKED
            })
            .unwrap_or(true);
        }
        Ok(more)
    }

    fn walk(root: &Path, mut consider: impl FnMut(&str)) -> bool {
        let mut folders = VecDeque::from([(root.to_path_buf(), String::new())]);
        let mut walked = 0;
        while let Some((folder, prefix)) = folders.pop_front() {
            let Ok(read) = std::fs::read_dir(folder) else {
                continue;
            };
            for entry in read.flatten() {
                walked += 1;
                if walked > MOST_WALKED {
                    return true;
                }
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                if is_repository_data(&name) {
                    continue;
                }
                let path = format!("{prefix}{name}");
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => {
                        folders.push_back((entry.path(), format!("{path}/")));
                    }
                    Ok(_) => consider(&path),
                    Err(_) => {}
                }
            }
        }
        false
    }

    fn names_now(
        &self,
        folder: &Path,
        words: &SearchWords,
        most: usize,
    ) -> Told<Found<(NameMatch, String)>> {
        let Some(root) = real_inside(folder, &whole())? else {
            return Ok(nothing(false));
        };
        let mut found = Vec::new();
        let mut consider = |name: &str| {
            if let Some(rank) = words.name_match(name) {
                found.push((rank, name.to_owned()));
            }
        };
        let mut more = match self.kept(&root)? {
            Kept::Repository => Self::kept_names(self.command(&root, None), |name| {
                consider(name);
                true
            })?,
            Kept::Plain => self.plain_names(&root, consider)?,
            Kept::Unknown => Self::walk(&root, consider),
        };
        found.sort_by(|(rank, path), (other_rank, other)| {
            (rank, path.len(), path).cmp(&(other_rank, other.len(), other))
        });
        let mut items = Vec::new();
        for (rank, path) in found {
            let is_there = FolderPath::parse(&path)
                .map(|path| real_inside(&root, &path))
                .transpose()?
                .flatten()
                .is_some_and(|real| real.is_file());
            if !is_there {
                continue;
            }
            if items.len() == most {
                more = true;
                break;
            }
            items.push((rank, path));
        }
        Ok(Found { items, more })
    }

    fn lines_now(&self, folder: &Path, words: &SearchWords, most: usize) -> Told<Found<FoundLine>> {
        let Some(root) = real_inside(folder, &whole())? else {
            return Ok(nothing(false));
        };
        let mut found = Found {
            items: Vec::new(),
            more: false,
        };
        match self.kept(&root)? {
            Kept::Repository => {
                let (tracked, more) = self.tracked_though_ignored(&root)?;
                found.more = more;
                if !tracked.is_empty() {
                    let mut command = self.grep(&root, words, &[]);
                    command.arg("--").args(tracked);
                    lines_of(command, most, &mut found)?;
                }
                let command = self.grep(&root, words, &["--untracked", "--exclude-standard"]);
                lines_of(command, most, &mut found)?;
            }
            Kept::Plain => {
                let command = self.grep(&root, words, &["--no-index", "--exclude-standard"]);
                lines_of(command, most, &mut found)?;
            }
            Kept::Unknown => found.more = true,
        }
        Ok(found)
    }

    fn tracked_though_ignored(&self, root: &Path) -> Told<(Vec<String>, bool)> {
        let mut command = self.command(root, None);
        command.args(["ls-files", "-c", "-i", "--exclude-standard", "-z"]);
        let (mut paths, mut bytes) = (Vec::new(), 0);
        let ended = records(command, &[0], |name| {
            paths.extend(std::str::from_utf8(name).ok().map(str::to_owned));
            bytes += name.len();
            paths.len() < MOST_IGNORED_SEARCHED && bytes < MOST_IGNORED_BYTES
        })?;
        Ok((paths, ended.is_cut(&[0])?))
    }

    fn grep(&self, root: &Path, words: &SearchWords, where_to_look: &[&str]) -> Command {
        let mut command = self.command(root, None);
        if !words.typed().iter().all(|word| word.is_ascii()) {
            command.env("LC_ALL", "C.UTF-8");
        }
        command
            .arg("--literal-pathspecs")
            .args(["-c", "grep.fullName=false", "-c", "submodule.recurse=false"])
            .args(["grep", "-n", "-z", "-I", "-i", "-F"])
            .args(["--no-color", "--no-column", "--no-textconv"])
            .arg(format!("--max-count={}", MOST_LINES_OF_A_FILE + 1))
            .args(where_to_look);
        for (index, word) in words.typed().iter().enumerate() {
            if index > 0 {
                command.arg("--and");
            }
            command.arg("-e").arg(word);
        }
        command
    }

    fn branch_now(&self, folder: &Path) -> Told<BranchFacts> {
        match self.open_now(folder) {
            Ok(Opened::Repository(_)) => {}
            Ok(Opened::NotRepository | Opened::FolderMissing) => return Ok(BranchFacts::default()),
            Err(error) => return Err(broken(error)),
        }
        let branch = self.current_branch(folder, None).map_err(broken)?;
        let of_branch = match &branch {
            Some(branch) => {
                let key = format!("branch.{branch}.remote");
                let ran = self.run(folder, None, &["config", "--get", &key]);
                let ran = ran.map_err(broken)?;
                ran.success.then(|| trimmed(&ran.stdout).to_owned())
            }
            None => None,
        };
        let ran = self.run(folder, None, &["remote", "-v"]).map_err(broken)?;
        if !ran.success {
            return Err(FolderRefusal::Unavailable);
        }
        let told = String::from_utf8_lossy(&ran.stdout);
        let mut remotes: Vec<(&str, &str)> = told
            .lines()
            .filter_map(|line| line.rsplit_once(" (fetch)")?.0.split_once('\t'))
            .collect();
        remotes.sort_by_key(|(name, _)| match *name {
            name if of_branch.as_deref() == Some(name) => 0,
            "origin" => 1,
            _ => 2,
        });
        let remotes = remotes
            .into_iter()
            .map(|(_, address)| address.to_owned())
            .collect();
        Ok(BranchFacts { branch, remotes })
    }

    fn branches_now(&self, folder: &Path, most: usize) -> Told<Branches> {
        match self.open_now(folder) {
            Ok(Opened::Repository(_)) => {}
            Ok(Opened::NotRepository | Opened::FolderMissing) => {
                return Err(FolderRefusal::NotARepository)
            }
            Err(error) => return Err(broken(error)),
        }
        let current = match self.current_branch(folder, None).map_err(broken)? {
            Some(branch) => {
                let full = format!("refs/heads/{branch}");
                let kept = self
                    .run(folder, None, &["show-ref", "--verify", "--quiet", &full])
                    .map_err(broken)?;
                kept.success.then_some(branch)
            }
            None => None,
        };
        let count = format!("--count={}", most.saturating_add(1));
        let ran = self
            .run(
                folder,
                None,
                &[
                    "for-each-ref",
                    "--sort=-committerdate",
                    &count,
                    "--format=%(refname:lstrip=2)",
                    "refs/heads",
                ],
            )
            .map_err(broken)?;
        if !ran.success {
            return Err(FolderRefusal::Unavailable);
        }
        let mut names: Vec<String> = ran
            .stdout
            .split(|byte| *byte == b'\n')
            .filter(|name| !name.is_empty())
            .filter_map(|name| String::from_utf8(name.to_vec()).ok())
            .collect();
        let more = names.len() > most;
        names.truncate(most);
        Ok(Branches {
            names,
            current,
            more,
        })
    }
}

fn whole() -> FolderPath {
    FolderPath::parse("").expect("the folder itself is a path in it")
}

fn nothing<T>(more: bool) -> Found<T> {
    Found {
        items: Vec::new(),
        more,
    }
}

fn metadata_inside(root: &Path, entry: &std::fs::DirEntry) -> Option<std::fs::Metadata> {
    let metadata = entry.metadata().ok()?;
    if !metadata.file_type().is_symlink() {
        return Some(metadata);
    }
    let real = std::fs::canonicalize(entry.path()).ok()?;
    is_shown(root, &real)
        .then(|| std::fs::metadata(real).ok())
        .flatten()
}

fn lines_of(command: Command, most: usize, found: &mut Found<FoundLine>) -> Told<()> {
    let mut of_file = 0;
    let ended = records(command, &[0, 0, b'\n'], |record| {
        let Some(line) = found_line(record) else {
            return true;
        };
        of_file = match found.items.last() {
            Some(last) if last.path == line.path => of_file + 1,
            _ => 1,
        };
        if of_file > MOST_LINES_OF_A_FILE {
            found.more = true;
            return true;
        }
        if found.items.len() == most {
            found.more = true;
            return false;
        }
        found.items.push(line);
        true
    })?;
    found.more |= ended.is_cut(&[0, 1])?;
    Ok(())
}

fn found_line(record: &[u8]) -> Option<FoundLine> {
    let mut fields = record.splitn(3, |byte| *byte == 0);
    let path = std::str::from_utf8(fields.next()?).ok()?;
    let line = std::str::from_utf8(fields.next()?).ok()?.parse().ok()?;
    let text = String::from_utf8_lossy(fields.next()?).into_owned();
    FolderPath::parse(path)?;
    Some(FoundLine {
        path: path.to_owned(),
        line,
        text,
    })
}

enum Ended {
    Itself(Option<i32>),
    Stopped,
}

impl Ended {
    fn is_cut(&self, good: &[i32]) -> Told<bool> {
        match self {
            Self::Stopped => Ok(true),
            Self::Itself(Some(code)) if good.contains(code) => Ok(false),
            Self::Itself(_) => Err(FolderRefusal::Unavailable),
        }
    }
}

fn records(mut command: Command, ends: &[u8], mut take: impl FnMut(&[u8]) -> bool) -> Told<Ended> {
    let mut child = command
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| FolderRefusal::Unavailable)?;
    let mut stdout = child.stdout.take().ok_or(FolderRefusal::Unavailable)?;
    let child = Mutex::new(child);
    let stop = || {
        let mut child = child.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = child.kill();
    };
    let (done, wait) = mpsc::channel::<()>();
    let (whole, late) = std::thread::scope(|threads| {
        let stop = &stop;
        let watch = threads.spawn(move || {
            let late = wait.recv_timeout(SEARCH_WAIT) == Err(mpsc::RecvTimeoutError::Timeout);
            if late {
                stop();
            }
            late
        });
        let whole = each_record(&mut stdout, ends, &mut take);
        drop(done);
        if whole != Ok(true) {
            stop();
        }
        (whole, watch.join().unwrap_or(true))
    });
    let status = child
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .wait()
        .map_err(|_| FolderRefusal::Unavailable)?;
    Ok(match whole? {
        true if !late => Ended::Itself(status.code()),
        _ => Ended::Stopped,
    })
}

fn each_record(
    from: &mut impl Read,
    ends: &[u8],
    take: &mut impl FnMut(&[u8]) -> bool,
) -> Told<bool> {
    let mut field = 0;
    let mut buffer = vec![0_u8; 64 * 1024];
    let mut pending: Vec<u8> = Vec::new();
    loop {
        let read = match from.read(&mut buffer) {
            Ok(0) => return Ok(true),
            Ok(read) => read,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return Err(FolderRefusal::Unavailable),
        };
        let mut rest = &buffer[..read];
        while let Some(at) = rest.iter().position(|byte| *byte == ends[field]) {
            field = (field + 1) % ends.len();
            if field > 0 {
                keep_some(&mut pending, &rest[..=at]);
                rest = &rest[at + 1..];
                continue;
            }
            keep_some(&mut pending, &rest[..at]);
            if !take(&pending) {
                return Ok(false);
            }
            pending.clear();
            rest = &rest[at + 1..];
        }
        keep_some(&mut pending, rest);
    }
}

fn keep_some(pending: &mut Vec<u8>, bytes: &[u8]) {
    let room = MOST_LINE_BYTES.saturating_sub(pending.len());
    pending.extend_from_slice(&bytes[..bytes.len().min(room)]);
}

fn part_now(folder: &Path, path: &FolderPath, offset: u64, most: u64) -> Told<Option<FilePart>> {
    let (Some(root), Some(real)) = (real_inside(folder, &whole())?, real_inside(folder, path)?)
    else {
        return Ok(None);
    };
    let Ok(inside) = real.strip_prefix(&root) else {
        return Ok(None);
    };
    let mut file = match open_in_folder(&root, inside) {
        Ok(file) => file,
        Err(error) if is_gone(&error) => return Ok(None),
        Err(_) => return Err(FolderRefusal::Unavailable),
    };
    let unreadable = |_| FolderRefusal::Unavailable;
    if !file.metadata().map_err(unreadable)?.is_file() {
        return Ok(None);
    }
    for _ in 0..READS_OF_A_CHANGING_FILE {
        let (size, version) = version_of(&file).map_err(unreadable)?;
        let data = range_of(&mut file, size, offset, most).map_err(unreadable)?;
        if version_of(&file).map_err(unreadable)?.1 == version {
            return Ok(Some(FilePart {
                size,
                version,
                data,
            }));
        }
    }
    Err(FolderRefusal::Unavailable)
}

fn version_of(file: &File) -> std::io::Result<(u64, String)> {
    let metadata = file.metadata()?;
    let size = metadata.len();
    Ok((size, format!("{size:x}-{:x}", modified_nanos(&metadata))))
}

fn range_of(
    file: &mut File,
    size: u64,
    offset: u64,
    most: u64,
) -> std::io::Result<Option<Vec<u8>>> {
    let mut start = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.take(BINARY_SNIFF_BYTES as u64)
        .read_to_end(&mut start)?;
    if is_binary(&start) {
        return Ok(None);
    }
    let mut data = Vec::new();
    file.seek(SeekFrom::Start(offset.min(size)))?;
    file.take(most).read_to_end(&mut data)?;
    Ok(Some(data))
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Told<T> + Send + 'static) -> Told<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| FolderRefusal::Unavailable)?
}

impl ProjectFolderReader for GitRepositoryReader {
    fn entries<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a FolderPath,
    ) -> FolderFuture<'a, FoundFolder> {
        let (git, folder, path) = (self.0.clone(), folder.to_path_buf(), path.clone());
        Box::pin(blocking(move || git.entries_now(&folder, &path)))
    }

    fn names<'a>(
        &'a self,
        folder: &'a Path,
        words: &'a SearchWords,
        most: usize,
    ) -> FolderFuture<'a, Found<(NameMatch, String)>> {
        let (git, folder, words) = (self.0.clone(), folder.to_path_buf(), words.clone());
        Box::pin(blocking(move || git.names_now(&folder, &words, most)))
    }

    fn lines<'a>(
        &'a self,
        folder: &'a Path,
        words: &'a SearchWords,
        most: usize,
    ) -> FolderFuture<'a, Found<FoundLine>> {
        let (git, folder, words) = (self.0.clone(), folder.to_path_buf(), words.clone());
        Box::pin(blocking(move || git.lines_now(&folder, &words, most)))
    }

    fn part<'a>(
        &'a self,
        folder: &'a Path,
        path: &'a FolderPath,
        offset: u64,
        most: u64,
    ) -> FolderFuture<'a, Option<FilePart>> {
        let (folder, path) = (folder.to_path_buf(), path.clone());
        Box::pin(blocking(move || part_now(&folder, &path, offset, most)))
    }

    fn branch<'a>(&'a self, folder: &'a Path) -> FolderFuture<'a, BranchFacts> {
        let (git, folder) = (self.0.clone(), folder.to_path_buf());
        Box::pin(blocking(move || git.branch_now(&folder)))
    }

    fn branches<'a>(&'a self, folder: &'a Path, most: usize) -> FolderFuture<'a, Branches> {
        let (git, folder) = (self.0.clone(), folder.to_path_buf());
        Box::pin(blocking(move || git.branches_now(&folder, most)))
    }
}

#[cfg(test)]
#[path = "../tests/project_folder.rs"]
mod tests;
