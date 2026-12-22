use super::fixtures::*;
use super::ReadOnlyCache;
use crate::read_only_sync::application::driver::{run_records, RecordDriverCause};
use nessa_sync::replication::application::*;
use nessa_sync::replication::catalogue::*;
use nessa_sync::replication::domain::*;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

const SEEDS: u64 = 60;
const STEPS: usize = 30;
const CHATS: u64 = 6;
const MOST_BYTES: usize = 1024 * 1024;

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, end: u64) -> u64 {
        self.next() % end
    }

    fn one_in(&mut self, chances: u64) -> bool {
        self.below(chances) == 0
    }
}

struct Allowed;

impl ScopeAuthorizer for Allowed {
    fn authorize(&mut self, scope: &Scope) -> Access {
        Access::Allowed(scope.clone())
    }
}

struct Chat {
    creation: u64,
    revision: u64,
    deleted: bool,
    granted: bool,
}

impl Chat {
    fn is_listed(&self) -> bool {
        self.granted && !self.deleted
    }

    fn manifest(&self, chat: Id) -> ManifestEntry {
        ManifestEntry {
            key: EntryKey {
                creation: self.creation,
                id: chat,
            },
            revision: self.revision,
            deleted: self.deleted,
        }
    }

    fn payload(&self, chat: &Id) -> Vec<u8> {
        if self.deleted {
            return Vec::new();
        }
        let row = json!({
            "id": chat.as_str(),
            "createdAtMs": self.creation,
            "agent": null,
            "model": format!("model {}", self.revision),
            "approvalMode": "ask",
            "summary": null,
        });
        serde_json::to_vec(&row).unwrap()
    }
}

type Follows = Option<BTreeSet<String>>;

fn follows_chat(follows: &Follows, chat: &str) -> bool {
    follows.as_ref().is_none_or(|some| some.contains(chat))
}

fn chat_name(number: u64) -> String {
    format!("00000000-0000-0000-0000-{number:012}")
}
struct Gateway {
    dice: Dice,
    chats: BTreeMap<String, Chat>,
    head: u64,
    records: Vec<Record>,
    written: u64,
    settled: bool,
}

struct Down;

impl From<Down> for CatalogueSourceError {
    fn from(_: Down) -> Self {
        Self::Unavailable
    }
}

impl From<Down> for SourceError {
    fn from(_: Down) -> Self {
        Self::Unavailable
    }
}

impl Gateway {
    fn change(&mut self) {
        let chat = chat_name(1 + self.dice.below(CHATS));
        self.head += 1;
        let revision = self.head;
        match self.chats.get_mut(&chat) {
            None => {
                let new = Chat {
                    creation: revision,
                    revision,
                    deleted: false,
                    granted: true,
                };
                self.chats.insert(chat, new);
            }
            Some(chat) => match self.dice.below(8) {
                0 => {
                    chat.deleted = true;
                    chat.revision = revision;
                }
                1 | 2 => {
                    chat.granted = !chat.granted;
                    chat.revision = revision;
                }
                _ if !chat.deleted => chat.revision = revision,
                _ => {}
            },
        }
        let written = self.written + self.dice.below(4);
        self.written = written.min(self.records.len() as u64);
    }

    fn asked(&mut self) -> Result<(), Down> {
        if self.settled {
            return Ok(());
        }
        if self.dice.one_in(3) {
            self.change();
        }
        if self.dice.one_in(8) {
            return Err(Down);
        }
        Ok(())
    }

    fn listed(&self, follows: &Follows) -> BTreeMap<String, u64> {
        self.chats
            .iter()
            .filter(|(name, chat)| chat.is_listed() && follows_chat(follows, name))
            .map(|(name, chat)| (name.clone(), chat.revision))
            .collect()
    }
}

impl CatalogueSource for Gateway {
    fn head(&mut self, _: &Scope) -> Result<u64, CatalogueSourceError> {
        self.asked()?;
        Ok(self.head)
    }

