use std::{
    fs,
    path::{Path, PathBuf},
};

const THERE: &str = "nessa-chats";

pub struct Handed {
    root: PathBuf,
}

impl Handed {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn on_a_box(home: &Path) -> Self {
        Self::new(home.join(THERE))
    }

    pub(super) fn name(chat: &str, trip: u32) -> String {
        format!("{chat}-{trip}")
    }

    pub(super) fn back(chat: &str) -> String {
        format!("{chat}-arrived")
    }

    pub(super) fn key(name: &str) -> String {
        format!("history-{name}")
    }

    pub(super) fn there(name: &str) -> String {
        format!("{THERE}/{name}")
    }

    pub(super) fn folder(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    pub(super) fn clear(&self, chat: &str, but: Option<&str>) {
        let Ok(folders) = fs::read_dir(&self.root) else {
            return;
        };
        for folder in folders.flatten() {
            let name = folder.file_name();
            let name = name.to_string_lossy();
            let is_kept = but.is_some_and(|but| name == but);
            if is_kept || !name.starts_with(&format!("{chat}-")) {
                continue;
            }
            if let Err(error) = fs::remove_dir_all(folder.path()) {
                tracing::warn!(%error, chat, "a carried copy of a chat's history is still kept");
            }
        }
    }
}
