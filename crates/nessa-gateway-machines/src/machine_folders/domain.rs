use std::path::{Component, Path, PathBuf, Prefix};

pub const MAX_PLACES: usize = 4;
pub const MAX_NAME_LETTERS: usize = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderRefusal {
    Missing,
    NotAFolder,
    Denied,
    Exists,
    NameRefused,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WholePath(PathBuf);

impl WholePath {
    pub fn new(path: &str) -> Option<Self> {
        let path = Path::new(path);
        let leads_elsewhere = path.components().any(|part| match part {
            Component::Prefix(of) => !matches!(of.kind(), Prefix::Disk(_)),
            part => matches!(part, Component::ParentDir),
        });
        (path.is_absolute() && !leads_elsewhere).then(|| Self(path.components().collect()))
    }

    pub fn as_path(&self) -> &Path {
        &self.0
    }

    pub fn join(&self, name: &str) -> Self {
        Self(self.0.join(name))
    }

    pub fn text(&self) -> Option<&str> {
        self.0.to_str()
    }

    pub fn name(&self) -> Option<&str> {
        match self.0.file_name() {
            Some(name) => name.to_str(),
            None => self.text(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderName(String);

impl FolderName {
    pub fn new(name: &str) -> Option<Self> {
        let leads_elsewhere = |letter: char| matches!(letter, '/' | '\\' | ':');
        let refused = name.is_empty()
            || name.chars().count() > MAX_NAME_LETTERS
            || name.trim() != name
            || is_hidden(name)
            || name
                .chars()
                .any(|letter| letter.is_control() || leads_elsewhere(letter));
        (!refused).then(|| Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

pub fn holds_packages(name: &str) -> bool {
    matches!(name, "node_modules" | "target" | "Library")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
    pub link: bool,
    pub repository: bool,
    pub changed_at_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceKind {
    Home,
    Desktop,
    Documents,
    Downloads,
}

pub const PLACES: [(PlaceKind, Option<&str>); MAX_PLACES] = [
    (PlaceKind::Home, None),
    (PlaceKind::Desktop, Some("Desktop")),
    (PlaceKind::Documents, Some("Documents")),
    (PlaceKind::Downloads, Some("Downloads")),
];

#[cfg(test)]
mod tests {
    use super::FolderName;
    #[cfg(unix)]
    use super::WholePath;

    #[test]
    fn a_name_that_leads_elsewhere_or_hides_is_refused() {
        for name in [
            "", " ", "a ", ".", "..", ".git", "a/b", "a\\b", "a:b", "a\nb",
        ] {
            assert_eq!(FolderName::new(name), None, "{name:?}");
        }
        assert!(FolderName::new(&"a".repeat(256)).is_none());
        assert!(FolderName::new(&"年".repeat(255)).is_some());
        for name in ["New folder", "a.b", "été", "2026"] {
            assert!(FolderName::new(name).is_some(), "{name:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_whole_path_is_absolute_and_never_steps_back() {
        assert_eq!(WholePath::new("a/b"), None);
        assert_eq!(WholePath::new("/a/../b"), None);
        let path = WholePath::new("/a//b/./c/").unwrap();
        assert_eq!(path.text(), Some("/a/b/c"));
        assert_eq!(path.name(), Some("c"));
        assert_eq!(WholePath::new("/").unwrap().name(), Some("/"));
    }
}
