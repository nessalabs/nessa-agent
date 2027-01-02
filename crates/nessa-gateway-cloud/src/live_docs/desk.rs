use super::binary_sync::{BinaryLives, BinarySyncSession};
use super::person_keys::{PersonKey, PersonKeys};
use super::wire::{signals, DocSignal, Told, PIECE_BYTES};
use async_trait::async_trait;
use nessa_auth_ports::{
    application::people_admin::{PersonAdmin, PersonAdminError},
    domain::{AppNamespace, OrganizationId, PrincipalId},
};
use nessa_contract_cloud::shapes::DocPersonKind;
use nessa_docs::application::{KeptDoc, LiveDocs, LiveEvent, LiveEvents, LiveId, Piece, WhenEnded};
use nessa_docs::domain::{Author, AuthorKind, Caller, DocId, DocRefusal, PersonId, WriterId};
use nessa_docs_core::admission::{MAX_JOINED, MAX_UNREAD_BYTES};
use nessa_shared_docs::application::{is_guest, LocalNames};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

const SIGNAL_LANE: usize = 16;
const AGENT: &str = "Agent";
const SOMEONE: &str = "Someone";

pub type DocSignals = mpsc::Receiver<DocSignal>;

#[derive(Clone)]
pub struct DocHub {
    docs: Arc<LiveDocs>,
    people: Option<Arc<dyn PersonAdmin>>,
    person_keys: Option<Arc<PersonKeys>>,
    binary_lives: Arc<BinaryLives>,
}

#[derive(Clone, Debug)]
pub struct DocOwner {
    pub organization: OrganizationId,
    pub principal: PrincipalId,
    pub app: AppNamespace,
    pub surface: String,
}

struct Open {
    live: LiveId,
    state: Vec<u8>,
    unread: BTreeSet<usize>,
    reading: Option<oneshot::Sender<()>>,
    end: WhenEnded,
}

#[derive(Default)]
struct Opened(Mutex<HashMap<String, Open>>);

impl Opened {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Open>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct Joined {
    pub live_id: String,
    pub writer: u32,
    pub can_write: bool,
    pub head: u64,
    pub parts: usize,
}

pub struct DocDesk {
    hub: DocHub,
    owner: DocOwner,
    opened: Arc<Opened>,
    send: mpsc::Sender<DocSignal>,
}

impl DocHub {
    pub fn new(docs: Arc<LiveDocs>, people: Option<Arc<dyn PersonAdmin>>) -> Self {
        Self {
            docs,
            people,
            person_keys: None,
            binary_lives: Arc::default(),
        }
    }

    pub fn with_person_keys(mut self, keys: PersonKeys) -> Self {
        self.person_keys = Some(Arc::new(keys));
        self
    }

    pub fn ask_access_again(&self) {
        let docs = self.docs.clone();
        tokio::spawn(async move { docs.access_changed(None, None).await });
    }

    pub fn connect(&self, owner: DocOwner) -> (DocDesk, DocSignals) {
        let (send, signals) = mpsc::channel(SIGNAL_LANE);
        let desk = DocDesk {
            hub: self.clone(),
            owner,
            opened: Arc::default(),
            send,
        };
        (desk, signals)
    }

    pub fn connect_binary(&self, owner: DocOwner) -> (BinarySyncSession, super::BinaryOutbound) {
        BinarySyncSession::connect_with_lives(self.docs.clone(), owner, self.binary_lives.clone())
    }

    async fn name(
        &self,
        organization: &OrganizationId,
        person: &PersonId,
    ) -> Result<Option<String>, PersonAdminError> {
        let (Some(people), Ok(person)) = (&self.people, PrincipalId::new(person.as_str())) else {
            return Ok(None);
        };
        let named = people.names(organization, std::slice::from_ref(&person));
        let named = named.await?;
        Ok(named.get(&person).map(|name| name.as_str().to_owned()))
    }

