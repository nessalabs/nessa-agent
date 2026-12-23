use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use nessa_cloud_contract::{
    AnyoneMay, ChangePageOptionsRequest, ChangePageReachRequest, CreatePageRequest,
    DeletePageRequest, Draft, KeyRef, LimitedUse, LivePage, LiveSettingsRequest, Mode,
    NewPageReach, PageAccess, PageKind, PageLink, PageOptions, PageReach, PageRole, PageStanding,
    PageVisitDay, PageVisits, Refusal, Release, ReleaseContent, ReleaseSummary, ReleaseSummaryPage,
    ReplaceLinkRequest, StartReleaseRequest, SwitchPageRequest, TakeDownPageRequest, VisitSources,
};

use tokio::sync::oneshot;

use crate::application::{Builder, Builders, Caller, LedgerUnavailable, Listed, PagesService};
use crate::domain::{digest, Access, Page, PageProblem, Refused, ServiceProblem};

const TRIES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Operation {
    Create,
    ListPages,
    Read,
    Switch,
    TakeDown,
    Reach,
    Link,
    ReplaceLink,
    Options,
    Delete,
    Start,
    Upload,
    ListReleases,
    Visits,
    Live,
    LiveSettings,
    Members,
}

#[derive(Clone, Debug)]
pub enum Fault {
    NeverSent,
    LostOnTheWay,
    AnswerLost,
    ArrivesLater,
    Refused(Refusal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    Asked,
    Answered,
}

struct Link {
    secret: String,
    key: Option<KeyRef>,
    since_ms: u64,
}

struct Held {
    page: Page,
    link: Option<Link>,
    name: Option<String>,
    made_by: String,
    addresses: Vec<String>,
    releases: Vec<Release>,
    files: BTreeMap<String, Vec<u8>>,
    started: HashMap<String, String>,
    together: bool,
    anyone: Option<AnyoneMay>,
    live_revision: u64,
    generation: u64,
    has_content: bool,
    role: PageRole,
    waits_for_a_look: bool,
}

struct World {
    username: Option<String>,
    most_pages: usize,
    now_ms: u64,
    count: u64,
    pages: Vec<Held>,
    addresses: BTreeSet<String>,
    keys_used: BTreeSet<String>,
    answered: HashMap<String, (String, Result<Page, Box<Refusal>>)>,
    live_answered: HashMap<String, (String, LivePage)>,
    faults: HashMap<Operation, VecDeque<Fault>>,
    waits: HashMap<(Operation, Stage), oneshot::Receiver<()>>,
    late: Vec<Call>,
    calls: Vec<Operation>,
    switches: Vec<(String, String)>,
    restored_first: Vec<String>,
    closes_draft_first: bool,
    created: usize,
}

#[derive(Clone)]
enum Call {
    Create(CreatePageRequest),
    Switch(String, SwitchPageRequest),
    TakeDown(String, TakeDownPageRequest),
    Reach(String, ChangePageReachRequest),
    ReplaceLink(String, ReplaceLinkRequest),
    Options(String, ChangePageOptionsRequest),
    Delete(String, DeletePageRequest),
}

pub struct PagesStandIn {
    account: String,
    world: Mutex<World>,
}

fn message() -> String {
    "Refused.".to_owned()
}

fn not_found() -> Box<Refusal> {
    Box::new(Refusal::NotFound { message: message() })
}

fn no<Answer>(refusal: Refusal) -> Result<Answer, Box<Refusal>> {
    Err(Box::new(refusal))
}

fn digests(content: &ReleaseContent) -> BTreeSet<String> {
    match content {
        ReleaseContent::Public { files } => files.iter().map(|file| file.digest.clone()).collect(),
        ReleaseContent::Private { files, .. } => {
            files.iter().map(|file| file.digest.clone()).collect()
        }
    }
}

impl PagesStandIn {
    pub fn new(account: &str, username: Option<&str>) -> Self {
        Self {
            account: account.to_owned(),
            world: Mutex::new(World {
                username: username.map(str::to_owned),
                most_pages: 100,
                now_ms: 1_765_000_000_000,
                count: 0,
                pages: Vec::new(),
                addresses: BTreeSet::new(),
                keys_used: BTreeSet::new(),
                answered: HashMap::new(),
                live_answered: HashMap::new(),
                faults: HashMap::new(),
                waits: HashMap::new(),
                late: Vec::new(),
                calls: Vec::new(),
                switches: Vec::new(),
                restored_first: Vec::new(),
                closes_draft_first: false,
                created: 0,
            }),
        }
    }

    fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn next(&self, operation: Operation, fault: Fault) {
        self.world()
            .faults
            .entry(operation)
            .or_default()
            .push_back(fault);
    }

    pub fn allow_pages(&self, most: usize) {
        self.world().most_pages = most;
    }

    pub fn hold_address(&self, address: &str) {
        self.world().addresses.insert(address.to_owned());
    }

    pub fn holds_address(&self, address: &str) -> bool {
        self.world().addresses.contains(address)
    }

    pub fn forget_answers(&self) {
        let mut world = self.world();
        world.answered.clear();
        world.live_answered.clear();
    }

    pub fn restore_before_next_switch(&self, first: &str, then: &str) {
        self.world().restored_first = vec![first.to_owned(), then.to_owned()];
    }

    pub fn close_draft_before_next_switch(&self) {
        self.world().closes_draft_first = true;
    }

    pub fn close_draft(&self, page: &str) {
        if let Ok(held) = self.world().held(page) {
            held.page.draft = None;
        }
    }

    pub fn calls(&self) -> Vec<Operation> {
        self.world().calls.clone()
    }

    pub fn created(&self) -> usize {
        self.world().created
    }

    pub fn switches(&self) -> Vec<(String, String)> {
        self.world().switches.clone()
    }

    pub fn file(&self, page: &str, digest: &str) -> Option<Vec<u8>> {
        self.world().held(page).ok()?.files.get(digest).cloned()
    }

    pub fn release(&self, page: &str, release: &str) -> Option<Release> {
        self.world()
            .held(page)
            .ok()?
            .releases
            .iter()
            .find(|held| held.release == release)
            .cloned()
    }

    pub fn wait_once(&self, operation: Operation, stage: Stage) -> oneshot::Sender<()> {
        let (go_on, waits) = oneshot::channel();
        self.world().waits.insert((operation, stage), waits);
        go_on
    }

    async fn waited(&self, operation: Operation, stage: Stage) {
        let waits = self.world().waits.remove(&(operation, stage));
        if let Some(waits) = waits {
            let _ = waits.await;
        }
    }

    pub fn stop(&self, page: &str) {
        if let Ok(held) = self.world().held(page) {
            held.page.stopped_by_nessa = true;
            held.page.revision += 1;
        }
    }

    pub fn write_content(&self, page: &str) {
        if let Ok(held) = self.world().held(page) {
            held.has_content = true;
        }
    }

    pub fn set_draft(&self, page: &str, release: &str) {
        let account = self.account.clone();
        if let Ok(held) = self.world().held(page) {
            held.page.draft = Some(Draft {
                release: release.to_owned(),
                room: format!("room_{release}"),
                address: format!("draft-{release}"),
                url: format!("https://draft-{release}.nessa.page"),
                over: None,
                by: account,
                at_ms: 1,
            });
        }
    }

    pub fn invite_as(&self, page: &str, role: PageRole) {
        if let Ok(held) = self.world().held(page) {
            held.role = role;
            held.waits_for_a_look = true;
        }
    }

    pub fn touch(&self, page: &str) {
        if let Ok(held) = self.world().held(page) {
            held.page.revision += 1;
        }
    }

    pub fn set_access_elsewhere(&self, page: &str, access: Access) {
        let revision = self
            .world()
            .held(page)
            .map(|held| held.page.revision)
            .unwrap_or_default();
        let _ = self.world().apply(Call::Reach(
            page.to_owned(),
            ChangePageReachRequest {
                request_id: format!("elsewhere_{revision}"),
                revision,
                to: match access {
                    Access::Public { name } => NewPageReach::Public { name },
                    Access::Link => NewPageReach::Link {
                        key: Some(KeyRef {
                            key: format!("key_elsewhere_{revision}"),
                            version: 1,
                        }),
                    },
                    Access::Private => NewPageReach::Private,
                },
            },
        ));
    }

