use nessa_local_storage::open_in_folder;
use std::fs;
use std::io::Read;
use std::path::Path;

pub const MOST_NAMES: usize = 20_000;
const PASSED_OVER: [&str; 5] = ["node_modules", "target", "vendor", "dist", "build"];
const NESSAS_SECRETS: &str = "auth/secrets.sqlite3";
const NESSAS_CHATS: &str = "conversations";

pub fn is_among_nessas_own(folder: &Path, path: &str) -> bool {
    let mut above = Path::new(path).ancestors().skip(1);
    above.any(|at| is_nessas_own(&folder.join(at)))
}

fn is_nessas_own(folder: &Path) -> bool {
    folder.join(NESSAS_SECRETS).is_file() && folder.join(NESSAS_CHATS).is_dir()
}

pub fn files(folder: &Path, deep: usize, wanted: impl Fn(&str) -> bool) -> (Vec<String>, bool) {
    let mut left = Some(MOST_NAMES);
    let mut found = Vec::new();
    let mut level = vec![String::new()];
    for _ in 0..=deep {
        let mut below = Vec::new();
        for at in level {
            let here = folder.join(&at);
            if is_nessas_own(&here) {
                continue;
            }
            for (name, is_folder) in names(&here, &mut left) {
                if !is_folder {
                    if wanted(&name) {
                        found.push(format!("{at}{name}"));
                    }
                } else if !name.starts_with('.') && !PASSED_OVER.contains(&name.as_str()) {
                    below.push(format!("{at}{name}/"));
                }
            }
        }
        level = below;
    }
    (found, left.is_some())
}

pub fn text(folder: &Path, path: &str, most: u64) -> Option<String> {
    let file = open_in_folder(folder, Path::new(path)).ok()?;
    let facts = file.metadata().ok()?;
    if !facts.is_file() || facts.len() > most {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(most + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > most {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn names(folder: &Path, left: &mut Option<usize>) -> Vec<(String, bool)> {
    let Some(most) = *left else {
        return Vec::new();
    };
    let mut seen = 0;
    let mut names: Vec<(String, bool)> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .take(most + 1)
        .inspect(|_| seen += 1)
        .flatten()
        .filter_map(|entry| {
            let kind = entry.file_type().ok()?;
            let name = entry.file_name().into_string().ok()?;
            (kind.is_file() || kind.is_dir()).then_some((name, kind.is_dir()))
        })
        .collect();
    *left = most.checked_sub(seen);
    names.sort();
    names
}
