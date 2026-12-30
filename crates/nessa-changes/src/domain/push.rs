use super::blob::ObjectId;
use nessa_types::hidden_text::hidden_character;

pub const MAX_PUSHED_COMMITS: usize = 20;
pub const MAX_COMMIT_TITLE_CHARS: usize = 200;

const FLAGS_THAT_KEEP_THE_MEANING: [&str; 17] = [
    "-u",
    "--set-upstream",
    "-v",
    "--verbose",
    "-q",
    "--quiet",
    "--progress",
    "--no-progress",
    "--porcelain",
    "-f",
    "--force",
    "--force-with-lease",
    "--force-if-includes",
    "--verify",
    "--no-verify",
    "--atomic",
    "--thin",
];

const FLAGS_THAT_FORCE: [&str; 4] = ["-f", "--force", "--force-with-lease", "--force-if-includes"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushSource {
    Head,
    Branch(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushDestination {
    Branch(String),
    BranchOrTag(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushCommand {
    AsConfigured {
        remote: Option<String>,
    },
    Named {
        remote: String,
        from: PushSource,
        to: Option<PushDestination>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushedCommit {
    pub id: ObjectId,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Push {
    pub remote: String,
    pub branch: String,
    pub commits: Vec<PushedCommit>,
    pub more: u64,
}

impl PushCommand {
    pub fn read(argv: &[String]) -> Option<Self> {
        let [program, subcommand, rest @ ..] = argv else {
            return None;
        };
        if program.rsplit('/').next() != Some("git") || subcommand != "push" {
            return None;
        }
        let mut named = Vec::new();
        for word in rest {
            if !word.starts_with('-') {
                named.push(word.as_str());
            } else if !FLAGS_THAT_KEEP_THE_MEANING.contains(&word.as_str()) {
                return None;
            }
        }
        match named.as_slice() {
            [] => Some(Self::AsConfigured { remote: None }),
            [remote] => Some(Self::AsConfigured {
                remote: Some((*remote).to_owned()),
            }),
            [remote, refspec] => {
                let refspec = refspec.strip_prefix('+').unwrap_or(refspec);
                let (from, to) = match refspec.split_once(':') {
                    Some((from, to)) => (from, Some(PushDestination::read(to)?)),
                    None => (refspec, None),
                };
                let from = match from {
                    "HEAD" => PushSource::Head,
                    named => PushSource::Branch(branch_name(named)?),
                };
                Some(Self::Named {
                    remote: (*remote).to_owned(),
                    from,
                    to,
                })
            }
            _ => None,
        }
    }
}

pub fn forces_push(argv: &[String]) -> bool {
    argv.iter()
        .any(|word| word.starts_with('+') || FLAGS_THAT_FORCE.contains(&word.as_str()))
}

impl PushDestination {
    fn read(name: &str) -> Option<Self> {
        let branch = branch_name(name)?;
        Some(match name == branch {
            true => Self::BranchOrTag(branch),
            false => Self::Branch(branch),
        })
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Branch(name) | Self::BranchOrTag(name) => name,
        }
    }
}

impl PushedCommit {
    pub fn new(id: ObjectId, title: &str) -> Self {
        let shown = title.chars().map(|character| match character {
            hidden if hidden_character(hidden) => char::REPLACEMENT_CHARACTER,
            seen => seen,
        });
        Self {
            id,
            title: shown.take(MAX_COMMIT_TITLE_CHARS).collect(),
        }
    }
}

fn of_remote<'a>(key: &'a str, remote: &str) -> Option<&'a str> {
    key.strip_prefix("remote.")?
        .strip_prefix(remote)?
        .strip_prefix('.')
}

pub fn keeps_branches_under_their_names(settings: &[(String, String)], remote: &str) -> bool {
    let kept = format!("refs/remotes/{remote}/");
    let is_plain = |fetched: &str| {
        let fetched = fetched.strip_prefix('+').unwrap_or(fetched);
        let sides = fetched.split_once(':').and_then(|(there, here)| {
            Some((
                there.strip_prefix("refs/heads/")?,
                here.strip_prefix(&kept)?,
            ))
        });
        sides.is_some_and(|(there, here)| there == here)
    };
    let mut fetched = settings
        .iter()
        .filter(|(key, _)| of_remote(key, remote) == Some("fetch"))
        .map(|(_, fetched)| fetched.as_str())
        .filter(|fetched| !fetched.ends_with(":refs/tags/*"))
        .peekable();
    fetched.peek().is_some() && fetched.all(is_plain)
}

pub fn sends_only_what_is_named(settings: &[(String, String)], remote: &str) -> bool {
    let is_on = |value: &str| !matches!(value, "false" | "no" | "off" | "0");
    settings.iter().all(
        |(key, value)| match (key.as_str(), of_remote(key, remote)) {
            (_, Some("push" | "pushurl")) => false,
            (_, Some("mirror")) => !is_on(value),
            ("push.default", _) => value != "matching",
            ("push.followtags" | "submodule.recurse", _) => !is_on(value),
            ("push.recursesubmodules", _) => matches!(value.as_str(), "check" | "no" | "false"),
            _ => true,
        },
    )
}

fn branch_name(name: &str) -> Option<String> {
    let name = name.strip_prefix("refs/heads/").unwrap_or(name);
    let is_branch = !name.is_empty()
        && !name.starts_with(['-', '/'])
        && !name.starts_with("refs/")
        && !name.contains(':')
        && !name.contains("..")
        && name != "@"
        && name != "HEAD";
    (is_branch && !name.contains(hidden_character)).then(|| name.to_owned())
}

#[cfg(test)]
#[path = "../../tests/domain/push.rs"]
mod tests;