    pub fn deliver_late(&self) {
        let mut world = self.world();
        for call in std::mem::take(&mut world.late) {
            let _ = world.apply(call);
        }
    }

    fn arrive<Answer>(
        &self,
        operation: Operation,
        late: Option<&Call>,
        mut work: impl FnMut(&mut World) -> Result<Answer, Box<Refusal>>,
    ) -> Result<Answer, ServiceProblem> {
        let mut world = self.world();
        let mut maybe_done = false;
        for _ in 0..TRIES {
            world.calls.push(operation);
            let fault = world
                .faults
                .get_mut(&operation)
                .and_then(VecDeque::pop_front);
            let refusal = match fault {
                Some(Fault::NeverSent) => continue,
                Some(Fault::LostOnTheWay) => {
                    maybe_done = true;
                    continue;
                }
                Some(Fault::ArrivesLater) => {
                    world.late.extend(late.cloned());
                    maybe_done = true;
                    continue;
                }
                Some(Fault::AnswerLost) => {
                    let _ = work(&mut world);
                    maybe_done = true;
                    continue;
                }
                Some(Fault::Refused(refusal)) => Box::new(refusal),
                None => match work(&mut world) {
                    Ok(answer) => return Ok(answer),
                    Err(refusal) => refusal,
                },
            };
            return Err(ServiceProblem::Refused(Refused {
                refusal,
                maybe_done,
            }));
        }
        Err(if maybe_done {
            ServiceProblem::Lost
        } else {
            ServiceProblem::NotSent
        })
    }

    fn change(&self, operation: Operation, call: Call) -> Result<Page, ServiceProblem> {
        self.arrive(operation, Some(&call), |world| world.apply(call.clone()))
    }
}

impl World {
    fn held(&mut self, page: &str) -> Result<&mut Held, Box<Refusal>> {
        self.pages
            .iter_mut()
            .find(|held| held.page.page == page)
            .ok_or_else(not_found)
    }

    fn next_id(&mut self, kind: &str) -> String {
        self.count += 1;
        format!("{kind}_{:032}", self.count)
    }

    fn tick(&mut self) -> u64 {
        self.now_ms += 1000;
        self.now_ms
    }

    fn address(&mut self, to: &NewPageReach, own: &[String]) -> Result<String, Box<Refusal>> {
        match to {
            NewPageReach::Private | NewPageReach::Link { .. } => {
                self.count += 1;
                Ok(format!("r{:011}", self.count))
            }
            NewPageReach::Public { name } => {
                let Some(username) = &self.username else {
                    return no(Refusal::UsernameNeeded { message: message() });
                };
                let address = format!("{name}-{username}");
                if self.addresses.contains(&address) && !own.contains(&address) {
                    return no(Refusal::AddressTaken {
                        message: message(),
                        address,
                    });
                }
                self.addresses.insert(address.clone());
                Ok(address)
            }
        }
    }

    fn apply(&mut self, call: Call) -> Result<Page, Box<Refusal>> {
        let (request, body) = match &call {
            Call::Create(ask) => (&ask.request_id, serde_json::to_string(ask)),
            Call::Switch(page, ask) => (&ask.request_id, serde_json::to_string(&(page, ask))),
            Call::TakeDown(page, ask) => (&ask.request_id, serde_json::to_string(&(page, ask))),
            Call::Reach(page, ask) => (&ask.request_id, serde_json::to_string(&(page, ask))),
            Call::ReplaceLink(page, ask) => (&ask.request_id, serde_json::to_string(&(page, ask))),
            Call::Options(page, ask) => (&ask.request_id, serde_json::to_string(&(page, ask))),
            Call::Delete(page, ask) => (&ask.request_id, serde_json::to_string(&(page, ask))),
        };
        let (request, body) = (request.clone(), body.unwrap_or_default());
        if let Some((held, answer)) = self.answered.get(&request) {
            return if *held == body {
                answer.clone()
            } else {
                no(Refusal::RequestReused { message: message() })
            };
        }
        let answer = self.decide(call);
        if answer.is_ok() {
            self.answered.insert(request, (body, answer.clone()));
        }
        answer
    }