    fn manifest(
        &mut self,
        request: &ManifestRequest,
    ) -> Result<ManifestPage, CatalogueSourceError> {
        self.asked()?;
        let pass = &request.pass;
        let is_later = |entry: &ManifestEntry| {
            pass.cursor.as_ref().is_none_or(|after| {
                (entry.key.creation, entry.key.id.as_str()) > (after.creation, after.id.as_str())
            })
        };
        let mut entries: Vec<_> = self
            .chats
            .iter()
            .filter(|(_, chat)| chat.granted && chat.creation <= pass.boundary)
            .filter(|(_, chat)| chat.revision > pass.completed)
            .map(|(name, chat)| chat.manifest(id(name)))
            .filter(is_later)
            .collect();
        entries.sort_by_key(|entry| (entry.key.creation, entry.key.id.as_str().to_owned()));
        let has_more = entries.len() > request.max_entries;
        entries.truncate(request.max_entries);
        Ok(ManifestPage {
            request: request.clone(),
            entries,
            has_more,
        })
    }

    fn resolve(
        &mut self,
        _: &CataloguePass,
        chat: &Id,
        _: usize,
    ) -> Result<ResolvedEntry, CatalogueSourceError> {
        self.asked()?;
        let now = self.chats.get(chat.as_str()).filter(|now| now.granted);
        let now = now.ok_or(CatalogueSourceError::Unavailable)?;
        Ok(ResolvedEntry {
            manifest: now.manifest(chat.clone()),
            payload: now.payload(chat),
        })
    }
}

impl RecordSource for Gateway {
    fn head(&mut self, _: &Scope) -> Result<u64, SourceError> {
        self.asked()?;
        Ok(self.written)
    }

    fn page(&mut self, request: &PageRequest) -> Result<Page, SourceError> {
        self.asked()?;
        let wanted =
            |record: &&Record| record.position > request.after && record.position <= request.target;
        let records = self.records.iter().filter(wanted);
        Ok(Page {
            request: request.clone(),
            records: records.take(request.max_records).cloned().collect(),
        })
    }
}

struct Computer {
    list: Scope,
    chat: Scope,
    follows: Follows,
}

impl Computer {
    fn saved(&self, cache: &mut ReadOnlyCache) -> BTreeMap<String, u64> {
        let list = &self.list;
        let page = cache
            .retained_catalogue_page(list.receiver(), list.origin(), list.stream(), None, 256)
            .unwrap();
        page.iter()
            .flat_map(|page| page.entries())
            .map(|entry| entry.manifest())
            .filter(|manifest| !manifest.deleted)
            .map(|manifest| (manifest.key.id.as_str().to_owned(), manifest.revision))
            .collect()
    }
    fn read(&self, cache: &mut ReadOnlyCache, gateway: &mut Gateway) -> bool {
        let caught_up = self.read_list(cache, gateway);
        if caught_up.is_none() {
            return false;
        }
        for name in self.saved(cache).into_keys() {
            if !gateway.settled && gateway.dice.one_in(6) {
                return false;
            }
            let now = &gateway.chats[&name];
            if !now.granted {
                cache.withdraw(&self.list, &id(&name)).unwrap();
            } else if !now.deleted && name == self.chat.stream().as_str() {
                self.read_chat(cache, gateway);
            }
        }
        caught_up == Some(true)
    }
    fn read_list(&self, cache: &mut ReadOnlyCache, gateway: &mut Gateway) -> Option<bool> {
        let choose = |chat: &str| follows_chat(&self.follows, chat);
        let retain = self
            .follows
            .as_ref()
            .map(|_| &choose as &dyn Fn(&str) -> bool);
        if retain.is_some() {
            if let Some(kept) = cache.catalogue_scope_of(self.list.receiver()).unwrap() {
                cache.retain_catalogue(&kept, &choose).unwrap();
            }
        }
        let mut store = cache.selected_catalogue(retain);
        let mut active = begin_or_resume(&self.list, &mut Allowed, gateway, &mut store).ok()?;
        let mut pages = if gateway.settled {
            100
        } else {
            gateway.dice.below(4)
        };
        while let Some(pass) = active.take_if(|_| pages > 0) {
            pages -= 1;
            let entries = if gateway.settled {
                256
            } else {
                1 + gateway.dice.below(3) as usize
            };
            let applied = apply_next_page(
                &pass,
                entries,
                MOST_BYTES,
                &mut Allowed,
                gateway,
                &mut store,
            );
            match applied {
                Ok(progress) => active = progress.active,
                Err(CatalogueError::Source(_)) => return None,
                Err(CatalogueError::Validation(_)) if !gateway.settled => return None,
                Err(error) => panic!("{error:?}"),
            }
        }
        Some(active.is_none())
    }

