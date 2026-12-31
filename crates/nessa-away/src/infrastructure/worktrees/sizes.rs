use std::{collections::HashMap, os::unix::fs::MetadataExt, path::Path};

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
