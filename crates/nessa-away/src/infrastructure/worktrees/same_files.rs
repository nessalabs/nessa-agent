use std::{
    collections::BTreeSet,
    ffi::OsStr,
    fs::{File, Metadata},
    io::{BufReader, ErrorKind, Read, Result},
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::Path,
};

const STEP: usize = 64 * 1024;

pub(super) fn are_same(one: &Path, listed: &[u8], other: &Path, others: &[u8]) -> Result<bool> {
    let ones = there(one, listed)?;
    if ones != there(other, others)? {
        return Ok(false);
    }
    for path in ones {
        if !is_same(&one.join(path), &other.join(path))? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn there<'a>(folder: &Path, listed: &'a [u8]) -> Result<BTreeSet<&'a OsStr>> {
    let mut found = BTreeSet::new();
    for path in listed.split(|byte| *byte == 0).filter(|it| !it.is_empty()) {
        let path = OsStr::from_bytes(path);
        match folder.join(path).symlink_metadata() {
            Ok(_) => {
                found.insert(path);
            }
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(found)
}

fn runs(facts: &Metadata) -> bool {
    facts.permissions().mode() & 0o100 != 0
}

fn is_same(one: &Path, other: &Path) -> Result<bool> {
    let (a, b) = (one.symlink_metadata()?, other.symlink_metadata()?);
    if a.file_type() != b.file_type() {
        return Ok(false);
    }
    if a.is_symlink() {
        return Ok(std::fs::read_link(one)? == std::fs::read_link(other)?);
    }
    if !a.is_file() {
        return Ok(a.is_dir());
    }
    if a.len() != b.len() || runs(&a) != runs(&b) {
        return Ok(false);
    }
    let (mut one, mut other) = (File::open(one)?, BufReader::new(File::open(other)?));
    let (mut left, mut right) = (vec![0; STEP], vec![0; STEP]);
    loop {
        let read = one.read(&mut left)?;
        if read == 0 {
            return Ok(other.read(&mut right)? == 0);
        }
        match other.read_exact(&mut right[..read]) {
            Ok(()) if left[..read] == right[..read] => {}
            Ok(()) => return Ok(false),
            Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(false),
            Err(error) => return Err(error),
        }
    }
}
