use std::{
    collections::HashMap,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

const BLOCK: u64 = 512;

pub(super) fn bytes_that_go_with(folder: &Path) -> std::io::Result<u64> {
    let mut bytes = 0;
    let mut linked: HashMap<(u64, u64), u64> = HashMap::new();
    let mut waiting = vec![folder.to_owned()];
    while let Some(place) = waiting.pop() {
        for entry in std::fs::read_dir(&place)? {
            let entry = entry?;
            let facts = entry.metadata()?;
            if facts.is_dir() {
                waiting.push(entry.path());
            } else if facts.nlink() > 1 {
                let seen = linked.entry((facts.dev(), facts.ino())).or_default();
                *seen += 1;
                if *seen < facts.nlink() {
                    continue;
                }
            }
            bytes += facts.blocks() * BLOCK;
        }
    }
    Ok(bytes)
}

fn real(place: &Path) -> PathBuf {
    let ancestors = place.ancestors();
    let there = ancestors.filter_map(|one| Some((one, one.canonicalize().ok()?)));
    let mut there = there.map(|(one, real)| match place.strip_prefix(one) {
        Ok(rest) if rest.as_os_str().is_empty() => real,
        Ok(rest) => real.join(rest),
        Err(_) => place.to_owned(),
    });
    there.next().unwrap_or_else(|| place.to_owned())
}

pub(super) fn has_one_of(folder: &Path, others: &[PathBuf]) -> bool {
    let folder = real(folder);
    others.iter().any(|other| real(other).starts_with(&folder))
}

pub(super) fn last_change_ms(folder: &Path) -> std::io::Result<u64> {
    let mut newest = UNIX_EPOCH;
    let link_of_git = folder.join(".git");
    let mut waiting = vec![folder.to_owned()];
    while let Some(place) = waiting.pop() {
        newest = newest.max(place.symlink_metadata()?.modified()?);
        for entry in std::fs::read_dir(&place)? {
            let entry = entry?;
            let facts = entry.metadata()?;
            if facts.is_dir() {
                waiting.push(entry.path());
            } else if entry.path() != link_of_git {
                newest = newest.max(facts.modified()?);
            }
        }
    }
    let since = newest.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}
