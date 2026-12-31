use super::{
    aways::now_ms, in_time::in_time, own_copies::readable, AwayAudit, FoundServer, Worktrees,
};
use crate::domain::{AwayError, AwayEvent, OwnCopy, OwnDatabase, ServerCopy, WhyMissing};
use nessa_databases_talk::{NotCopied, ServerDatabases};
use nessa_timer::clock;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

pub const MOST_SERVER_DATABASES: usize = 20;
const LONGEST_TO_DROP: Duration = Duration::from_secs(10);
const HERE: &str = "here";

pub trait ServerCopyList: Send + Sync {
    fn all(&self) -> Result<(Vec<Vec<ServerCopy>>, Vec<String>), AwayError>;
    fn read(&self, chat: &str) -> Result<Vec<ServerCopy>, AwayError>;
    fn save(&self, chat: &str, copies: &[ServerCopy]) -> Result<(), AwayError>;
}

pub struct ServerCopies {
    servers: Arc<dyn ServerDatabases>,
    list: Arc<dyn ServerCopyList>,
    audit: Arc<dyn AwayAudit>,
    stay: Mutex<BTreeMap<String, NotCopied>>,
}

impl ServerCopies {
    pub fn new(
        servers: Arc<dyn ServerDatabases>,
        list: Arc<dyn ServerCopyList>,
        audit: Arc<dyn AwayAudit>,
    ) -> Self {
        Self {
            servers,
            list,
            audit,
            stay: Mutex::default(),
        }
    }

    pub(super) async fn copy(
        &self,
        trees: &dyn Worktrees,
        copy: &OwnCopy,
        folder: &Path,
        ends: clock::Instant,
        (cause, who): (&str, &str),
    ) -> Result<(Vec<OwnDatabase>, bool), AwayError> {
        let named = trees.servers_named(&copy.project, folder, &copy.folder);
        let named = match in_time(Some(ends), named).await {
            Ok(named) => named,
            Err(error) => {
                tracing::warn!(%error, chat = copy.chat, "a worktree's databases on servers can't be told");
                return Ok((Vec::new(), false));
            }
        };
        let mut own = BTreeMap::new();
        let mut shared = BTreeMap::new();
        for one in named {
            match one.copy.clone() {
                Some(name) => own
                    .entry((one.port.clone(), name, one.host.clone()))
                    .or_insert(one),
                None => shared.entry(said(&one)).or_insert(one),
            };
        }
        let is_all = own.len() <= MOST_SERVER_DATABASES;
        let mut found = Vec::new();
        let mut whole = BTreeSet::new();
        for ((port, name, _), one) in own.into_iter().take(MOST_SERVER_DATABASES) {
            let database = said(&one);
            let made = self.make(copy, &one, &name, ends).await;
            let missing = made.err();
            let at = (port, name.clone());
            if missing == Some(WhyMissing::InUse) && whole.contains(&at) {
                continue;
            }
            if missing.is_none() {
                whole.insert(at);
            }
            let after = match missing {
                None => format!("server={database}; copy={name}"),
                Some(_) => format!("server={database}; missing"),
            };
            let action = match missing {
                None => "server_database_copied",
                Some(_) => "server_database_not_copied",
            };
            let failure = missing.map(WhyMissing::word);
            self.note(&copy.chat, action, ("none", &after), cause, failure, who)?;
            found.push(on_a_server(database, missing, Some(name)));
        }
        let shared = shared.into_keys();
        found.extend(shared.map(|database| on_a_server(database, Some(WhyMissing::Shared), None)));
        Ok((found, is_all))
    }

