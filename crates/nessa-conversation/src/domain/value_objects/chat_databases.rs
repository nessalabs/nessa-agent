const MOST_BYTES_OF_A_LIST: usize = 2_300;
const NONE_NOW: &str = "What Nessa said before about databases in this worktree no longer holds: it has no copies here now.";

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
    ServerOff,
    NotAllowed,
    NoProgram,
    Shared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DatabaseSetBack {
    pub times: u32,
    pub is_over: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatDatabase {
    pub path: String,
    pub source: Option<String>,
    pub missing: Option<MissingDatabase>,
    pub can_be_set_back: bool,
    pub set_back: Option<DatabaseSetBack>,
    pub is_on_a_server: bool,
    pub name_there: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatDatabases {
    pub items: Vec<ChatDatabase>,
    pub is_all: bool,
}

impl ChatDatabases {
    pub fn told_after(&self, told: Option<&str>) -> Option<String> {
        self.told().or_else(|| told.map(|_| NONE_NOW.to_owned()))
    }

    pub fn told(&self) -> Option<String> {
        let mut parts = Vec::new();
        let own = self.items.iter().filter(|one| one.missing.is_none());
        let on_servers = own.clone().filter(|one| one.is_on_a_server);
        let own = own.filter(|one| !one.is_on_a_server);
        let (named, more) = within(own.map(|one| format!("`{}`", one.path)), ", ");
        if !named.is_empty() || more > 0 {
            let named = match (named.is_empty(), more) {
                (_, 0) => named,
                (true, _) => format!("{more} files"),
                (false, _) => format!("{named} and {more} more"),
            };
            parts.push(format!(
                "This worktree has its own copy of the project's SQLite data: {named}. Change it as you need. The project's own data and other chats don't see that. Never commit the `-wal`, `-shm` or `-journal` files beside it."
            ));
        }
        let (on_servers, more) = within(on_servers.map(|one| format!("`{}`", one.path)), ", ");
        if !on_servers.is_empty() {
            let more = if more > 0 { " and more" } else { "" };
            parts.push(format!(
                "This worktree has its own copy of the project's Postgres data: {on_servers}{more}. The addresses in the `.env` files here name the copies, so use those. The project's own databases and other chats don't see what you change."
            ));
        }
        let set_back = self.items.iter().filter_map(ChatDatabase::set_back_words);
        let (set_back, more) = within(set_back, "\n");
        if !set_back.is_empty() {
            parts.push(set_back);
        }
        if more > 0 {
            let all = self.items.iter().filter_map(|one| one.set_back);
            let times: u32 = all.map(|back| back.times).sum();
            parts.push(format!(
                "The person set {more} more back to what the project has, or tried to ({times} times in all). Look at what is in them before you rely on it."
            ));
        }
        let missing = self.items.iter().filter_map(|one| {
            let why = one.missing.filter(|why| *why != MissingDatabase::Shared)?;
            Some(format!("`{}` has no copy here: {}.", one.path, why.words()))
        });
        let (missing, more) = within(missing, "\n");
        let has_missing = !missing.is_empty() || more > 0;
        if !missing.is_empty() {
            parts.push(missing);
        }
        if more > 0 {
            parts.push(format!("{more} more have no copy here."));
        }
        let shared = self.items.iter();
        let shared = shared.filter(|one| one.missing == Some(MissingDatabase::Shared));
        let (shared, more) = within(shared.map(|one| format!("`{}`", one.path)), ", ");
        if !shared.is_empty() {
            let more = if more > 0 { " and more" } else { "" };
            parts.push(format!(
                "Not on this computer, so shared with everyone who uses them: {shared}{more}. Don't change tables or rows there unless the person asks for that."
            ));
        }
        if !self.is_all {
            parts.push(
                "Nessa could not look at all of the project's databases, so more of them may be missing here.".into(),
            );
        }
        if has_missing || !self.is_all {
            parts.push(
                "Don't use the project's own data instead. Make an empty database the way the project does when that is enough, and tell the person when their data is needed.".into(),
            );
        }
        (!parts.is_empty()).then(|| parts.join("\n"))
    }
}

impl ChatDatabase {
    fn set_back_words(&self) -> Option<String> {
        let (path, DatabaseSetBack { times, is_over }) = (&self.path, self.set_back?);
        Some(match is_over {
            true => format!(
                "The person set `{path}` back to what the project has ({times} so far). What this chat changed in it before is gone. Run the project's migrations again when the code here needs them."
            ),
            false => format!(
                "The person asked to set `{path}` back to what the project has (try {times}), and Nessa can't tell if that was done. Look at what is in it before you rely on it."
            ),
        })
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
            Self::ServerOff => "its server couldn't be reached",
            Self::NotAllowed => "its user can't sign in there, or may not make databases",
            Self::NoProgram => "other programs are using it, and copying it then takes `pg_dump` of the server's version or newer",
            Self::Shared => "it isn't on this computer",
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/chat_databases.rs"]
mod tests;