    fn read_chat(&self, cache: &mut ReadOnlyCache, gateway: &mut Gateway) {
        let suffix = policy().suffix_page();
        let limits = Limits::new(
            1 + gateway.dice.below(4) as usize,
            suffix.max_payload_bytes(),
            suffix.max_record_bytes(),
        );
        let pages = if gateway.settled {
            1000
        } else {
            gateway.dice.below(4) as usize
        };
        let read = run_records(
            &self.chat,
            &mut Allowed,
            gateway,
            cache,
            limits.unwrap(),
            pages,
            &FixedClock,
        );
        if let Err(error) = read {
            let is_down = matches!(error.cause, RecordDriverCause::Core(SyncError::Source(_)));
            assert!(is_down, "{error:?}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn whatever_the_gateway_does_the_saved_list_and_chat_end_up_right() {
    let sources = tempfile::tempdir().unwrap();
    let (chat, records) = source_records_with_history(sources.path()).await;
    let own = chat_name(1);
    assert_eq!(chat.stream().as_str(), own);
    let list = Scope::new(
        chat.receiver().clone(),
        chat.origin().clone(),
        id("catalogue"),
        id("catalogue-incarnation"),
        id("catalogue-schema"),
        chat.access_epoch().clone(),
    );
    let (mut chats_kept, mut chats_gone) = (0, 0);
    for seed in 1..=SEEDS {
        let root = tempfile::tempdir().unwrap();
        let path = cache_path(root.path(), "random.sqlite3");
        let mut dice = Dice(seed);
        let follows = dice.one_in(2).then(|| {
            (1..=CHATS)
                .filter(|_| dice.one_in(2))
                .map(chat_name)
                .collect()
        });
        let computer = Computer {
            list: list.clone(),
            chat: chat.clone(),
            follows,
        };
        let mut gateway = Gateway {
            dice,
            chats: BTreeMap::new(),
            head: 0,
            records: records.clone(),
            written: 0,
            settled: false,
        };
        let mut saved = cache(&path);
        for _ in 0..STEPS {
            match gateway.dice.below(5) {
                0 | 1 => gateway.change(),
                2 => {
                    drop(saved);
                    saved = cache(&path);
                }
                _ => {
                    computer.read(&mut saved, &mut gateway);
                }
            }
        }

        gateway.settled = true;
        computer.read(&mut saved, &mut gateway);
        let caught_up = computer.read(&mut saved, &mut gateway);
        assert!(caught_up, "seed {seed}: the list never catches up");
        let listed = gateway.listed(&computer.follows);
        assert_eq!(computer.saved(&mut saved), listed, "seed {seed}");
        let progress = saved.cached_progress(&computer.chat);
        if listed.contains_key(&own) {
            let downloaded = progress.unwrap().map_or(0, |progress| progress.downloaded);
            assert_eq!(downloaded, gateway.written, "seed {seed}");
            chats_kept += 1;
        } else {
            let left = progress.ok().flatten();
            let left = left.map_or(0, |progress| progress.downloaded);
            assert_eq!(left, 0, "seed {seed}: records of a chat that is gone");
            chats_gone += 1;
        }
    }
    assert!(chats_kept > 0 && chats_gone > 0);
}
