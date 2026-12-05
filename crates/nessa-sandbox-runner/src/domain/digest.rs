use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
}

impl EntryKind {
    fn word(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Directory => "dir",
            Self::Symlink => "symlink",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TreeEntry {
    pub path: String,
    pub kind: EntryKind,
    pub mode: u32,
    pub content: Option<[u8; 32]>,
}

impl TreeEntry {
    pub fn line(&self) -> Vec<u8> {
        let mut line = Vec::with_capacity(self.path.len() + 80);
        line.extend_from_slice(self.path.as_bytes());
        line.push(0);
        line.extend_from_slice(self.kind.word().as_bytes());
        line.push(0);
        line.extend_from_slice(format!("{:o}", self.mode & 0o7777).as_bytes());
        line.push(0);
        if let Some(content) = self.content {
            line.extend_from_slice(hex::encode(content).as_bytes());
        }
        line.push(b'\n');
        line
    }
}

pub fn tree_digest(mut entries: Vec<TreeEntry>) -> [u8; 32] {
    entries.sort_by(|left, right| left.path.as_bytes().cmp(right.path.as_bytes()));
    let mut hasher = Sha256::new();
    for entry in &entries {
        hasher.update(entry.line());
    }
    hasher.finalize().into()
}
