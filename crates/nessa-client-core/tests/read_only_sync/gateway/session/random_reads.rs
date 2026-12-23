use super::*;
use crate::read_only_sync::infrastructure::cache::fixtures::source_records_with_history;
use crate::retained::{FollowRule, FollowedRead, ReadReport, RetainedTranscript, FOLLOW_KEEP_MAX};
use nessa_contract_sessions::shapes::{
    ConversationCatalogueManifestParams, ConversationCatalogueResolveParams,
    ConversationRecordsHeadParams, ConversationRecordsPageParams,
};
use nessa_product_codecs::{catalogue_read, record_read};
use nessa_session_records::physical_record_schema;
use nessa_sync::replication::catalogue::{ManifestPage, ResolvedEntry};
use nessa_sync::replication::domain::{Page, Record};
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use uuid::Uuid;

const SEEDS: u64 = 60;
const STEPS: usize = 30;
const CHATS: u64 = 6;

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

fn chat_name(number: u64) -> String {
    format!("00000000-0000-0000-0000-{number:012}")
}

fn scope(stream: Id, incarnation: Id, schema: Id) -> Scope {
    let id = |value: &str| Id::new(value).unwrap();
    Scope::new(
        id("receiver"),
        id("gateway"),
        stream,
        incarnation,
        schema,
        id("epoch-3"),
    )
}

struct Gateway {
    dice: Dice,
    list: Scope,
    chats: BTreeMap<String, Chat>,
    head: u64,
    records: Vec<Record>,
    written: u64,
    settled: bool,
}

enum Answer {
    Text(String),
    Refused(&'static str),
    HungUp,
}

fn not_now(method: &str) -> &'static str {
    match method {
        nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD
        | nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_PAGE => {
            RecordReadErrorCode::SourcePreparing.as_str()
        }
        _ => CatalogueReadErrorCode::SourceUnavailable.as_str(),
    }
}

fn params<T: DeserializeOwned>(asked: &RequestFrame) -> T {
    serde_json::from_value(asked.params.clone()).unwrap()
}

impl Gateway {
    fn new(dice: Dice, list: Scope, records: Vec<Record>) -> Self {
        Self {
            dice,
            list,
            chats: BTreeMap::new(),
            head: 0,
            records,
            written: 0,
            settled: false,
        }
    }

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

    fn listed(&self, follows: Option<&BTreeSet<String>>) -> BTreeMap<String, u64> {
        self.chats
            .iter()
            .filter(|(name, chat)| {
                chat.is_listed() && follows.is_none_or(|some| some.contains(*name))
            })
            .map(|(name, chat)| (name.clone(), chat.revision))
            .collect()
    }

    fn page_size(&mut self, most: usize) -> usize {
        if self.settled {
            most
        } else {
            most.min(1 + self.dice.below(3) as usize)
        }
    }

    fn answer(&mut self, asked: &RequestFrame) -> Answer {
        if !self.settled {
            if self.dice.one_in(3) {
                self.change();
            }
            if self.dice.one_in(16) {
                return Answer::HungUp;
            }
            if self.dice.one_in(16) {
                return Answer::Refused(not_now(&asked.method));
            }
        }
        match asked.method.as_str() {
            nessa_contract_sessions::methods::names::CONVERSATION_CATALOGUE_HEAD => {
                Answer::Text(catalogue_read::encode_head(&asked.id, &self.list, self.head).unwrap())
            }
            nessa_contract_sessions::methods::names::CONVERSATION_CATALOGUE_MANIFEST => {
                self.manifest(asked)
            }
            nessa_contract_sessions::methods::names::CONVERSATION_CATALOGUE_RESOLVE => {
                self.resolve(asked)
            }
            nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_HEAD => {
                self.records_head(asked)
            }
            nessa_contract_sessions::methods::names::CONVERSATION_RECORDS_PAGE => {
                self.records_page(asked)
            }
            method => panic!("unexpected request {method}"),
        }
    }