    async fn told(&self, organization: &OrganizationId, author: &Author) -> (Told, bool) {
        let (kind, name, cacheable) = match &author.kind {
            AuthorKind::Person => {
                let name = self.name(organization, &author.person).await;
                let answered = name.is_ok();
                (DocPersonKind::Person, name.ok().flatten(), answered)
            }
            AuthorKind::Agent { .. } => (DocPersonKind::Agent, Some(AGENT.to_owned()), true),
            AuthorKind::Outside { name, agent } => {
                let kind = if *agent {
                    DocPersonKind::Agent
                } else if is_guest(&author.person) {
                    DocPersonKind::Guest
                } else {
                    DocPersonKind::Invited
                };
                (kind, outside_name(name.as_deref(), *agent), false)
            }
        };
        let told = Told {
            kind,
            name: name.unwrap_or_else(|| SOMEONE.to_owned()),
            person: author.person.as_str().to_owned(),
        };
        (told, cacheable)
    }
}

fn outside_name(name: Option<&str>, agent: bool) -> Option<String> {
    name.map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .or_else(|| agent.then(|| AGENT.to_owned()))
}

#[async_trait]
impl LocalNames for DocHub {
    async fn name_of(&self, organization: &OrganizationId, author: &Author) -> Option<String> {
        match &author.kind {
            AuthorKind::Person => self.name(organization, &author.person).await.ok()?,
            AuthorKind::Agent { .. } => Some(AGENT.to_owned()),
            AuthorKind::Outside { name, agent } => outside_name(name.as_deref(), *agent),
        }
    }
}

struct Forward {
    hub: DocHub,
    organization: OrganizationId,
    opened: Arc<Opened>,
    send: mpsc::Sender<DocSignal>,
    live_id: String,
}

impl Forward {
    async fn run(self, mut events: LiveEvents, reading: oneshot::Receiver<()>) {
        let mut known: HashMap<Author, Told> = HashMap::new();
        let mut here: HashSet<WriterId> = HashSet::new();
        let mut end = events.end();
        tokio::select! {
            read = reading => if read.is_err() {
                return;
            },
            () = end.wait() => {}
        }
        while let Some(event) = events.next().await {
            let ends = matches!(event, LiveEvent::Ended(_));
            if let LiveEvent::Presence {
                writer,
                by,
                here: true,
                ..
            } = &event
            {
                if here.insert(*writer) {
                    known.remove(by);
                }
            }
            if let LiveEvent::Presence {
                writer,
                here: false,
                ..
            } = &event
            {
                here.remove(writer);
            }
            let by = match &event {
                LiveEvent::Changed { by: Some(by), .. } | LiveEvent::Presence { by, .. } => {
                    let told = match known.get(by) {
                        Some(told) => told.clone(),
                        None => {
                            let (told, answered) = self.hub.told(&self.organization, by).await;
                            if answered {
                                known.insert(by.clone(), told.clone());
                            }
                            told
                        }
                    };
                    Some(told)
                }
                LiveEvent::Changed { by: None, .. } => None,
                LiveEvent::Ended(_) => {
                    self.opened.lock().remove(&self.live_id);
                    None
                }
            };
            for signal in signals(&self.live_id, event, by) {
                if end.ended().is_some() && !ends {
                    break;
                }
                if self.send.send(signal).await.is_err() {
                    return;
                }
            }
        }
    }
}

impl DocDesk {
    fn live(&self, live_id: &str) -> Result<LiveId, DocRefusal> {
        let opened = self.opened.lock();
        let open = opened.get(live_id).ok_or(DocRefusal::Ended)?;
        Ok(open.live.clone())
    }

    fn caller(&self) -> Caller {
        Caller {
            author: Author {
                kind: AuthorKind::Person,
                person: PersonId::new(self.owner.principal.as_str()),
                surface: self.owner.surface.clone(),
            },
            organization: self.owner.organization.clone(),
            app: self.owner.app.clone(),
        }
    }

    pub async fn keep(&self, doc: &str, numbers: usize) -> Result<KeptDoc, DocRefusal> {
        let docs = &self.hub.docs;
        docs.keep(&DocId::new(doc), self.caller(), numbers).await
    }