    fn at(&mut self, page: &str, revision: u64) -> Result<(), Box<Refusal>> {
        let held = self.held(page)?;
        if held.page.revision == revision {
            return Ok(());
        }
        no(Refusal::Changed {
            message: message(),
            current: held.page.revision,
        })
    }

    fn decide(&mut self, call: Call) -> Result<Page, Box<Refusal>> {
        match call {
            Call::Create(ask) => self.create(ask),
            Call::Switch(page, ask) => {
                for release in std::mem::take(&mut self.restored_first) {
                    let revision = self.held(&page)?.page.revision;
                    let request_id = format!("elsewhere_{revision}");
                    let elsewhere = SwitchPageRequest {
                        request_id,
                        revision,
                        release,
                        from_draft: false,
                    };
                    self.decide(Call::Switch(page.clone(), elsewhere))?;
                }
                if std::mem::take(&mut self.closes_draft_first) {
                    self.held(&page)?.page.draft = None;
                }
                self.at(&page, ask.revision)?;
                let now = self.tick();
                let held = self.held(&page)?;
                if held.page.stopped_by_nessa {
                    return no(Refusal::PageStopped { message: message() });
                }
                let release = held
                    .releases
                    .iter_mut()
                    .find(|kept| kept.release == ask.release)
                    .ok_or(Refusal::ReleaseGone { message: message() })?;
                if !release.missing.is_empty() {
                    return no(Refusal::ReleaseIncomplete {
                        message: message(),
                        missing: release.missing.clone(),
                    });
                }
                if matches!(&held.page.standing, PageStanding::Live { release, .. } if *release == ask.release)
                {
                    return Ok(held.page.clone());
                }
                let draft = held.page.draft.as_ref();
                if ask.from_draft && draft.is_none_or(|draft| draft.release != ask.release) {
                    return no(Refusal::DraftChanged {
                        message: message(),
                        current: held.page.draft.clone(),
                    });
                }
                if draft.is_some_and(|draft| draft.release == ask.release) {
                    held.page.draft = None;
                }
                release.last_live_at_ms = Some(now);
                held.page.standing = PageStanding::Live {
                    release: ask.release.clone(),
                    since_ms: now,
                };
                held.page.revision += 1;
                let answer = held.page.clone();
                self.switches.push((page, ask.release));
                Ok(answer)
            }
            Call::TakeDown(page, ask) => {
                self.at(&page, ask.revision)?;
                let now = self.tick();
                let held = self.held(&page)?;
                if !matches!(held.page.standing, PageStanding::Live { .. }) {
                    return no(Refusal::NotLive { message: message() });
                }
                held.page.standing = PageStanding::TakenDown { since_ms: now };
                held.page.revision += 1;
                Ok(held.page.clone())
            }
            Call::Reach(page, ask) => {
                self.at(&page, ask.revision)?;
                let held = self.held(&page)?;
                let reach = reach_of(&ask.to);
                if held.page.reach == reach && reach != PageReach::Link {
                    return no(Refusal::InvalidRequest {
                        message: message(),
                        field: Some("to".to_owned()),
                    });
                }
                let own = held.addresses.clone();
                if let NewPageReach::Link { key: Some(key) } = &ask.to {
                    if !self.keys_used.insert(key.key.clone()) {
                        return no(Refusal::InvalidRequest {
                            message: message(),
                            field: Some("to.key".to_owned()),
                        });
                    }
                }
                let address = self.address(&ask.to, &own)?;
                let room = self.next_id("room");
                let secret = self.next_id("secret");
                let now = self.tick();
                let held = self.held(&page)?;
                held.link = match &ask.to {
                    NewPageReach::Link { key } => Some(Link {
                        secret,
                        key: key.clone(),
                        since_ms: now,
                    }),
                    _ => None,
                };
                held.page.reach = reach;
                held.page.locked = is_locked(&ask.to);
                held.name = match ask.to {
                    NewPageReach::Public { name } => Some(name),
                    _ => None,
                };
                held.page.url = url(&address, reach);
                held.addresses.push(address.clone());
                held.page.address = address;
                held.page.room = room;
                held.page.options.searchable = false;
                if held.page.standing != PageStanding::Unpublished {
                    held.page.standing = PageStanding::TakenDown { since_ms: now };
                }
                held.page.revision += 1;
                held.releases.clear();
                held.files.clear();
                held.started.clear();
                held.anyone = None;
                held.generation += 1;
                held.live_revision += 1;
                Ok(held.page.clone())
            }
            Call::ReplaceLink(page, ask) => {
                self.at(&page, ask.revision)?;
                let secret = self.next_id("secret");
                let now = self.tick();
                let held = self.held(&page)?;
                let Some(link) = &mut held.link else {
                    return no(Refusal::NotLinkOnly {
                        message: message(),
                        reach: held.page.reach,
                    });
                };
                link.secret = secret;
                link.since_ms = now;
                held.page.revision += 1;
                Ok(held.page.clone())
            }
            Call::Delete(page, ask) => {
                self.at(&page, ask.revision)?;
                let gone = self.held(&page)?.page.clone();
                self.pages.retain(|held| held.page.page != page);
                Ok(gone)
            }
            Call::Options(page, ask) => {
                self.at(&page, ask.revision)?;
                let held = self.held(&page)?;
                if ask.options.searchable && held.page.reach != PageReach::Public {
                    return no(Refusal::WrongMode {
                        message: message(),
                        mode: Mode::Private,
                    });
                }
                held.page.options = ask.options;
                held.page.revision += 1;
                Ok(held.page.clone())
            }
        }
    }

