use nessa_conversation::desktop_runtime::application::ConversationData;
use std::{io::ErrorKind, path::PathBuf};

pub struct ConversationDirectory(PathBuf);

impl ConversationDirectory {
    pub fn new(root: PathBuf) -> Self {
        Self(root)
    }
}

impl ConversationData for ConversationDirectory {
    fn missing(&self) -> bool {
        matches!(
            std::fs::symlink_metadata(&self.0),
            Err(error) if error.kind() == ErrorKind::NotFound
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_absent_root_is_missing() {
        let namespace = tempfile::tempdir().unwrap();
        let root = namespace.path().join("conversations");
        std::fs::create_dir(&root).unwrap();
        let data = ConversationDirectory::new(root.clone());
        assert!(!data.missing());
        std::fs::remove_dir(&root).unwrap();
        assert!(data.missing());
    }
}