    pub async fn join(&self, doc: &str, have: Option<&[u8]>) -> Result<Joined, DocRefusal> {
        let docs = &self.hub.docs;
        let joined = docs.join(&DocId::new(doc), self.caller(), have).await?;
        let live_id = Uuid::new_v4().simple().to_string();
        let parts = joined.change.len().div_ceil(PIECE_BYTES).max(1);
        let told = Joined {
            live_id: live_id.clone(),
            writer: joined.live.writer.get(),
            can_write: joined.can_write,
            head: joined.head,
            parts,
        };
        let live = joined.live.clone();
        let (reading, begun) = oneshot::channel();
        let fits = {
            let mut opened = self.opened.lock();
            let unread: usize = opened.values().map(|open| open.state.len()).sum();
            let fits = opened.len() < MAX_JOINED
                && unread.saturating_add(joined.change.len()) <= MAX_UNREAD_BYTES;
            if fits {
                let open = Open {
                    live: joined.live,
                    state: joined.change,
                    unread: (0..parts).collect(),
                    reading: Some(reading),
                    end: joined.events.end(),
                };
                opened.insert(live_id.clone(), open);
            }
            fits
        };
        if !fits {
            docs.leave(&live).await;
            return Err(DocRefusal::Full);
        }
        let forward = Forward {
            hub: self.hub.clone(),
            organization: self.owner.organization.clone(),
            opened: self.opened.clone(),
            send: self.send.clone(),
            live_id,
        };
        tokio::spawn(forward.run(joined.events, begun));
        Ok(told)
    }

    pub fn person_key(&self) -> Option<PersonKey> {
        let keys = self.hub.person_keys.as_ref()?;
        Some(keys.key(&self.owner.organization, &self.owner.principal))
    }

    pub fn part(&self, live_id: &str, part: usize) -> Result<Option<Vec<u8>>, DocRefusal> {
        let mut opened = self.opened.lock();
        let open = opened.get_mut(live_id).ok_or(DocRefusal::Ended)?;
        if open.end.ended().is_some() {
            return Err(DocRefusal::Ended);
        }
        if !open.unread.remove(&part) {
            return Ok(None);
        }
        let read = open.state.chunks(PIECE_BYTES).nth(part);
        let read = read.unwrap_or_default().to_vec();
        if open.unread.is_empty() {
            open.state = Vec::new();
        }
        if let Some(reading) = open.reading.take() {
            let _over = reading.send(());
        }
        Ok(Some(read))
    }

    pub async fn change(&self, live_id: &str, piece: Piece<'_>) -> Result<Option<u64>, DocRefusal> {
        let live = self.live(live_id)?;
        self.hub.docs.change(&live, piece).await
    }

    pub async fn presence(&self, live_id: &str, data: Vec<u8>) -> Result<(), DocRefusal> {
        let live = self.live(live_id)?;
        let data = (!data.is_empty()).then_some(data);
        self.hub.docs.presence(&live, data).await
    }

    pub async fn done(&self, live_id: &str) -> Result<u32, DocRefusal> {
        let live = match self.live(live_id) {
            Ok(live) => live,
            Err(DocRefusal::Ended) => self
                .hub
                .binary_lives
                .latest(&self.owner, live_id)
                .ok_or(DocRefusal::Ended)?,
            Err(other) => return Err(other),
        };
        self.hub.docs.done(&live).await
    }

    pub async fn leave(&self, live_id: &str) {
        let left = self.opened.lock().remove(live_id);
        if let Some(open) = left {
            self.hub.docs.leave(&open.live).await;
        }
    }
}

impl Drop for DocDesk {
    fn drop(&mut self) {
        let left: Vec<LiveId> = self
            .opened
            .lock()
            .drain()
            .map(|(_, one)| one.live)
            .collect();
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let docs = self.hub.docs.clone();
        runtime.spawn(async move {
            for live in left {
                docs.leave(&live).await;
            }
        });
    }
}