    fn create(&mut self, ask: CreatePageRequest) -> Result<Page, Box<Refusal>> {
        if let Some(held) = self
            .pages
            .iter()
            .find(|held| held.made_by == ask.request_id)
        {
            return Ok(held.page.clone());
        }
        if self.pages.len() >= self.most_pages {
            return no(Refusal::OverLimit {
                message: message(),
                limit: LimitedUse::Pages,
                allowed: self.most_pages as u64,
                used: self.pages.len() as u64,
                asked: 1,
                tier_helps: false,
                while_new: false,
                resets_at_ms: None,
            });
        }
        let to = match ask.access {
            PageAccess::Public { name } => NewPageReach::Public { name },
            PageAccess::Private => NewPageReach::Private,
        };
        let address = self.address(&to, &[])?;
        let reach = reach_of(&to);
        let page = Page {
            page: self.next_id("page"),
            kind: ask.kind,
            url: url(&address, reach),
            address,
            reach,
            locked: is_locked(&to),
            options: PageOptions {
                copies: false,
                searchable: false,
            },
            listing: None,
            room: self.next_id("room"),
            standing: PageStanding::Unpublished,
            draft: None,
            stopped_by_nessa: false,
            revision: 1,
            created_at_ms: self.tick(),
        };
        self.created += 1;
        self.pages.push(Held {
            link: None,
            name: match to {
                NewPageReach::Public { name } => Some(name),
                _ => None,
            },
            made_by: ask.request_id,
            addresses: vec![page.address.clone()],
            releases: Vec::new(),
            files: BTreeMap::new(),
            started: HashMap::new(),
            together: false,
            anyone: None,
            live_revision: 1,
            generation: 1,
            has_content: false,
            role: PageRole::Owner,
            waits_for_a_look: false,
            page: page.clone(),
        });
        Ok(page)
    }

