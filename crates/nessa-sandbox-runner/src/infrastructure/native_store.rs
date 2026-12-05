use std::{
    fs, io,
    os::unix::fs::{chown, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

use glob::{MatchOptions, Pattern};
use nessa_agent_launch::spec::{
    codex_config_file, launch_spec, AgentLaunchSpec, LaunchAgent, Placeholder, CODEX_CONFIG_FILE,
};

use crate::domain::paths::RunnerPaths;

const MATCH: MatchOptions = MatchOptions {
    case_sensitive: true,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Ownership {
    Turn { uid: u32 },
    Unchanged,
}

pub fn agent_name(spec: &AgentLaunchSpec) -> String {
    serde_json::to_value(spec.agent)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| "agent".to_owned())
}

pub fn native_home(paths: &RunnerPaths, spec: &AgentLaunchSpec) -> PathBuf {
    paths.at(&spec.native_home.path)
}

fn patterns(spec: &AgentLaunchSpec) -> Vec<Pattern> {
    spec.copy_out
        .iter()
        .filter_map(|glob| Pattern::new(glob).ok())
        .collect()
}

fn kept_files(root: &Path, patterns: &[Pattern]) -> io::Result<Vec<PathBuf>> {
    let mut kept = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        let directory = root.join(&relative);
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            let child = relative.join(entry.file_name());
            let kind = fs::symlink_metadata(entry.path())?.file_type();
            if kind.is_dir() {
                pending.push(child);
            } else if kind.is_file()
                && patterns
                    .iter()
                    .any(|pattern| pattern.matches_path_with(&child, MATCH))
            {
                kept.push(child);
            }
        }
    }
    Ok(kept)
}

fn own(path: &Path, ownership: Ownership, mode: u32) -> io::Result<()> {
    if let Ownership::Turn { uid } = ownership {
        chown(path, Some(uid), Some(uid))?;
    }
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

fn make_parents(home: &Path, relative: &Path, ownership: Ownership) -> io::Result<()> {
    let mut at = home.to_path_buf();
    if let Some(parent) = relative.parent() {
        for part in parent.components() {
            at.push(part);
            if !at.exists() {
                fs::create_dir(&at)?;
                own(&at, ownership, 0o700)?;
            }
        }
    }
    Ok(())
}

pub fn copy_in(
    paths: &RunnerPaths,
    spec: &AgentLaunchSpec,
    ownership: Ownership,
    at: &dyn Fn(Placeholder) -> String,
) -> io::Result<()> {
    let home = native_home(paths, spec);
    recover(paths, spec)?;
    fs::create_dir_all(&home)?;
    match ownership {
        Ownership::Turn { uid } => {
            chown(&home, Some(0), Some(uid))?;
            fs::set_permissions(&home, fs::Permissions::from_mode(0o1770))?;
        }
        Ownership::Unchanged => fs::set_permissions(&home, fs::Permissions::from_mode(0o700))?,
    }
    let store = paths.native_store_of(&agent_name(spec));
    for relative in kept_files(&store, &patterns(spec))? {
        make_parents(&home, &relative, ownership)?;
        let target = home.join(&relative);
        fs::copy(store.join(&relative), &target)?;
        own(&target, ownership, 0o600)?;
    }
    if let Some(text) = codex_config_file(spec, at) {
        let file = home.join(CODEX_CONFIG_FILE);
        fs::write(&file, text)?;
        if matches!(ownership, Ownership::Turn { .. }) {
            chown(&file, Some(0), Some(0))?;
        }
        fs::set_permissions(&file, fs::Permissions::from_mode(0o444))?;
    }
    Ok(())
}

pub fn copy_out(paths: &RunnerPaths, spec: &AgentLaunchSpec) -> io::Result<()> {
    let home = native_home(paths, spec);
    let store = paths.native_store_of(&agent_name(spec));
    fs::create_dir_all(&store)?;
    fs::set_permissions(&store, fs::Permissions::from_mode(0o700))?;
    for relative in kept_files(&home, &patterns(spec))? {
        make_parents(&store, &relative, Ownership::Unchanged)?;
        let target = store.join(&relative);
        let staged = target.with_extension("nessa-copy");
        let mut source = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(home.join(&relative))?;
        let mut copy = fs::File::create(&staged)?;
        io::copy(&mut source, &mut copy)?;
        fs::set_permissions(&staged, fs::Permissions::from_mode(0o600))?;
        fs::rename(&staged, &target)?;
    }
    match fs::remove_dir_all(&home) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

pub fn recover(paths: &RunnerPaths, spec: &AgentLaunchSpec) -> io::Result<()> {
    if fs::symlink_metadata(native_home(paths, spec)).is_ok() {
        copy_out(paths, spec)?;
    }
    Ok(())
}

fn every_agent() -> [LaunchAgent; 2] {
    let all = [LaunchAgent::Claude, LaunchAgent::Codex];
    for agent in all {
        match agent {
            LaunchAgent::Claude | LaunchAgent::Codex => {}
        }
    }
    all
}

pub fn recover_all(paths: &RunnerPaths) -> io::Result<()> {
    for agent in every_agent() {
        recover(paths, &launch_spec(agent))?;
    }
    Ok(())
}
