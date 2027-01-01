use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use nessa_contract_services::shapes::{FoundServer, ServicesListFoundResult};
use nessa_found_servers_talk::{Answer, Listening, Question, MOST_PORTS};
use nessa_gateway_readers::{Reader, MOST_READERS};
use nessa_ports::{Identity, Inventory, Listener, SnapshotError};
use tokio::sync::{watch, Semaphore, SemaphorePermit};

const ONLY_GENERATION: u64 = 1;

pub struct FoundServers {
    looker: Arc<dyn Reader<Question, Answer>>,
    nessa: u32,
    room: Semaphore,
    folders: Mutex<HashMap<String, Folder>>,
}

struct Folder {
    inventory: Inventory,
    listening: BTreeMap<Identity, Listening>,
    more: bool,
    last: u64,
    under_way: usize,
}

struct Look<'a> {
    servers: &'a FoundServers,
    folder: &'a str,
    name: Identity,
    number: u64,
}

impl FoundServers {
    pub fn new(looker: Arc<dyn Reader<Question, Answer>>, nessa: u32) -> Arc<Self> {
        Arc::new(Self {
            looker,
            nessa,
            room: Semaphore::new(MOST_READERS),
            folders: Mutex::default(),
        })
    }

    fn folders(&self) -> MutexGuard<'_, HashMap<String, Folder>> {
        self.folders.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) async fn place(&self) -> Option<SemaphorePermit<'_>> {
        self.room.acquire().await.ok()
    }

    pub(crate) async fn in_folder(
        &self,
        _place: SemaphorePermit<'_>,
        folder: &Path,
        kept: impl Fn() -> HashSet<u32> + Send,
    ) -> Option<ServicesListFoundResult> {
        let folder = folder.to_str()?;
        let look = self.begin(folder)?;
        let mut left_out = kept();
        let (_going, stop) = watch::channel(false);
        let question = Question {
            folder: folder.to_owned(),
            nessa: self.nessa,
        };
        let answer = self.looker.read(&question, stop).await.ok()?;
        let Answer::Found { listeners, more } = answer else {
            return None;
        };
        left_out.extend(kept());
        let others = listeners
            .into_iter()
            .filter(|one| !left_out.contains(&one.session));
        look.saw(others, more)
    }

    fn begin<'a>(&'a self, folder: &'a str) -> Option<Look<'a>> {
        let name = Identity::new(folder).ok()?;
        let mut folders = self.folders();
        let of_it = folders.entry(folder.to_owned()).or_insert_with(|| Folder {
            inventory: Inventory::new(name.clone(), ONLY_GENERATION),
            listening: BTreeMap::new(),
            more: false,
            last: 0,
            under_way: 0,
        });
        of_it.last += 1;
        of_it.under_way += 1;
        Some(Look {
            servers: self,
            folder,
            name,
            number: of_it.last,
        })
    }
}

impl Look<'_> {
    fn saw(
        self,
        listening: impl Iterator<Item = Listening>,
        more: bool,
    ) -> Option<ServicesListFoundResult> {
        let mut listeners = Vec::new();
        let mut by_name = BTreeMap::new();
        for one in listening {
            let name = Identity::new(format!("{}/{}/{}", one.process, one.address, one.port));
            let name = name.ok()?;
            listeners.push(Listener::new(name.clone(), one.address, one.port).ok()?);
            by_name.insert(name, one);
        }
        let mut folders = self.servers.folders();
        let folder = folders.get_mut(self.folder)?;
        let inventory = &mut folder.inventory;
        match inventory.apply(&self.name, ONLY_GENERATION, self.number, listeners) {
            Ok(_) => (folder.listening, folder.more) = (by_name, more),
            Err(SnapshotError::StaleRevision) => {}
            Err(why) => {
                tracing::warn!(?why, "a look for servers could not be taken in");
                return None;
            }
        }
        Some(folder.told())
    }
}

impl Drop for Look<'_> {
    fn drop(&mut self) {
        let mut folders = self.servers.folders();
        if let Some(folder) = folders.get_mut(self.folder) {
            folder.under_way -= 1;
            if folder.under_way == 0 {
                folders.remove(self.folder);
            }
        }
    }
}

impl Folder {
    fn told(&self) -> ServicesListFoundResult {
        let mut by_port: BTreeMap<u16, (bool, &Listening)> = BTreeMap::new();
        for listener in self.inventory.listeners() {
            let Some(one) = self.listening.get(listener.id()) else {
                continue;
            };
            let this = (is_localhost(listener.address()), one);
            let best = by_port.entry(listener.port().get()).or_insert(this);
            if (!this.0, one.process) < (!best.0, best.1.process) {
                *best = this;
            }
        }
        let has_more = self.more || by_port.len() > MOST_PORTS;
        let items = by_port.into_iter().take(MOST_PORTS);
        ServicesListFoundResult {
            items: items.map(server).collect(),
            has_more,
        }
    }
}

fn server((port, (on_localhost, one)): (u16, (bool, &Listening))) -> FoundServer {
    FoundServer {
        port: port.into(),
        program: one.program.clone(),
        folder: (!one.folder.is_empty()).then(|| one.folder.clone()),
        on_localhost,
    }
}

fn is_localhost(address: IpAddr) -> bool {
    address.is_unspecified() || address == Ipv4Addr::LOCALHOST || address == Ipv6Addr::LOCALHOST
}

#[cfg(test)]
mod tests;