    fn start(
        &mut self,
        account: &str,
        page: &str,
        ask: &StartReleaseRequest,
    ) -> Result<Release, Box<Refusal>> {
        let now = self.tick();
        let id = self.next_id("release");
        let held = self.held(page)?;
        if let Some(found) = held.started.get(&ask.request_id) {
            let mut found = held
                .releases
                .iter()
                .find(|kept| kept.release == *found)
                .cloned()
                .ok_or(Refusal::ReleaseGone { message: message() })?;
            if found.content != ask.content {
                return no(Refusal::RequestReused { message: message() });
            }
            found.missing.retain(|file| !held.files.contains_key(file));
            return Ok(found);
        }
        if held.page.stopped_by_nessa {
            return no(Refusal::PageStopped { message: message() });
        }
        let (mode, wanted): (Mode, BTreeSet<String>) = match &ask.content {
            ReleaseContent::Public { files } => {
                let start = match held.page.kind {
                    PageKind::App => "index.html",
                    PageKind::Doc => "index.md",
                };
                if !files.iter().any(|file| file.path == start) {
                    return no(Refusal::InvalidRequest {
                        message: message(),
                        field: Some("content.files".to_owned()),
                    });
                }
                (Mode::Public, digests(&ask.content))
            }
            ReleaseContent::Private { files, index, .. } => {
                if !files.iter().any(|file| file.digest == *index) {
                    return no(Refusal::InvalidRequest {
                        message: message(),
                        field: Some("content.index".to_owned()),
                    });
                }
                (Mode::Private, digests(&ask.content))
            }
        };
        if mode != mode_of(&held.page) {
            return no(Refusal::WrongMode {
                message: message(),
                mode: mode_of(&held.page),
            });
        }
        let locks = match &ask.content {
            ReleaseContent::Private { key, .. } => Some(key),
            ReleaseContent::Public { .. } => None,
        };
        let in_link = held.link.as_ref().and_then(|link| link.key.as_ref());
        if in_link.is_some() && in_link != locks {
            return no(Refusal::InvalidRequest {
                message: message(),
                field: Some("content.key".to_owned()),
            });
        }
        let release = Release {
            release: id.clone(),
            created_by: account.to_owned(),
            created_at_ms: now,
            last_live_at_ms: None,
            content: ask.content.clone(),
            missing: wanted
                .into_iter()
                .filter(|file| !held.files.contains_key(file))
                .collect(),
        };
        held.started.insert(ask.request_id.clone(), id);
        held.releases.push(release.clone());
        Ok(release)
    }

    fn live(&mut self, page: &str) -> Result<LivePage, Box<Refusal>> {
        let held = self.held(page)?;
        held.waits_for_a_look = false;
        Ok(LivePage {
            page: page.to_owned(),
            room: held.page.room.clone(),
            revision: held.live_revision,
            mode: mode_of(&held.page),
            together: held.together,
            anyone: held.anyone,
            key: held.link.as_ref().and_then(|link| link.key.clone()),
            generation: held.generation,
            role: Some(held.role),
            live_role: Some(held.role),
            keys_needed: None,
            moved_from: None,
            waits_for_content: None,
            has_content: Some(held.has_content),
        })
    }
}

fn url(address: &str, reach: PageReach) -> String {
    match reach {
        PageReach::Private => format!("https://nessa.page/p/{address}"),
        PageReach::Link | PageReach::Public => format!("https://{address}.nessa.page"),
    }
}

const fn reach_of(to: &NewPageReach) -> PageReach {
    match to {
        NewPageReach::Public { .. } => PageReach::Public,
        NewPageReach::Link { .. } => PageReach::Link,
        NewPageReach::Private => PageReach::Private,
    }
}

const fn is_locked(to: &NewPageReach) -> bool {
    matches!(
        to,
        NewPageReach::Private | NewPageReach::Link { key: Some(_) }
    )
}

const fn mode_of(page: &Page) -> Mode {
    if page.locked {
        Mode::Private
    } else {
        Mode::Public
    }
}

fn link_of(held: &Held) -> Result<PageLink, Box<Refusal>> {
    let Page {
        page,
        revision,
        address,
        ..
    } = held.page.clone();
    let Some(Link {
        secret,
        key,
        since_ms,
    }) = &held.link
    else {
        return no(Refusal::NotLinkOnly {
            message: message(),
            reach: held.page.reach,
        });
    };
    Ok(PageLink {
        url: format!("https://{address}.nessa.page/_nessa/link/{secret}"),
        page,
        revision,
        address,
        secret: secret.clone(),
        key: key.clone(),
        link_since_ms: *since_ms,
    })
}

#[async_trait]
impl PagesService for PagesStandIn {
    async fn create_page(&self, request: &CreatePageRequest) -> Result<Page, ServiceProblem> {
        self.change(Operation::Create, Call::Create(request.clone()))
    }

    async fn list_pages(&self, after: Option<&str>) -> Result<Listed, ServiceProblem> {
        self.waited(Operation::ListPages, Stage::Asked).await;
        let answer = self.arrive(Operation::ListPages, None, |world| {
            let from: usize = after.and_then(|after| after.parse().ok()).unwrap_or(0);
            let items: Vec<Page> = world
                .pages
                .iter()
                .rev()
                .skip(from)
                .take(2)
                .map(|held| held.page.clone())
                .collect();
            let end = from + items.len();
            Ok(Listed {
                next: (end < world.pages.len()).then(|| end.to_string()),
                items,
            })
        });
        self.waited(Operation::ListPages, Stage::Answered).await;
        answer
    }

