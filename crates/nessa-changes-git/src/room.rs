#![allow(clippy::disallowed_types)]

use crate::reader::{trimmed, Git};
use nessa_changes::application::{RepositoryRoot, SourceError};
use nessa_changes::domain::ObjectFormat;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

const HOW_FILES_ARE_READ: [&str; 6] = [
    "core.filemode",
    "core.symlinks",
    "core.ignorecase",
    "core.precomposeunicode",
    "core.longpaths",
    "core.excludesfile",
];

pub(crate) struct Room<'a> {
    git: &'a Git,
    repository: &'a RepositoryRoot,
    place: TempDir,
    objects: PathBuf,
    settings: Vec<(String, String)>,
    pub own: PathBuf,
}

impl<'a> Room<'a> {
    pub fn of(git: &'a Git, repository: &'a RepositoryRoot) -> Result<Self, SourceError> {
        let at = |what: &[&str]| -> Result<PathBuf, SourceError> {
            let said = git.says(
                git.command(&repository.root, Some(repository.format))
                    .args(["rev-parse", "--path-format=absolute"])
                    .args(what),
            )?;
            Ok(PathBuf::from(trimmed(&said)))
        };
        let place = tempfile::tempdir().map_err(went_wrong)?;
        for folder in ["refs", "objects", "info"] {
            std::fs::create_dir(place.path().join(folder)).map_err(went_wrong)?;
        }
        let (version, format) = match repository.format {
            ObjectFormat::Sha1 => (0, ""),
            ObjectFormat::Sha256 => (1, "[extensions]\n\tobjectFormat = sha256\n"),
        };
        let config = format!("[core]\n\trepositoryformatversion = {version}\n{format}");
        let files = [
            ("HEAD", "ref: refs/heads/none\n"),
            ("config", &config),
            ("none", ""),
        ];
        for (name, text) in files {
            std::fs::write(place.path().join(name), text).map_err(went_wrong)?;
        }
        let excludes = at(&["--git-path", "info/exclude"])?;
        if excludes.is_file() {
            std::fs::copy(excludes, place.path().join("info/exclude")).map_err(went_wrong)?;
        }
        let mut settings = git.settings(repository)?;
        settings.retain(|(key, _)| HOW_FILES_ARE_READ.contains(&key.as_str()));
        Ok(Self {
            git,
            repository,
            objects: at(&["--git-path", "objects"])?,
            own: at(&["--git-dir"])?,
            place,
            settings,
        })
    }

    pub fn command(&self, index: &Path) -> Command {
        let repository = self.repository;
        let mut command = self.git.command(&repository.root, Some(repository.format));
        command
            .env("GIT_DIR", self.place.path())
            .env("GIT_WORK_TREE", &repository.root)
            .env("GIT_OBJECT_DIRECTORY", &self.objects)
            .env("GIT_CONFIG_GLOBAL", self.place.path().join("none"))
            .env("GIT_INDEX_FILE", index);
        for (key, value) in &self.settings {
            command.arg("-c").arg(format!("{key}={value}"));
        }
        command
    }
}

fn went_wrong(error: std::io::Error) -> SourceError {
    SourceError::GitFailed(error.to_string())
}
