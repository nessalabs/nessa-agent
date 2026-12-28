use super::path::RepoPath;

pub const MAX_SEARCH_WORDS: usize = 16;
pub const MAX_SHOWN_LINE_CHARS: usize = 240;
const SHOWN_BEFORE_WORD_CHARS: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderPath(Option<RepoPath>);

impl FolderPath {
    pub fn parse(text: &str) -> Option<Self> {
        if text.is_empty() {
            return Some(Self(None));
        }
        let path = RepoPath::parse(text)?;
        let hidden = path.parts().any(is_repository_data);
        (!hidden).then_some(Self(Some(path)))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_ref().map_or("", RepoPath::as_str)
    }

    pub fn is_whole_folder(&self) -> bool {
        self.0.is_none()
    }

    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.0.iter().flat_map(RepoPath::parts)
    }

    pub fn child(&self, name: &str) -> Option<String> {
        let path = match &self.0 {
            None => name.to_owned(),
            Some(path) => format!("{path}/{name}"),
        };
        Self::parse(&path).map(|_| path)
    }
}

pub fn is_repository_data(name: &str) -> bool {
    name.eq_ignore_ascii_case(".git")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryKind {
    Folder,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct EntryPlace {
    kind: EntryKind,
    folded: String,
    name: String,
}

impl EntryPlace {
    pub fn new(kind: EntryKind, name: &str) -> Self {
        Self {
            kind,
            folded: name.to_lowercase(),
            name: name.to_owned(),
        }
    }

    pub fn from_cursor(folder: &FolderPath, cursor: &str) -> Option<Self> {
        let (kind, path) = match cursor.strip_suffix('/') {
            Some(path) => (EntryKind::Folder, path),
            None => (EntryKind::File, cursor),
        };
        let path = RepoPath::parse(path)?;
        let (parent, name) = path
            .as_str()
            .rsplit_once('/')
            .unwrap_or(("", path.as_str()));
        (parent == folder.as_str()).then(|| Self::new(kind, name))
    }
}

pub fn cursor_after(kind: EntryKind, path: &str) -> String {
    match kind {
        EntryKind::Folder => format!("{path}/"),
        EntryKind::File => path.to_owned(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchWords {
    typed: Vec<String>,
    folded: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NameMatch {
    WholeName,
    NameStart,
    InName,
    InPath,
}

impl SearchWords {
    pub fn parse(text: &str) -> Option<Self> {
        if text.contains('\0') {
            return None;
        }
        let typed: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        let folded = typed.iter().map(|word| word.to_lowercase()).collect();
        (1..=MAX_SEARCH_WORDS)
            .contains(&typed.len())
            .then_some(Self { typed, folded })
    }

    pub fn typed(&self) -> &[String] {
        &self.typed
    }

    pub fn name_match(&self, path: &str) -> Option<NameMatch> {
        let path = path.to_lowercase();
        if !self.folded.iter().all(|word| path.contains(word.as_str())) {
            return None;
        }
        let name = path.rsplit('/').next().unwrap_or(&path);
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        Some(match self.folded.as_slice() {
            [word] if name == word || stem == word => NameMatch::WholeName,
            words if words.iter().all(|word| name.contains(word.as_str())) => {
                if name.starts_with(words[0].as_str()) {
                    NameMatch::NameStart
                } else {
                    NameMatch::InName
                }
            }
            _ => NameMatch::InPath,
        })
    }

    pub fn shown(&self, line: &str) -> String {
        let line = line.trim();
        let folded: String = line.chars().map(folded).collect();
        let first = self
            .typed
            .iter()
            .filter_map(|word| folded.find(&word.chars().map(self::folded).collect::<String>()))
            .min()
            .unwrap_or(0);
        let before = folded[..first].chars().count();
        let length = line.chars().count();
        let from = if before < MAX_SHOWN_LINE_CHARS / 2 || length <= MAX_SHOWN_LINE_CHARS {
            0
        } else {
            before - SHOWN_BEFORE_WORD_CHARS
        };
        line.chars().skip(from).take(MAX_SHOWN_LINE_CHARS).collect()
    }
}

fn folded(letter: char) -> char {
    letter.to_lowercase().next().unwrap_or(letter)
}

pub fn github_repository(address: &str) -> Option<String> {
    let address = address.trim();
    let rest = match address.split_once("://") {
        Some((scheme, rest)) => {
            if !["https", "http", "ssh", "git"].contains(&scheme.to_ascii_lowercase().as_str()) {
                return None;
            }
            let (host, path) = rest.split_once('/')?;
            on_github(host).then_some(path)?
        }
        None => {
            let (host, path) = address.split_once(':')?;
            on_github(host).then_some(path)?
        }
    };
    let path = rest.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    (!name.contains('/')).then(|| format!("{owner}/{name}"))
}

fn on_github(host: &str) -> bool {
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host).to_ascii_lowercase();
    ["github.com", "www.github.com", "ssh.github.com"].contains(&host.as_str())
}

#[cfg(test)]
#[path = "../../tests/domain/project_folder.rs"]
mod tests;
