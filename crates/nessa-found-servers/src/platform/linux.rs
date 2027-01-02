use std::fs;
use std::path::{Path, PathBuf};

use super::by_proc::{seen_by, System};
use crate::mine::Seen;

const PROC: &str = "/proc";

struct ThisLinux;

impl System for ThisLinux {
    fn read(&self, file: &str) -> Option<Vec<u8>> {
        fs::read(Path::new(PROC).join(file)).ok()
    }

    fn names(&self, folder: &str) -> Option<Vec<String>> {
        let all = fs::read_dir(Path::new(PROC).join(folder)).ok()?.flatten();
        Some(
            all.filter_map(|one| one.file_name().into_string().ok())
                .collect(),
        )
    }

    fn link(&self, file: &str) -> Option<PathBuf> {
        fs::read_link(Path::new(PROC).join(file)).ok()
    }
}

pub(crate) fn seen(folder: &Path) -> Option<Seen> {
    seen_by(&ThisLinux, folder)
}