    fn manifest(&mut self, asked: &RequestFrame) -> Answer {
        let wire: ConversationCatalogueManifestParams = params(asked);
        let request = catalogue_read::decode_manifest(&wire.request).unwrap();
        let pass = &request.pass;
        let mut entries: Vec<_> = self
            .chats
            .iter()
            .filter(|(_, chat)| chat.granted && chat.creation <= pass.boundary)
            .filter(|(_, chat)| chat.revision > pass.completed)
            .map(|(name, chat)| chat.manifest(Id::new(name).unwrap()))
            .filter(|entry| pass.cursor.as_ref().is_none_or(|after| entry.key > *after))
            .collect();
        entries.sort_by(|one, other| one.key.cmp(&other.key));
        let most = self.page_size(request.max_entries);
        let has_more = entries.len() > most;
        entries.truncate(most);
        let page = ManifestPage {
            request: request.clone(),
            entries,
            has_more,
        };
        Answer::Text(catalogue_read::encode_manifest(&asked.id, &request, page).unwrap())
    }

    fn resolve(&mut self, asked: &RequestFrame) -> Answer {
        let wire: ConversationCatalogueResolveParams = params(asked);
        let pass = catalogue_read::decode_pass(&wire.pass).unwrap();
        let descriptor = catalogue_read::decode_descriptor(&wire.descriptor).unwrap();
        let chat = &descriptor.key.id;
        let Some(now) = self.chats.get(chat.as_str()).filter(|now| now.granted) else {
            return Answer::Refused(CatalogueReadErrorCode::SourceUnavailable.as_str());
        };
        let resolved = ResolvedEntry {
            manifest: now.manifest(chat.clone()),
            payload: now.payload(chat),
        };
        let most = wire.max_payload_bytes as usize;
        let text = catalogue_read::encode_resolved(&asked.id, &pass, &descriptor, most, resolved);
        Answer::Text(text.unwrap())
    }

    fn records_head(&self, asked: &RequestFrame) -> Answer {
        let wire: ConversationRecordsHeadParams = params(asked);
        if !self.chats[&wire.conversation_id].granted {
            return Answer::Refused(RecordReadErrorCode::WrongOwner.as_str());
        }
        let own = &self.records[0].scope;
        let chat = Id::new(&wire.conversation_id).unwrap();
        let head = if chat == *own.stream() {
            self.written
        } else {
            0
        };
        let scope = scope(chat, own.incarnation().clone(), own.schema().clone());
        Answer::Text(record_read::encode_head(&asked.id, &scope, head).unwrap())
    }

    fn records_page(&mut self, asked: &RequestFrame) -> Answer {
        let wire: ConversationRecordsPageParams = params(asked);
        if !self.chats[&wire.conversation_id].granted {
            return Answer::Refused(RecordReadErrorCode::WrongOwner.as_str());
        }
        let request = record_read::decode_page_request(&wire.request).unwrap();
        let mut bytes = 0;
        let most = self.page_size(request.max_records);
        let records = self
            .records
            .iter()
            .filter(|record| record.position > request.after && record.position <= request.target)
            .take(most)
            .take_while(|record| {
                bytes += record.payload.len();
                bytes <= request.max_payload_bytes
            })
            .cloned()
            .collect();
        let page = Page {
            request: request.clone(),
            records,
        };
        Answer::Text(record_read::encode_page(&asked.id, &request, page).unwrap())
    }
}

fn serve(socket: &mut PeerSocket, gateway: &Mutex<Gateway>) {
    while let Some(text) = socket.read_text() {
        let asked = RequestFrame::decode(&text).unwrap();
        let answer = gateway.lock().unwrap().answer(&asked);
        match answer {
            Answer::Text(text) => {
                let frame = encode_frame(MAX_RECORD_RESPONSE_BYTES, text.as_bytes()).unwrap();
                socket.write_raw(&frame);
            }
            Answer::Refused(code) => send(
                socket,
                OutgoingMessage::Response(ResponseFrame::failure(&asked.id, code, "refused")),
            ),
            Answer::HungUp => return,
        }
    }
}

struct Computer {
    file: PathBuf,
    saved: RetainedCache,
    follows: Option<BTreeSet<String>>,
}

fn open_saved(file: &Path) -> RetainedCache {
    RetainedCache::open(file, Arc::new(Wall), Arc::new(Time(Instant::now()))).unwrap()
}

