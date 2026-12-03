//! [`SshHosts`] from the person's `~/.ssh/config` (and the files it
//! includes); what a name resolves to is `ssh -G`'s answer.
use crate::host_client::application::SshHosts;
use crate::host_client::domain::{config_hosts, ConfigLine};
use nessa_ssh_forward::domain::SshAlias;
use nessa_ssh_forward::infrastructure::{resolve, SshProgram};
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 8;
const MAX_FILES: usize = 256;

pub struct ConfigSshHosts {
    pub home: PathBuf,
    pub program: SshProgram,
}

/// Whether `name` matches `pattern`, where `*` stands for any run of
/// characters and `?` for one.
fn matches(pattern: &[u8], name: &[u8]) -> bool {
    match (pattern.first(), name.first()) {
        (None, None) => true,
        (Some(b'*'), _) => {
            matches(&pattern[1..], name) || (!name.is_empty() && matches(pattern, &name[1..]))
        }
        (Some(b'?'), Some(_)) => matches(&pattern[1..], &name[1..]),
        (Some(a), Some(b)) if a == b => matches(&pattern[1..], &name[1..]),
        _ => false,
    }
}

impl ConfigSshHosts {
    fn expand(&self, argument: &str) -> Vec<PathBuf> {
        let path = if let Some(rest) = argument.strip_prefix("~/") {
            self.home.join(rest)
        } else if Path::new(argument).is_absolute() {
            PathBuf::from(argument)
        } else {
            self.home.join(".ssh").join(argument)
        };
        let Some(file) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            return Vec::new();
        };
        if !file.contains(['*', '?']) {
            return vec![path];
        }
        let Some(parent) = path.parent() else {
            return Vec::new();
        };
        let mut found: Vec<PathBuf> = std::fs::read_dir(parent)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|candidate| {
                        candidate.file_name().is_some_and(|name| {
                            matches(file.as_bytes(), name.to_string_lossy().as_bytes())
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        found.sort();
        found
    }

    fn read(&self, file: &Path, depth: usize, seen: &mut Vec<PathBuf>, names: &mut Vec<String>) {
        if depth > MAX_DEPTH || seen.len() >= MAX_FILES || seen.iter().any(|one| one == file) {
            return;
        }
        seen.push(file.to_path_buf());
        let Ok(text) = std::fs::read_to_string(file) else {
            return;
        };
        for line in config_hosts(&text) {
            match line {
                ConfigLine::Hosts(hosts) => {
                    for host in hosts {
                        if SshAlias::parse(&host).is_ok() && !names.contains(&host) {
                            names.push(host);
                        }
                    }
                }
                ConfigLine::Include(arguments) => {
                    for argument in arguments {
                        for included in self.expand(&argument) {
                            self.read(&included, depth + 1, seen, names);
                        }
                    }
                }
            }
        }
    }
}

impl SshHosts for ConfigSshHosts {
    fn names(&self) -> Vec<String> {
        let mut names = Vec::new();
        self.read(
            &self.home.join(".ssh/config"),
            0,
            &mut Vec::new(),
            &mut names,
        );
        names
    }

    fn resolve(&self, alias: &str) -> Result<String, String> {
        let alias =
            SshAlias::parse(alias).map_err(|_| format!("{alias:?} is not an ssh host name"))?;
        let resolved = resolve(&self.program, &alias).map_err(|failure| failure.to_string())?;
        Ok(format!(
            "{}@{}:{}",
            resolved.user, resolved.hostname, resolved.port
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn included_files_and_globs_are_followed_once() {
        let home = tempfile::tempdir().unwrap();
        let ssh = home.path().join(".ssh");
        std::fs::create_dir_all(ssh.join("config.d")).unwrap();
        std::fs::write(
            ssh.join("config"),
            "Include config.d/*.conf\nHost box web-1 *.corp !bad\n  HostName 10.0.0.1\nInclude config\n",
        )
        .unwrap();
        std::fs::write(ssh.join("config.d/a.conf"), "Host alpha\n").unwrap();
        std::fs::write(ssh.join("config.d/b.txt"), "Host skipped\n").unwrap();
        let hosts = ConfigSshHosts {
            home: home.path().to_path_buf(),
            program: SshProgram {
                program: "ssh".into(),
                path: None,
            },
        };
        assert_eq!(hosts.names(), ["alpha", "box", "web-1"]);
    }

    #[test]
    fn patterns_match_like_ssh() {
        assert!(matches(b"*.conf", b"a.conf"));
        assert!(!matches(b"*.conf", b"a.txt"));
        assert!(matches(b"h?st", b"host"));
    }
}