    async fn read_page(&self, page: &str) -> Result<Page, ServiceProblem> {
        self.waited(Operation::Read, Stage::Asked).await;
        let answer = self.arrive(Operation::Read, None, |world| match world.held(page)? {
            held if held.waits_for_a_look => Err(not_found()),
            held => Ok(held.page.clone()),
        });
        self.waited(Operation::Read, Stage::Answered).await;
        answer
    }

    async fn switch_page(
        &self,
        page: &str,
        request: &SwitchPageRequest,
    ) -> Result<Page, ServiceProblem> {
        self.change(
            Operation::Switch,
            Call::Switch(page.to_owned(), request.clone()),
        )
    }

    async fn take_down_page(
        &self,
        page: &str,
        request: &TakeDownPageRequest,
    ) -> Result<Page, ServiceProblem> {
        self.change(
            Operation::TakeDown,
            Call::TakeDown(page.to_owned(), request.clone()),
        )
    }

    async fn change_page_reach(
        &self,
        page: &str,
        request: &ChangePageReachRequest,
    ) -> Result<Page, ServiceProblem> {
        self.change(
            Operation::Reach,
            Call::Reach(page.to_owned(), request.clone()),
        )
    }

    async fn page_link(&self, page: &str) -> Result<PageLink, ServiceProblem> {
        self.arrive(Operation::Link, None, |world| link_of(world.held(page)?))
    }

    async fn replace_link(
        &self,
        page: &str,
        request: &ReplaceLinkRequest,
    ) -> Result<PageLink, ServiceProblem> {
        self.change(
            Operation::ReplaceLink,
            Call::ReplaceLink(page.to_owned(), request.clone()),
        )?;
        let mut world = self.world();
        world
            .held(page)
            .and_then(|held| link_of(held))
            .map_err(|refusal| {
                ServiceProblem::Refused(Refused {
                    refusal,
                    maybe_done: false,
                })
            })
    }

    async fn change_page_options(
        &self,
        page: &str,
        request: &ChangePageOptionsRequest,
    ) -> Result<Page, ServiceProblem> {
        self.change(
            Operation::Options,
            Call::Options(page.to_owned(), request.clone()),
        )
    }

    async fn delete_page(
        &self,
        page: &str,
        request: &DeletePageRequest,
    ) -> Result<(), ServiceProblem> {
        self.change(
            Operation::Delete,
            Call::Delete(page.to_owned(), request.clone()),
        )
        .map(|_| ())
    }

    async fn start_release(
        &self,
        page: &str,
        request: &StartReleaseRequest,
    ) -> Result<Release, ServiceProblem> {
        self.arrive(Operation::Start, None, |world| {
            world.start(&self.account, page, request)
        })
    }

    async fn upload_file(
        &self,
        page: &str,
        release: &str,
        name: &str,
        bytes: &[u8],
    ) -> Result<(), ServiceProblem> {
        self.waited(Operation::Upload, Stage::Asked).await;
        self.arrive(Operation::Upload, None, |world| {
            let held = world.held(page)?;
            if held.page.stopped_by_nessa {
                return no(Refusal::PageStopped { message: message() });
            }
            let kept = held
                .releases
                .iter_mut()
                .find(|kept| kept.release == release)
                .ok_or(Refusal::ReleaseGone { message: message() })?;
            if !digests(&kept.content).contains(name) {
                return no(Refusal::InvalidRequest {
                    message: message(),
                    field: Some("digest".to_owned()),
                });
            }
            if digest(bytes) != name {
                return no(Refusal::WrongDigest { message: message() });
            }
            kept.missing.retain(|file| file != name);
            held.files.insert(name.to_owned(), bytes.to_vec());
            Ok(())
        })
    }

