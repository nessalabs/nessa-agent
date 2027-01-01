use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, ErrorKind, Read};
use std::path::Path;

use nessa_definitions::domain::Origin;
use serde::Deserialize;
use serde_json::Value;

const MOST_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Deserialize)]
struct Record {
    skills: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Install {
    source: String,
    source_type: String,
    install_mode: Option<String>,
}

pub struct Origins(BTreeMap<String, Origin>);

impl Origins {
    pub fn of(&self, folder: &str) -> Option<&Origin> {
        let by_written_name = || {
            let mut all = self.0.iter();
            all.find_map(|(name, origin)| (folder_of(name) == folder).then_some(origin))
        };
        self.0.get(folder).or_else(by_written_name)
    }
}

fn folder_of(name: &str) -> String {
    let mut folder = String::new();
    for each in name.to_lowercase().chars() {
        if each.is_ascii_alphanumeric() || "._".contains(each) {
            folder.push(each);
        } else if !folder.ends_with('-') {
            folder.push('-');
        }
    }
    folder.trim_matches(['.', '-']).to_owned()
}

pub fn origins(record: &Path) -> Origins {
    match read(record) {
        Ok(origins) => Origins(origins),
        Err(why) => {
            if why.kind() != ErrorKind::NotFound {
                tracing::warn!(%why, "the record of installed skills could not be read");
            }
            Origins(BTreeMap::new())
        }
    }
}

fn read(record: &Path) -> io::Result<BTreeMap<String, Origin>> {
    let about = std::fs::metadata(record)?;
    if !about.is_file() || about.len() > MOST_BYTES {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut text = String::new();
    File::open(record)?
        .take(MOST_BYTES)
        .read_to_string(&mut text)?;
    let record: Record = serde_json::from_str(&text)?;
    let skills = record.skills.into_iter();
    Ok(skills
        .filter_map(|(name, install)| {
            let install: Install = serde_json::from_value(install).ok()?;
            let is_copied = install.install_mode.as_deref() == Some("copy");
            if install.source_type == "local" || is_copied {
                return None;
            }
            Some((name, Origin::read(&install.source)?))
        })
        .collect())
}
