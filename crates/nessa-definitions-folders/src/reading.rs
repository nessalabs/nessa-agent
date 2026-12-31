use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::Path;

use nessa_definitions::application::{Lying, NotRead};
use nessa_definitions::domain::{Kind, MAX_FILES, MAX_FILES_BYTES, MAX_FILE_BYTES};

use crate::places::shown;

const DEEPEST: usize = 8;

pub fn lying(kind: Kind, path: &Path) -> Result<Lying, NotRead> {
    let mut lying = Lying {
        files: Vec::new(),
        left_out: 0,
    };
    let read = match kind {
        Kind::Agent => one(kind.file().to_owned(), path, &mut lying),
        Kind::Skill => {
            fs::canonicalize(path).and_then(|root| within(&root, &root, "", 1, &mut lying))
        }
    };
    read.map_err(|why| match why.kind() {
        ErrorKind::NotFound => NotRead::Gone,
        _ => NotRead::Unreadable,
    })?;
    Ok(lying)
}

fn full(lying: &Lying) -> bool {
    let bytes: usize = lying.files.iter().map(|(_, text)| text.len()).sum();
    lying.files.len() > MAX_FILES || bytes > MAX_FILES_BYTES
}

fn within(
    root: &Path,
    folder: &Path,
    under: &str,
    deep: usize,
    lying: &mut Lying,
) -> io::Result<()> {
    for (name, entry) in shown(folder)? {
        if full(lying) {
            return Ok(());
        }
        let path = format!("{under}{name}");
        let kind = entry.file_type()?;
        if kind.is_dir() && deep < DEEPEST {
            within(root, &entry.path(), &format!("{path}/"), deep + 1, lying)?;
        } else if kind.is_file() || (kind.is_symlink() && stays_in(root, &entry.path())) {
            one(path, &entry.path(), lying)?;
        } else {
            lying.left_out += 1;
        }
    }
    Ok(())
}

fn stays_in(root: &Path, link: &Path) -> bool {
    fs::canonicalize(link).is_ok_and(|real| real.starts_with(root) && real.is_file())
}

fn one(path: String, at: &Path, lying: &mut Lying) -> io::Result<()> {
    let mut bytes = Vec::new();
    let most = MAX_FILE_BYTES as u64 + 1;
    File::open(at)?.take(most).read_to_end(&mut bytes)?;
    match text(bytes) {
        Some(text) => lying.files.push((path, text)),
        None => lying.left_out += 1,
    }
    Ok(())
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
