use std::{
    fs, io,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use workspace_sdk::{
    domain::machines::MoveKey,
    moving::{Folder, IFolder},
};

const HOLD: &str = ".workspace-sdk/move";
const MOVES: &str = "moves";
const REPLACED: &str = "old";
const GIVEN_UP: &str = "given-up";
const NAMED: usize = 5;
const LONGEST: usize = 200;

pub(super) struct Leftovers {
    home: PathBuf,
    hold: PathBuf,
    beside: PathBuf,
}

impl Leftovers {
    pub fn of(home: &Path) -> Self {
        let mut name = home.file_name().unwrap_or_default().to_owned();
        name.push("-kept");
        Self {
            home: home.to_owned(),
            hold: home.join(HOLD),
            beside: home.with_file_name(name),
        }
    }

    pub fn given_up(&self, key: &str) -> io::Result<Option<PathBuf>> {
        let left = self.hold.join(MOVES).join(key).join(GIVEN_UP);
        let kept = self.beside.join(format!("{key}-{GIVEN_UP}"));
        if left.exists() {
            fs::create_dir_all(&self.beside)?;
            fs::rename(left, &kept)?;
        }
        Ok(kept.exists().then_some(kept))
    }

    pub async fn let_go(&self, folder: &Folder) -> Vec<String> {
        let mut told = Vec::new();
        let kept = match folder.kept().await {
            Ok(kept) => kept,
            Err(error) => {
                tracing::warn!(%error, "what a move replaced can't be listed");
                return told;
            }
        };
        for moving in kept {
            let key = moving.as_str();
            match self.given_up(key) {
                Ok(None) => {}
                Ok(Some(_)) => continue,
                Err(error) => {
                    tracing::warn!(%error, "what a given up move kept stays in the folder");
                    continue;
                }
            }
            let replaced = self.hold.join(MOVES).join(key).join(REPLACED);
            let aside = self.beside.join(key);
            let names = match set_aside(&replaced, &self.home, &aside) {
                Ok(names) => names,
                Err(error) => {
                    tracing::warn!(%error, "what a move replaced stays, since it can't be looked at");
                    continue;
                }
            };
            if !names.is_empty() {
                told.push(format!(
                    "No longer in this folder, but kept in {}: {}",
                    aside.display(),
                    some_of(&names)
                ));
            }
            if let Err(error) = folder.let_go(&moving).await {
                tracing::warn!(%error, "what a move replaced is still kept");
            }
        }
        told
    }

    pub fn clear_ledger(&self, key: &str) -> io::Result<()> {
        let left = match fs::read_dir(self.hold.join(MOVES)) {
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            moves => moves?.next().transpose()?,
        };
        if left.is_some() {
            fs::create_dir_all(&self.beside)?;
            return fs::rename(&self.hold, self.beside.join(format!("{key}-moves")));
        }
        match fs::remove_dir_all(&self.hold) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

pub(super) async fn let_go_there(folder: &dyn IFolder, done: &[&MoveKey]) {
    let kept = match folder.kept().await {
        Ok(kept) => kept,
        Err(error) => {
            tracing::warn!(%error, "what a move replaced there can't be listed");
            return;
        }
    };
    for moving in kept.iter().filter(|moving| done.contains(moving)) {
        if let Err(error) = folder.let_go(moving).await {
            tracing::warn!(%error, "what a move replaced there is still kept");
        }
    }
}

pub(super) fn some_of(names: &[String]) -> String {
    let named = names.iter().take(NAMED);
    let said = named
        .map(|name| match name.char_indices().nth(LONGEST) {
            Some((end, _)) => format!("{}…", &name[..end]),
            None => name.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ");
    match names.len().saturating_sub(NAMED) {
        0 => said,
        more => format!("{said} and {more} more"),
    }
}

fn set_aside(replaced: &Path, home: &Path, aside: &Path) -> io::Result<Vec<String>> {
    let mut kept = Vec::new();
    if !replaced.exists() {
        return Ok(kept);
    }
    let mut folders = vec![PathBuf::new()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(replaced.join(&folder))? {
            let entry = entry?;
            if entry.file_name() == ".git" {
                continue;
            }
            let path = folder.join(entry.file_name());
            let was_folder = entry.file_type()?.is_dir();
            let now = match fs::symlink_metadata(home.join(&path)) {
                Err(error) if error.kind() == ErrorKind::NotFound => None,
                now => Some(now?),
            };
            match now {
                Some(now) if was_folder && now.is_dir() => folders.push(path),
                Some(_) if !was_folder => {}
                _ => {
                    let to = aside.join(&path);
                    fs::create_dir_all(to.parent().unwrap_or(aside))?;
                    fs::rename(entry.path(), to)?;
                    kept.push(path.to_string_lossy().into_owned());
                }
            }
        }
    }
    Ok(kept)
}