    async fn make(
        &self,
        copy: &OwnCopy,
        one: &FoundServer,
        name: &str,
        ends: clock::Instant,
    ) -> Result<(), WhyMissing> {
        let address = one.address.as_ref().ok_or(WhyMissing::Failed)?;
        let kept = |error: AwayError| {
            tracing::warn!(%error, chat = copy.chat, "the name of a copy can't be written down");
            WhyMissing::Failed
        };
        let mut all = self.list.read(&copy.chat).map_err(kept)?;
        let listed = ServerCopy {
            chat: copy.chat.clone(),
            project: copy.project.clone(),
            source: one.source.clone(),
            host: one.host.clone(),
            port: one.port.clone(),
            name: name.to_owned(),
        };
        let is_listed = all.iter().any(|other| other.is_the_same(&listed));
        if !is_listed {
            all.push(listed.clone());
            self.list.save(&copy.chat, &all).map_err(kept)?;
        }
        let left = ends.saturating_duration_since(clock::now());
        let copies = self.servers.copy(address, name, is_listed, left);
        let made = copies.await;
        if made == Err(NotCopied::InUse) && !is_listed {
            all.retain(|other| !other.is_the_same(&listed));
            self.list.save(&copy.chat, &all).map_err(kept)?;
        }
        made.map_err(WhyMissing::from)
    }

    pub(super) fn chats(&self) -> Vec<String> {
        let all = readable(self.list.all(), "copies on database servers");
        let mut chats: Vec<_> = all.into_iter().flatten().map(|one| one.chat).collect();
        chats.dedup();
        chats
    }

    pub(super) async fn drop_all(
        &self,
        trees: &dyn Worktrees,
        chat: &str,
        who: &str,
    ) -> Result<(), AwayError> {
        let mut all = self.list.read(chat)?;
        let mut stays = None;
        for one in all.clone() {
            let removed = match trees.address_of_server(&one) {
                Some(address) => {
                    let removes = self.servers.remove(&address, &one.name, LONGEST_TO_DROP);
                    removes.await
                }
                None => Err(NotCopied::NotThere),
            };
            let before = format!("copy={}; server={}:{}", one.name, one.host, one.port);
            let cause = "its worktree is gone";
            match removed {
                Err(why) => {
                    if self.stays().get(&before) != Some(&why) {
                        let action = "server_database_not_dropped";
                        let same = (before.as_str(), before.as_str());
                        let failure = Some(why_it_stays(why));
                        self.note(chat, action, same, cause, failure, who)?;
                        self.stays().insert(before, why);
                    }
                    stays = Some(why);
                    continue;
                }
                Ok(true) => {
                    let gone = (before.as_str(), "none");
                    self.note(chat, "server_database_dropped", gone, cause, None, who)?;
                }
                Ok(false) => {}
            }
            self.stays().remove(&before);
            all.retain(|other| !other.is_the_same(&one));
            self.list.save(chat, &all)?;
        }
        match stays {
            Some(why) => Err(AwayError::Files(format!(
                "a copy on a database server stays for now: {}",
                why_it_stays(why)
            ))),
            None => Ok(()),
        }
    }

    fn stays(&self) -> MutexGuard<'_, BTreeMap<String, NotCopied>> {
        self.stay.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn note(
        &self,
        chat: &str,
        action: &'static str,
        (before, after): (&str, &str),
        cause: &str,
        failure: Option<&str>,
        who: &str,
    ) -> Result<(), AwayError> {
        self.audit.record(&AwayEvent {
            at_ms: now_ms(),
            thread: chat.to_owned(),
            machine: HERE.into(),
            action: action.into(),
            before: before.to_owned(),
            after: after.to_owned(),
            cause: cause.to_owned(),
            failure: failure.map(|why| why.to_owned().into()),
            initiator: who.to_owned(),
        })
    }
}

fn why_it_stays(why: NotCopied) -> &'static str {
    match why {
        NotCopied::NotThere => "the project no longer names its server",
        why => WhyMissing::from(why).word(),
    }
}

fn said(one: &FoundServer) -> String {
    format!("{}:{}/{}", one.host, one.port, one.name)
}

fn on_a_server(
    path: String,
    missing: Option<WhyMissing>,
    name_there: Option<String>,
) -> OwnDatabase {
    OwnDatabase {
        path,
        missing,
        set_back: None,
        is_on_a_server: true,
        name_there,
    }
}
