const MOST_BYTES_OF_A_LIST: usize = 3 * 1024;
const NONE_NOW: &str = "What Nessa said before about SQLite data in this worktree no longer holds: it has no copies here now.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingDatabase {
    InUse,
    TooLarge,
    TooSlow,
    NoRoom,
    NotIgnored,
    NotLookedFor,
    Address,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatDatabases {
    pub own: Vec<String>,
    pub missing: Vec<(String, MissingDatabase)>,
    pub is_all: bool,
}

impl ChatDatabases {
    pub fn told_after(&self, told: Option<&str>) -> Option<String> {
        self.told().or_else(|| told.map(|_| NONE_NOW.to_owned()))
    }

    pub fn told(&self) -> Option<String> {
        let mut parts = Vec::new();
        if !self.own.is_empty() {
            let named = self.own.iter().map(|path| format!("`{path}`"));
            let (named, more) = within(named, ", ");
            let named = match (named.is_empty(), more) {
                (_, 0) => named,
                (true, _) => format!("{more} files"),
                (false, _) => format!("{named} and {more} more"),
            };
            parts.push(format!(
                "This worktree has its own copy of the project's SQLite data: {named}. Change it as you need. The project's own data and other chats don't see that. Never commit the `-wal`, `-shm` or `-journal` files beside it."
            ));
        }
        let missing = self
            .missing
            .iter()
            .map(|(path, why)| format!("`{path}` has no copy here: {}.", why.words()));
        let (missing, more) = within(missing, "\n");
        if !missing.is_empty() {
            parts.push(missing);
        }
        if more > 0 {
            parts.push(format!("{more} more have no copy here."));
        }
        if !self.is_all {
            parts.push(
                "Nessa could not look at all of the project's files, so more SQLite data may be missing here.".into(),
            );
        }
        if !self.missing.is_empty() || !self.is_all {
            parts.push(
                "Don't open the project's own file instead. Make an empty database the way the project does when that is enough, and tell the person when their data is needed.".into(),
            );
        }
        (!parts.is_empty()).then(|| parts.join("\n"))
    }
}

fn within(parts: impl Iterator<Item = String>, between: &str) -> (String, usize) {
    let mut text = String::new();
    let mut more = 0;
    for part in parts {
        if text.len() + between.len() + part.len() > MOST_BYTES_OF_A_LIST {
            more += 1;
            continue;
        }
        if !text.is_empty() {
            text.push_str(between);
        }
        text.push_str(&part);
    }
    (text, more)
}

impl MissingDatabase {
    fn words(self) -> &'static str {
        match self {
            Self::InUse => "another program kept it locked",
            Self::TooLarge => "it is larger than Nessa copies",
            Self::TooSlow => "copying it took too long",
            Self::NoRoom => "the disk is full",
            Self::NotIgnored => {
                "Git doesn't ignore it, so a copy would be added with this chat's work"
            }
            Self::NotLookedFor => "it is in a place where Nessa doesn't look for data",
            Self::Address => {
                "it names the project's own data in a way Nessa can't change for this worktree"
            }
            Self::Failed => "it could not be read",
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/chat_databases.rs"]
mod tests;