impl Computer {
    fn read(&mut self, gateway: &Arc<Mutex<Gateway>>) -> Result<ReadReport, ReadFailure> {
        let serving = gateway.clone();
        let (endpoint, peer) = peer(move |socket| serve(socket, &serving));
        let (stop, mut withdrawn) = (ReadStop::new(), Vec::new());
        let access = endpoint.reader_access();
        let result = match &self.follows {
            None => self
                .saved
                .read(access, &stop, TEST_IO_BUDGET, usize::MAX, &mut withdrawn),
            Some(chats) => {
                let chats = chats.iter().cloned().collect();
                let follow = FollowedRead {
                    rule: &FollowRule::new(chats, FOLLOW_KEEP_MAX).unwrap(),
                    recovering: false,
                };
                let saved = &mut self.saved;
                saved
                    .read_followed(
                        access,
                        follow,
                        &stop,
                        TEST_IO_BUDGET,
                        usize::MAX,
                        &mut withdrawn,
                    )
                    .0
            }
        };
        peer.join().unwrap();
        result
    }

    fn listed(&mut self, list: &Scope) -> BTreeMap<String, u64> {
        let (receiver, origin) = (list.receiver().as_str(), list.origin().as_str());
        let page = self
            .saved
            .catalogue_page(receiver, origin, list.stream().as_str(), None, 256)
            .unwrap();
        page.iter()
            .flat_map(|page| page.entries())
            .map(|entry| entry.manifest())
            .filter(|manifest| !manifest.deleted)
            .map(|manifest| (manifest.key.id.as_str().to_owned(), manifest.revision))
            .collect()
    }

    fn records_of(&mut self, chat: &str) -> u64 {
        let chat = ConversationId::new(chat).unwrap();
        let view = self
            .saved
            .transcript_view("receiver", "gateway", &chat, Uuid::nil());
        match view.unwrap() {
            RetainedTranscript::Retained(kept) => kept.progress().downloaded(),
            RetainedTranscript::NotLoaded | RetainedTranscript::Deleted => 0,
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn whatever_the_gateway_does_the_saved_list_and_chat_end_up_right() {
    let sources = tempfile::tempdir().unwrap();
    let (source, mut records) = source_records_with_history(sources.path()).await;
    let own = chat_name(1);
    assert_eq!(source.stream().as_str(), own);
    for record in &mut records {
        let incarnation = source.incarnation().clone();
        record.scope = scope(
            source.stream().clone(),
            incarnation,
            physical_record_schema(),
        );
    }
    let owner = nessa_auth::domain::Owner::person(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("owner").unwrap(),
    );
    let list = scope(
        conversation_catalogue_stream(&owner),
        Id::new("incarnation").unwrap(),
        conversation_catalogue_schema(),
    );
    let (mut chats_kept, mut chats_gone) = (0, 0);
    for seed in 1..=SEEDS {
        let root = tempfile::tempdir().unwrap();
        let private = root.path().join("cache");
        nessa_local_storage::create_directory(&private).unwrap();
        let file = private.join("cache.sqlite3");
        let mut dice = Dice(seed);
        let follows = dice.one_in(2).then(|| {
            (1..=CHATS)
                .filter(|_| dice.one_in(2))
                .map(chat_name)
                .collect()
        });
        let mut computer = Computer {
            saved: open_saved(&file),
            file,
            follows,
        };
        let gateway = Gateway::new(dice, list.clone(), records.clone());
        let gateway = Arc::new(Mutex::new(gateway));
        for _ in 0..STEPS {
            let step = gateway.lock().unwrap().dice.below(5);
            match step {
                0 | 1 => gateway.lock().unwrap().change(),
                2 => computer.saved = open_saved(&computer.file),
                _ => {
                    if let Err(failure) = computer.read(&gateway) {
                        let is_the_gateways =
                            matches!(failure, ReadFailure::Unreachable | ReadFailure::Protocol);
                        assert!(is_the_gateways, "seed {seed}: {failure:?}");
                    }
                }
            }
        }

        gateway.lock().unwrap().settled = true;
        computer.read(&gateway).unwrap();
        let report = computer.read(&gateway).unwrap();
        assert!(report.complete, "seed {seed}: never catches up");
        let gateway = gateway.lock().unwrap();
        let listed = gateway.listed(computer.follows.as_ref());
        assert_eq!(computer.listed(&list), listed, "seed {seed}");
        let kept = computer.records_of(&own);
        if listed.contains_key(&own) {
            assert_eq!(kept, gateway.written, "seed {seed}");
            chats_kept += 1;
        } else {
            assert_eq!(kept, 0, "seed {seed}: records of a chat that is gone");
            chats_gone += 1;
        }
    }
    assert!(chats_kept > 0 && chats_gone > 0);
}
