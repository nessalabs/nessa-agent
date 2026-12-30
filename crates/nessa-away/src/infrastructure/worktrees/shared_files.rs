use nessa_timer::clock;
use rustix::fs::OFlags;
use std::{
    collections::HashSet,
    ffi::OsStr,
    fs::{File, OpenOptions},
    io::ErrorKind,
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

pub type ShareFile = fn(from: &File, to: &Path, runs: bool) -> std::io::Result<()>;

#[derive(Default)]
pub(super) struct GivenUp(pub Arc<AtomicBool>);

impl Drop for GivenUp {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct SameFile {
    pub path: PathBuf,
    pub runs: bool,
    pub blob: Vec<u8>,
}

pub(super) struct Sharing {
    pub project: PathBuf,
    pub folder: PathBuf,
    pub files: Vec<SameFile>,
    pub share: ShareFile,
    pub until: Option<clock::Instant>,
    pub given_up: Arc<AtomicBool>,
}

const OWNER_WRITES: u32 = 0o200;
const MOST_REFUSED_IN_A_ROW: usize = 32;

pub(super) const CONVERSIONS: [&str; 4] = ["filter", "ident", "working-tree-encoding", "eol"];

pub(super) fn same_files(project: &[u8], worktree: &[u8]) -> Vec<SameFile> {
    let there: HashSet<_> = split(project).collect();
    let same = split(worktree).filter(|entry| there.contains(entry));
    same.filter_map(listed_file).collect()
}

fn split(listed: &[u8]) -> impl Iterator<Item = &[u8]> {
    listed.split(|byte| *byte == 0)
}

fn listed_file(entry: &[u8]) -> Option<SameFile> {
    let tab = entry.iter().position(|byte| *byte == b'\t')?;
    let (facts, path) = (&entry[..tab], &entry[tab + 1..]);
    let mut facts = facts.split(|byte| *byte == b' ');
    let (mode, blob) = (facts.next()?, facts.next()?);
    let can_be_a_line =
        !path.starts_with(b"\"") && !path.contains(&b'\n') && !path.ends_with(b"\r");
    (mode.starts_with(b"100") && can_be_a_line).then(|| SameFile {
        path: PathBuf::from(OsStr::from_bytes(path)),
        runs: mode == b"100755",
        blob: blob.to_vec(),
    })
}

pub(super) fn converted(attributes: &[u8]) -> HashSet<PathBuf> {
    let said: Vec<_> = split(attributes).collect();
    let converts = |said: &&[&[u8]; 3]| {
        let is_plain = matches!(said[2], b"unspecified" | b"unset");
        !is_plain && !(said[1] == b"eol" && said[2] == b"lf")
    };
    let named = said.as_chunks::<3>().0.iter().filter(converts);
    named
        .map(|said| OsStr::from_bytes(said[0]).into())
        .collect()
}

pub(super) fn one_a_line(files: &[SameFile], end: u8) -> Vec<u8> {
    let mut lines = Vec::new();
    for file in files {
        lines.extend_from_slice(file.path.as_os_str().as_bytes());
        lines.push(end);
    }
    lines
}

impl Sharing {
    pub fn run(self) -> std::io::Result<Vec<SameFile>> {
        let mut shared = Vec::new();
        let mut made = PathBuf::new();
        let mut refused = 0;
        for file in self.files {
            let is_late = self.until.is_some_and(|until| clock::now() >= until);
            if is_late || self.given_up.load(Ordering::Relaxed) {
                break;
            }
            let Some(from) = to_share(&self.project.join(&file.path)) else {
                continue;
            };
            let to = self.folder.join(&file.path);
            if let Some(parent) = to.parent().filter(|parent| *parent != made) {
                std::fs::create_dir_all(parent)?;
                parent.clone_into(&mut made);
            }
            let Err(error) = (self.share)(&from, &to, file.runs) else {
                refused = 0;
                shared.push(file);
                continue;
            };
            refused += 1;
            let is_the_disk = matches!(
                error.kind(),
                ErrorKind::Unsupported | ErrorKind::StorageFull
            );
            if is_the_disk || refused == MOST_REFUSED_IN_A_ROW {
                tracing::info!(%error, shared = shared.len(), "a disk shares no more files");
                break;
            }
        }
        Ok(shared)
    }
}

fn to_share(path: &Path) -> Option<File> {
    let unless_a_link = (OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32;
    let mut opens = OpenOptions::new();
    let file = opens
        .read(true)
        .custom_flags(unless_a_link)
        .open(path)
        .ok()?;
    let known = file.metadata().ok()?;
    (known.is_file() && known.mode() & OWNER_WRITES != 0).then_some(file)
}

#[cfg(target_os = "linux")]
pub(super) fn share_file(from: &File, to: &Path, runs: bool) -> std::io::Result<()> {
    let mode = if runs { 0o777 } else { 0o666 };
    let mut opens = OpenOptions::new();
    let new = opens.write(true).create_new(true).mode(mode).open(to)?;
    rustix::fs::ioctl_ficlone(&new, from).map_err(|error| {
        let _ = std::fs::remove_file(to);
        error.into()
    })
}

#[cfg(target_os = "macos")]
pub(super) fn share_file(from: &File, to: &Path, runs: bool) -> std::io::Result<()> {
    use rustix::fs::{fclonefileat, CloneFlags, CWD};
    use std::os::unix::fs::PermissionsExt;
    let folder = to.parent().ok_or(ErrorKind::InvalidInput)?;
    let for_new_folders = folder.metadata()?.mode() & 0o777;
    let mode = if runs { 0o777 } else { 0o666 } & for_new_folders;
    fclonefileat(from, CWD, to, CloneFlags::NOOWNERCOPY)?;
    std::fs::set_permissions(to, std::fs::Permissions::from_mode(mode)).inspect_err(|_| {
        let _ = std::fs::remove_file(to);
    })
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn share_file(_: &File, _: &Path, _: bool) -> std::io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}
