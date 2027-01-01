use std::fs;
use std::io::{self, ErrorKind, Read};
use std::path::Path;

use nessa_definitions::application::{Lying, NotRead};
use nessa_definitions::domain::{Kind, MAX_FILES, MAX_FILES_BYTES, MAX_FILE_BYTES};
use nessa_local_storage::open_in_folder;

use crate::places::shown;

const DEEPEST: usize = 8;
const MOST_ENTRIES: usize = 2_000;
const MOST_READ_BYTES: usize = 4 * MAX_FILES_BYTES;
const TELLING_BYTES: u64 = 8 * 1024;

struct Reading<'a> {
    root: &'a Path,
    lying: Lying,
    entries: usize,
    bytes: usize,
}

pub fn lying(kind: Kind, path: &Path) -> Result<Lying, NotRead> {
    let not_read = |why: io::Error| match why.kind() {
        ErrorKind::NotFound => NotRead::Gone,
        _ => NotRead::Unreadable,
    };
    let real = fs::canonicalize(path).map_err(not_read)?;
    let root = match kind {
        Kind::Agent => real.parent().ok_or(NotRead::Unreadable)?,
        Kind::Skill => &real,
    };
    let mut reading = Reading {
        root,
        lying: Lying {
            files: Vec::new(),
            left_out: 0,
        },
        entries: 0,
        bytes: 0,
    };
    let main = kind.file();
    let read = match kind {
        Kind::Agent => reading.one(main.to_owned(), &real),
        Kind::Skill => reading.within(&real, "", 1),
    };
    read.map_err(not_read)?;
    let full = reading.full();
    if reading.over() && !full {
        return Err(NotRead::TooMuch);
    }
    let lying = reading.lying;
    if full || lying.files.iter().any(|(path, _)| path == main) {
        Ok(lying)
    } else {
        Err(NotRead::Unreadable)
    }
}

impl Reading<'_> {
    fn full(&self) -> bool {
        let files = &self.lying.files;
        let bytes: usize = files.iter().map(|(_, text)| text.len()).sum();
        files.len() > MAX_FILES || bytes > MAX_FILES_BYTES
    }

    fn over(&self) -> bool {
        self.entries > MOST_ENTRIES || self.bytes > MOST_READ_BYTES
    }

    fn within(&mut self, folder: &Path, under: &str, deep: usize) -> io::Result<()> {
        let shown = shown(folder)?;
        self.lying.left_out += shown.hidden + shown.unnamed;
        for (name, entry) in shown.entries {
            self.entries += 1;
            if self.full() || self.over() {
                return Ok(());
            }
            let path = format!("{under}{name}");
            let at = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() && deep < DEEPEST {
                self.within(&at, &format!("{path}/"), deep + 1)?;
            } else if kind.is_file() {
                self.one(path, &at)?;
            } else {
                match fs::canonicalize(&at) {
                    Ok(real) if kind.is_symlink() && real.is_file() => self.one(path, &real)?,
                    _ => self.lying.left_out += 1,
                }
            }
        }
        Ok(())
    }

    fn one(&mut self, path: String, at: &Path) -> io::Result<()> {
        let Ok(inside) = at.strip_prefix(self.root) else {
            self.lying.left_out += 1;
            return Ok(());
        };
        let mut file = open_in_folder(self.root, inside)?;
        let mut bytes = Vec::new();
        if file.metadata()?.is_file() {
            file.by_ref().take(TELLING_BYTES).read_to_end(&mut bytes)?;
            if !bytes.contains(&0) {
                let most = MAX_FILE_BYTES + 1 - bytes.len();
                file.take(most as u64).read_to_end(&mut bytes)?;
            }
        } else {
            bytes.push(0);
        }
        self.bytes += bytes.len();
        match text(bytes) {
            Some(text) => self.lying.files.push((path, text)),
            None => self.lying.left_out += 1,
        }
        Ok(())
    }
}

fn text(bytes: Vec<u8>) -> Option<String> {
    if bytes.contains(&0) {
        return None;
    }
    let cut = bytes.len() > MAX_FILE_BYTES;
    match String::from_utf8(bytes) {
        Ok(text) => Some(text),
        Err(why) if cut && why.utf8_error().error_len().is_none() => {
            Some(String::from_utf8_lossy(why.as_bytes()).into_owned())
        }
        Err(_) => None,
    }
}