    async fn list_releases(
        &self,
        page: &str,
        after: Option<&str>,
    ) -> Result<ReleaseSummaryPage, ServiceProblem> {
        self.arrive(Operation::ListReleases, None, |world| {
            let from: usize = after.and_then(|after| after.parse().ok()).unwrap_or(0);
            let held = world.held(page)?;
            let items: Vec<ReleaseSummary> = held
                .releases
                .iter()
                .rev()
                .skip(from)
                .take(2)
                .map(|kept| ReleaseSummary {
                    release: kept.release.clone(),
                    created_by: kept.created_by.clone(),
                    created_at_ms: kept.created_at_ms,
                    last_live_at_ms: kept.last_live_at_ms,
                })
                .collect();
            let end = from + items.len();
            Ok(ReleaseSummaryPage {
                next: (end < held.releases.len()).then(|| end.to_string()),
                items,
            })
        })
    }

    async fn visits(&self, page: &str) -> Result<PageVisits, ServiceProblem> {
        self.arrive(Operation::Visits, None, |world| {
            let now = world.now_ms;
            world.held(page)?;
            Ok(PageVisits {
                page: page.to_owned(),
                days: [(1_764_892_800_000, 3), (1_764_979_200_000, 8)]
                    .map(|(start_ms, opens)| PageVisitDay {
                        start_ms,
                        opens,
                        from: VisitSources {
                            direct: opens,
                            whatsapp: 0,
                            email: 0,
                            search: 0,
                            other: 0,
                        },
                    })
                    .to_vec(),
                people_this_week: 5,
                people_this_month: 5,
                read_at_ms: now,
            })
        })
    }

    async fn live_page(&self, page: &str) -> Result<LivePage, ServiceProblem> {
        self.arrive(Operation::Live, None, |world| world.live(page))
    }

    async fn change_live_settings(
        &self,
        page: &str,
        request: &LiveSettingsRequest,
    ) -> Result<LivePage, ServiceProblem> {
        self.arrive(Operation::LiveSettings, None, |world| {
            let body = serde_json::to_string(&(page, request)).unwrap_or_default();
            if let Some((held, answer)) = world.live_answered.get(&request.request_id) {
                return if *held == body {
                    Ok(answer.clone())
                } else {
                    no(Refusal::RequestReused { message: message() })
                };
            }
            let held = world.held(page)?;
            if held.live_revision != request.revision {
                return no(Refusal::Changed {
                    message: message(),
                    current: held.live_revision,
                });
            }
            let writes = matches!(request.anyone, Some(AnyoneMay::Edit | AnyoneMay::Comment));
            if request.anyone.is_some() && held.page.reach == PageReach::Private
                || writes && held.page.kind == PageKind::Doc
            {
                return no(Refusal::InvalidRequest {
                    message: message(),
                    field: Some("anyone".to_owned()),
                });
            }
            held.together = request.together;
            held.anyone = request.anyone;
            held.live_revision += 1;
            let answer = world.live(page)?;
            world
                .live_answered
                .insert(request.request_id.clone(), (body, answer.clone()));
            Ok(answer)
        })
    }
}

pub struct JustMe {
    account: String,
}

impl JustMe {
    pub fn new(account: &str) -> Self {
        Self {
            account: account.to_owned(),
        }
    }
}

#[async_trait]
impl Builders for JustMe {
    async fn everyone(&self, _page: &str) -> Vec<Builder> {
        vec![Builder {
            person: "person_me".to_owned(),
            role: PageRole::Owner,
            account: self.account.clone(),
            name: Some("Saurav".to_owned()),
        }]
    }

    async fn has_what_is_live(
        &self,
        _caller: &Caller,
        _page: &Page,
        _artifact: &str,
        _version: u32,
    ) -> Result<bool, PageProblem> {
        Ok(true)
    }

    async fn release_has_what_is_live(
        &self,
        _page: &Page,
        _release: &str,
    ) -> Result<bool, PageProblem> {
        Ok(true)
    }

    async fn version_with(
        &self,
        _caller: &Caller,
        _page: &str,
        _artifact: &str,
        _release: &str,
    ) -> Result<Option<u32>, PageProblem> {
        Ok(None)
    }

    async fn made(
        &self,
        _page: &str,
        _release: &str,
        _digest: &str,
    ) -> Result<(), LedgerUnavailable> {
        Ok(())
    }

    async fn page_is_gone(&self, _page: &str) -> Result<(), LedgerUnavailable> {
        Ok(())
    }
}
