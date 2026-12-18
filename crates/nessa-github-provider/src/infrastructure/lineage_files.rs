use crate::application::ports::{Lineage, Placed, RecordUnavailable};
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const RECORD_LIMIT: u64 = 8192;

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Pair {
    handle: String,
    node: String,
}

pub struct LineageFiles {
    follow: PathBuf,
    current: PathBuf,
    places: PathBuf,
}

fn digest(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn read(path: &Path) -> Result<Option<Pair>, RecordUnavailable> {
    let file = match open(path, OpenMode::Read) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(RecordUnavailable),
    };
    let mut bytes = Vec::new();
    file.take(RECORD_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| RecordUnavailable)?;
    if bytes.len() as u64 > RECORD_LIMIT {
        return Err(RecordUnavailable);
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| RecordUnavailable)
}

fn write(directory: &Path, name: &str, pair: &Pair) -> Result<(), RecordUnavailable> {
    let path = directory.join(name);
    if read(&path)?.as_ref() == Some(pair) {
        return Ok(());
    }
    create_directory(directory).map_err(|_| RecordUnavailable)?;
    let bytes = serde_json::to_vec(pair).map_err(|_| RecordUnavailable)?;
    let mut file = PrivateTempFile::new_in(directory).map_err(|_| RecordUnavailable)?;
    file.as_file_mut()
        .write_all(&bytes)
        .map_err(|_| RecordUnavailable)?;
    file.as_file().sync_all().map_err(|_| RecordUnavailable)?;
    file.persist(&path).map_err(|_| RecordUnavailable)?;
    sync_directory(directory).map_err(|_| RecordUnavailable)
}

impl LineageFiles {
    pub fn new(data: &Path) -> std::io::Result<Self> {
        let root = data.join("lineage");
        let files = Self {
            follow: root.join("follow"),
            current: root.join("current"),
            places: root.join("places"),
        };
        for directory in [&files.follow, &files.current, &files.places] {
            create_directory(directory)?;
            PrivateTempFile::clear_stale(directory)?;
        }
        Ok(files)
    }

    fn repository(&self, repository: u64) -> PathBuf {
        self.places.join(repository.to_string())
    }
}

impl Lineage for LineageFiles {
    fn handle_of(&self, node: &str) -> Result<Option<String>, RecordUnavailable> {
        Ok(read(&self.follow.join(digest(node)))?
            .filter(|pair| pair.node == node)
            .map(|pair| pair.handle))
    }

    fn node_of(&self, handle: &str) -> Result<Option<String>, RecordUnavailable> {
        Ok(read(&self.current.join(digest(handle)))?
            .filter(|pair| pair.handle == handle)
            .map(|pair| pair.node))
    }

    fn follow(&self, node: &str, handle: &str) -> Result<(), RecordUnavailable> {
        let pair = Pair {
            handle: handle.to_owned(),
            node: node.to_owned(),
        };
        write(&self.current, &digest(handle), &pair)?;
        write(&self.follow, &digest(node), &pair)
    }

    fn place(&self, repository: u64, placed: &Placed) -> Result<(), RecordUnavailable> {
        write(
            &self.repository(repository),
            &placed.number.to_string(),
            &Pair {
                handle: placed.handle.clone(),
                node: placed.node.clone(),
            },
        )
    }

    fn repositories(&self) -> Result<Vec<u64>, RecordUnavailable> {
        let entries = std::fs::read_dir(&self.places).map_err(|_| RecordUnavailable)?;
        let mut repositories = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|_| RecordUnavailable)?;
            if let Some(repository) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<u64>().ok())
            {
                repositories.push(repository);
            }
        }
        repositories.sort_unstable();
        Ok(repositories)
    }

    fn placed(&self, repository: u64) -> Result<Vec<Placed>, RecordUnavailable> {
        let directory = self.repository(repository);
        let entries = match std::fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(RecordUnavailable),
        };
        let mut placed = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|_| RecordUnavailable)?;
            let Some(number) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<u64>().ok())
                .filter(|number| *number > 0)
            else {
                continue;
            };
            if let Some(pair) = read(&entry.path())? {
                placed.push(Placed {
                    number,
                    handle: pair.handle,
                    node: pair.node,
                });
            }
        }
        placed.sort_by_key(|placed| std::cmp::Reverse(placed.number));
        Ok(placed)
    }

    fn unplace(&self, repository: u64, number: u64) -> Result<(), RecordUnavailable> {
        let directory = self.repository(repository);
        match std::fs::remove_file(directory.join(number.to_string())) {
            Ok(()) => sync_directory(&directory).map_err(|_| RecordUnavailable),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(RecordUnavailable),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_followed_node_names_its_first_handle_and_places_list_newest_first() {
        let data = tempfile::tempdir().unwrap();
        let lineage = LineageFiles::new(data.path()).unwrap();
        assert_eq!(lineage.handle_of("I_2"), Ok(None));
        assert_eq!(lineage.node_of("I_1"), Ok(None));
        lineage.follow("I_2", "I_1").unwrap();
        assert_eq!(lineage.handle_of("I_2"), Ok(Some("I_1".into())));
        assert_eq!(lineage.node_of("I_1"), Ok(Some("I_2".into())));
        for number in [3, 12] {
            lineage
                .place(
                    7,
                    &Placed {
                        number,
                        handle: format!("H_{number}"),
                        node: format!("I_{number}"),
                    },
                )
                .unwrap();
        }
        let numbers: Vec<u64> = lineage
            .placed(7)
            .unwrap()
            .iter()
            .map(|p| p.number)
            .collect();
        assert_eq!(numbers, vec![12, 3]);
        lineage.unplace(7, 12).unwrap();
        lineage.unplace(7, 12).unwrap();
        assert_eq!(lineage.placed(7).unwrap().len(), 1);
        assert_eq!(lineage.placed(8), Ok(Vec::new()));
    }
}
