use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_cloud_contract::{
    AnyoneMay, CloseDraftRequest, Draft, InviteRequest, InviteRole, LivePage, Member, MemberPage,
    MemberRoleRequest, MemberState, Mode, PageKind, PageOptions, PageReach, PageRecord as Page,
    PageRole, PageStanding, PageToCopy, Person, PublicFile, Release, ReleaseContent,
    ReleaseSummary, ReleaseSummaryPage, RemoveMemberRequest, ReplacedContent, RestoreSaveRequest,
    Save, SavePage, SetDraftRequest,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use tokio::sync::{Notify, Semaphore};

use super::hold;
use crate::application::Pages;
use crate::domain::{digest_of, start_file, PagesProblem};

type Answer<Value> = Result<Value, PagesProblem>;

const PAGE: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Offline,
    AnswerLost,
    Malformed,
    SignedOut,
    Forgotten,
}

struct Stored {
    page: Page,
    releases: Vec<Release>,
    files: BTreeMap<String, Vec<u8>>,
    people: Vec<Member>,
    saves: Vec<Save>,
    live_revision: u64,
}

#[derive(Default)]
struct World {
    pages: BTreeMap<String, Stored>,
    requests: BTreeMap<String, (Value, Value)>,
    minted: u64,
    now_ms: u64,
}

#[derive(Default)]
pub struct StandInService {
    world: Mutex<World>,
}

pub struct StandInPages {
    service: Arc<StandInService>,
    account: String,
    faults: Mutex<BTreeMap<&'static str, VecDeque<Option<Fault>>>>,
    calls: Mutex<Vec<(&'static str, String)>>,
    gate: Semaphore,
    waiting: Notify,
}

impl World {
    fn mint(&mut self, prefix: &str) -> String {
        self.minted += 1;
        format!("{prefix}_{:032x}", self.minted)
    }

    fn tick(&mut self) -> u64 {
        self.now_ms += 1;
        self.now_ms
    }

    fn stored(&mut self, page: &str) -> Answer<&mut Stored> {
        self.pages.get_mut(page).ok_or(PagesProblem::NotFound)
    }

    fn once<Out: Serialize + DeserializeOwned>(
        &mut self,
        request_id: &str,
        asked: &impl Serialize,
        work: impl FnOnce(&mut Self) -> Answer<Out>,
    ) -> Answer<Out> {
        let asked = serde_json::to_value(asked).map_err(|_| PagesProblem::Refused)?;
        if let Some((before, answered)) = self.requests.get(request_id) {
            return if *before == asked {
                serde_json::from_value(answered.clone()).map_err(|_| PagesProblem::Refused)
            } else {
                Err(PagesProblem::RequestReused)
            };
        }
        let answer = work(self)?;
        let answered = serde_json::to_value(&answer).map_err(|_| PagesProblem::Refused)?;
        self.requests
            .insert(request_id.to_owned(), (asked, answered));
        Ok(answer)
    }
}

impl Stored {
    fn role(&self, account: &str) -> Option<PageRole> {
        self.people
            .iter()
            .find(|member| member.account.as_deref() == Some(account))
            .map(|member| member.role)
    }

    fn builds(&self, account: &str) -> Answer<()> {
        match self.role(account) {
            Some(PageRole::Owner | PageRole::Build) => Ok(()),
            Some(_) => Err(PagesProblem::Forbidden),
            None => Err(PagesProblem::NotFound),
        }
    }

    fn owns(&self, account: &str) -> Answer<()> {
        match self.role(account) {
            Some(PageRole::Owner) => Ok(()),
            Some(_) => Err(PagesProblem::Forbidden),
            None => Err(PagesProblem::NotFound),
        }
    }

    fn live(&self) -> LivePage {
        LivePage {
            page: self.page.page.clone(),
            room: self.page.room.clone(),
            revision: self.live_revision,
            mode: if self.page.locked {
                Mode::Private
            } else {
                Mode::Public
            },
            together: true,
            anyone: (self.page.reach == PageReach::Public).then_some(AnyoneMay::View),
            key: None,
            generation: 1,
            role: Some(PageRole::Owner),
            live_role: Some(PageRole::Owner),
            keys_needed: None,
            moved_from: None,
            waits_for_content: None,
            has_content: None,
        }
    }

    fn release(&self, release: &str) -> Answer<&Release> {
        self.releases
            .iter()
            .find(|one| one.release == release)
            .ok_or(PagesProblem::ReleaseGone)
    }
}

fn listed<Item: Clone>(items: &[Item], after: Option<&str>) -> Answer<(Vec<Item>, Option<String>)> {
    let from = match after {
        None => 0,
        Some(after) => after
            .parse::<usize>()
            .map_err(|_| PagesProblem::CursorExpired)?,
    };
    let to = (from + PAGE).min(items.len());
    let next = (to < items.len()).then(|| to.to_string());
    Ok((items.get(from..to).unwrap_or_default().to_vec(), next))
}

fn email_of(account: &str) -> String {
    format!("{account}@example.com")
}

impl StandInService {
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    pub fn as_account(self: &Arc<Self>, account: &str) -> Arc<StandInPages> {
        Arc::new(StandInPages {
            service: self.clone(),
            account: account.to_owned(),
            faults: Mutex::default(),
            calls: Mutex::default(),
            gate: Semaphore::new(Semaphore::MAX_PERMITS),
            waiting: Notify::new(),
        })
    }

    pub fn add_page(&self, address: &str, kind: PageKind, owner: (&str, &str)) -> String {
        let mut world = hold(&self.world);
        let page = world.mint("page");
        let room = world.mint("room");
        let member = world.mint("member");
        let reach = if address.contains('-') {
            PageReach::Public
        } else {
            PageReach::Private
        };
        world.pages.insert(
            page.clone(),
            Stored {
                page: Page {
                    page: page.clone(),
                    kind,
                    address: address.to_owned(),
                    url: format!("https://{address}.nessa.page"),
                    reach,
                    locked: reach == PageReach::Private,
                    options: PageOptions {
                        copies: false,
                        searchable: false,
                    },
                    listing: None,
                    room,
                    standing: PageStanding::Unpublished,
                    draft: None,
                    stopped_by_nessa: false,
                    revision: 1,
                    created_at_ms: 1,
                },
                releases: Vec::new(),
                files: BTreeMap::new(),
                people: vec![Member {
                    member,
                    revision: 1,
                    role: PageRole::Owner,
                    state: MemberState::Joined,
                    account: Some(owner.0.to_owned()),
                    name: owner.1.to_owned(),
                    email: None,
                    here: false,
                }],
                saves: Vec::new(),
                live_revision: 1,
            },
        );
        page
    }

    pub fn change<Out>(&self, page: &str, change: impl FnOnce(&mut Page) -> Out) -> Option<Out> {
        hold(&self.world)
            .stored(page)
            .ok()
            .map(|stored| change(&mut stored.page))
    }

    pub fn join(&self, page: &str, account: &str, name: &str, role: PageRole) -> String {
        let mut world = hold(&self.world);
        let member = world.mint("member");
        if let Ok(stored) = world.stored(page) {
            stored.people.push(Member {
                member: member.clone(),
                revision: 1,
                role,
                state: MemberState::Joined,
                account: Some(account.to_owned()),
                name: name.to_owned(),
                email: Some(format!("{account}@example.com")),
                here: false,
            });
        }
        member
    }

    pub fn add_save(&self, page: &str) -> String {
        let mut world = hold(&self.world);
        let save = world.mint("save");
        let at_ms = world.tick();
        if let Ok(stored) = world.stored(page) {
            stored.saves.insert(
                0,
                Save {
                    save: save.clone(),
                    at_ms,
                    by: Person::Account {
                        account: "user_owner".into(),
                    },
                    by_name: "Dana".into(),
                    replaced: false,
                    bytes: 10,
                },
            );
        }
        save
    }

    pub fn start_release(
        &self,
        page: &str,
        account: &str,
        request_id: &str,
        content: ReleaseContent,
        files: Vec<Vec<u8>>,
    ) -> Answer<String> {
        let mut world = hold(&self.world);
        world.stored(page)?.builds(account)?;
        world.once(request_id, &content, |world| {
            let release = world.mint("release");
            let created_at_ms = world.tick();
            let stored = world.stored(page)?;
            stored
                .files
                .extend(files.iter().map(|bytes| (digest_of(bytes), bytes.clone())));
            stored.releases.insert(
                0,
                Release {
                    release: release.clone(),
                    created_by: account.to_owned(),
                    created_at_ms,
                    last_live_at_ms: None,
                    content: content.clone(),
                    missing: Vec::new(),
                },
            );
            Ok(release)
        })
    }

    pub fn plain_content(kind: PageKind, bytes: &[u8]) -> ReleaseContent {
        let main = start_file(kind);
        ReleaseContent::Public {
            files: vec![PublicFile {
                digest: digest_of(bytes),
                bytes: bytes.len() as u64,
                path: main.path.to_owned(),
                media_type: main.media_type.to_owned(),
            }],
        }
    }

    pub fn switch(&self, page: &str, account: &str, revision: u64, release: &str) -> Answer<Page> {
        let mut world = hold(&self.world);
        let now = world.tick();
        let stored = world.stored(page)?;
        stored.builds(account)?;
        if stored.page.revision != revision {
            return Err(PagesProblem::Changed);
        }
        let Some(found) = stored
            .releases
            .iter_mut()
            .find(|one| one.release == release)
        else {
            return Err(PagesProblem::ReleaseGone);
        };
        found.last_live_at_ms = Some(now);
        stored.page.revision += 1;
        stored.page.standing = PageStanding::Live {
            release: release.to_owned(),
            since_ms: now,
        };
        if stored
            .page
            .draft
            .as_ref()
            .is_some_and(|draft| draft.release == release)
        {
            stored.page.draft = None;
        }
        Ok(stored.page.clone())
    }

    pub fn accept(&self, page: &str, member: &str, account: &str) {
        if let Ok(stored) = hold(&self.world).stored(page) {
            for one in stored.people.iter_mut().filter(|one| one.member == member) {
                one.account = Some(account.to_owned());
                one.state = nessa_cloud_contract::MemberState::Joined;
            }
        }
    }

    pub fn remove_release(&self, page: &str, release: &str) {
        if let Ok(stored) = hold(&self.world).stored(page) {
            stored.releases.retain(|one| one.release != release);
        }
    }

    pub fn take_down(&self, page: &str) {
        let mut world = hold(&self.world);
        let since_ms = world.tick();
        if let Ok(stored) = world.stored(page) {
            stored.page.revision += 1;
            stored.page.standing = PageStanding::TakenDown { since_ms };
            stored.page.draft = None;
        }
    }

    pub fn damage(&self, page: &str) {
        if let Ok(stored) = hold(&self.world).stored(page) {
            for bytes in stored.files.values_mut() {
                bytes.push(b'!');
            }
        }
    }

    pub fn damage_one(&self, page: &str, digest: &str) {
        let mut world = hold(&self.world);
        let stored = world.stored(page).ok();
        if let Some(bytes) = stored.and_then(|stored| stored.files.get_mut(digest)) {
            if let Some(last) = bytes.last_mut() {
                *last ^= 1;
            }
        }
    }

    pub fn live_bytes(&self, page: &str) -> Option<Vec<u8>> {
        let mut world = hold(&self.world);
        let stored = world.stored(page).ok()?;
        let PageStanding::Live { release, .. } = &stored.page.standing else {
            return None;
        };
        match &stored.release(release).ok()?.content {
            ReleaseContent::Public { files } => stored.files.get(&files.first()?.digest).cloned(),
            ReleaseContent::Private { .. } => None,
        }
    }

    pub fn releases_made(&self, page: &str) -> usize {
        hold(&self.world)
            .stored(page)
            .map_or(0, |stored| stored.releases.len())
    }

    pub fn emails(&self, page: &str) -> Vec<String> {
        hold(&self.world).stored(page).map_or_else(
            |_| Vec::new(),
            |stored| {
                stored
                    .people
                    .iter()
                    .filter_map(|member| member.email.clone())
                    .collect()
            },
        )
    }
}

pub(super) enum Served<Out> {
    Answered(Answer<Out>),
    NotSent,
    NoAnswer,
    Garbage,
}

impl StandInPages {
    pub fn fail_next(&self, method: &'static str, faults: impl IntoIterator<Item = Fault>) {
        hold(&self.faults)
            .entry(method)
            .or_default()
            .extend(faults.into_iter().map(Some));
    }

    pub fn fail_after(&self, method: &'static str, answered: usize, fault: Fault) {
        let mut faults = hold(&self.faults);
        let planned = faults.entry(method).or_default();
        planned.extend(std::iter::repeat_n(None, answered));
        planned.push_back(Some(fault));
    }

    pub fn calls(&self) -> Vec<(&'static str, String)> {
        hold(&self.calls).clone()
    }

    pub fn as_whom(&self) -> &str {
        &self.account
    }

    pub fn service(&self) -> &Arc<StandInService> {
        &self.service
    }

    pub fn close_gate(&self) {
        self.gate.forget_permits(Semaphore::MAX_PERMITS);
    }

    pub fn open_gate(&self, calls: usize) {
        self.gate.add_permits(calls);
    }

    pub async fn someone_waits(&self) {
        self.waiting.notified().await;
    }

    async fn serve<Out>(
        &self,
        method: &'static str,
        named: &str,
        work: impl FnOnce(&mut World, &str) -> Answer<Out> + Send,
    ) -> Served<Out> {
        hold(&self.calls).push((method, named.to_owned()));
        if self.gate.available_permits() == 0 {
            self.waiting.notify_one();
        }
        let Ok(permit) = self.gate.acquire().await else {
            return Served::NotSent;
        };
        if self.gate.available_permits() < Semaphore::MAX_PERMITS / 2 {
            permit.forget();
        }
        let fault = hold(&self.faults)
            .get_mut(method)
            .and_then(VecDeque::pop_front)
            .flatten();
        match fault {
            Some(Fault::Offline) => return Served::NotSent,
            Some(Fault::Forgotten) => return Served::Answered(Err(PagesProblem::NotFound)),
            Some(Fault::SignedOut) => return Served::Answered(Err(PagesProblem::NotConnected)),
            _ => {}
        }
        let answer = work(&mut hold(&self.service.world), &self.account);
        match fault {
            Some(Fault::AnswerLost) => Served::NoAnswer,
            Some(Fault::Malformed) => Served::Garbage,
            _ => Served::Answered(answer),
        }
    }

    pub(super) async fn page_served(&self, page: &str) -> Served<Page> {
        self.serve("page", page, |world, account| {
            let stored = world.stored(page)?;
            let role = stored.role(account).ok_or(PagesProblem::NotFound)?;
            let mut shown = stored.page.clone();
            if !matches!(role, PageRole::Owner | PageRole::Build) {
                shown.draft = None;
            }
            Ok(shown)
        })
        .await
    }

    pub(super) async fn releases_served(
        &self,
        page: &str,
        after: Option<&str>,
    ) -> Served<ReleaseSummaryPage> {
        self.serve("releases", page, |world, account| {
            let stored = world.stored(page)?;
            stored.builds(account)?;
            let all: Vec<ReleaseSummary> = stored
                .releases
                .iter()
                .map(|release| ReleaseSummary {
                    release: release.release.clone(),
                    created_by: release.created_by.clone(),
                    created_at_ms: release.created_at_ms,
                    last_live_at_ms: release.last_live_at_ms,
                })
                .collect();
            let (items, next) = listed(&all, after)?;
            Ok(ReleaseSummaryPage { items, next })
        })
        .await
    }

    pub(super) async fn release_served(&self, page: &str, release: &str) -> Served<Release> {
        self.serve("release", release, |world, account| {
            let stored = world.stored(page)?;
            stored.builds(account)?;
            stored.release(release).cloned()
        })
        .await
    }

    pub(super) async fn file_served(
        &self,
        page: &str,
        release: &str,
        digest: &str,
    ) -> Served<Vec<u8>> {
        self.serve("file", digest, |world, account| {
            let stored = world.stored(page)?;
            stored.builds(account)?;
            stored.release(release)?;
            stored
                .files
                .get(digest)
                .cloned()
                .ok_or(PagesProblem::NotFound)
        })
        .await
    }

    pub(super) async fn page_to_copy_served(&self, address: &str) -> Served<PageToCopy> {
        self.serve("page_to_copy", address, |world, _| {
            let stored = to_copy(world, address)?;
            let PageStanding::Live { release, .. } = &stored.page.standing else {
                return Err(PagesProblem::NotFound);
            };
            Ok(PageToCopy {
                kind: stored.page.kind,
                release: stored.release(release)?.clone(),
            })
        })
        .await
    }

    pub(super) async fn file_to_copy_served(
        &self,
        address: &str,
        release: &str,
        digest: &str,
    ) -> Served<Vec<u8>> {
        self.serve("file_to_copy", digest, |world, _| {
            let stored = to_copy(world, address)?;
            stored.release(release)?;
            stored
                .files
                .get(digest)
                .cloned()
                .ok_or(PagesProblem::NotFound)
        })
        .await
    }

    pub(super) async fn set_draft_served(
        &self,
        page: &str,
        request: &SetDraftRequest,
    ) -> Served<Page> {
        self.serve("set_draft", &request.release, |world, account| {
            world.stored(page)?.builds(account)?;
            world.once(&request.request_id, request, |world| {
                let room = world.mint("room");
                let at_ms = world.tick();
                let stored = world.stored(page)?;
                stored.release(&request.release)?;
                let current = stored.page.draft.clone();
                if current.as_ref().map(|draft| &draft.release) != request.replaces.as_ref() {
                    return Err(PagesProblem::DraftChanged {
                        current: current.map(Box::new),
                    });
                }
                stored.page.draft = Some(Draft {
                    release: request.release.clone(),
                    room: current.map_or(room, |draft| draft.room),
                    address: "d1d1d1d1d1d1".into(),
                    url: "https://nessa.page/p/d1d1d1d1d1d1".into(),
                    over: request.over.clone(),
                    by: account.to_owned(),
                    at_ms,
                });
                Ok(stored.page.clone())
            })
        })
        .await
    }

    pub(super) async fn close_draft_served(
        &self,
        page: &str,
        request: &CloseDraftRequest,
    ) -> Served<Page> {
        self.serve("close_draft", &request.release, |world, account| {
            let stored = world.stored(page)?;
            stored.builds(account)?;
            if stored
                .page
                .draft
                .as_ref()
                .is_some_and(|draft| draft.release == request.release)
            {
                stored.page.draft = None;
            }
            Ok(stored.page.clone())
        })
        .await
    }

    pub(super) async fn members_served(
        &self,
        page: &str,
        after: Option<&str>,
    ) -> Served<MemberPage> {
        self.serve("members", page, |world, account| {
            let stored = world.stored(page)?;
            stored.role(account).ok_or(PagesProblem::NotFound)?;
            let (items, next) = listed(&stored.people, after)?;
            Ok(MemberPage { items, next })
        })
        .await
    }

    pub(super) async fn invite_served(
        &self,
        page: &str,
        request: &InviteRequest,
    ) -> Served<Member> {
        self.serve("invite", page, |world, account| {
            world.stored(page)?.owns(account)?;
            world.once(&request.request_id, request, |world| {
                let id = world.mint("member");
                let stored = world.stored(page)?;
                let known = stored
                    .people
                    .iter()
                    .any(|member| member.email.as_ref() == Some(&request.email));
                if known {
                    return Err(PagesProblem::AlreadyInvited);
                }
                let member = Member {
                    member: id,
                    revision: 1,
                    role: role_of(request.role),
                    state: MemberState::Invited,
                    account: None,
                    name: request.email.clone(),
                    email: Some(request.email.clone()),
                    here: false,
                };
                stored.people.push(member.clone());
                Ok(member)
            })
        })
        .await
    }

    pub(super) async fn set_role_served(
        &self,
        page: &str,
        member: &str,
        request: &MemberRoleRequest,
    ) -> Served<Member> {
        self.serve("set_role", member, |world, account| {
            world.stored(page)?.owns(account)?;
            world.once(&request.request_id, request, |world| {
                let found = world
                    .stored(page)?
                    .people
                    .iter_mut()
                    .find(|one| one.member == member)
                    .ok_or(PagesProblem::NotFound)?;
                if found.revision != request.revision {
                    return Err(PagesProblem::Changed);
                }
                found.revision += 1;
                found.role = role_of(request.role);
                Ok(found.clone())
            })
        })
        .await
    }

    pub(super) async fn remove_served(
        &self,
        page: &str,
        member: &str,
        request: &RemoveMemberRequest,
    ) -> Served<()> {
        self.serve("remove", member, |world, account| {
            world.stored(page)?.owns(account)?;
            world.once(&request.request_id, request, |world| {
                let stored = world.stored(page)?;
                let found = stored
                    .people
                    .iter()
                    .find(|one| one.member == member)
                    .ok_or(PagesProblem::NotFound)?;
                if found.revision != request.revision {
                    return Err(PagesProblem::Changed);
                }
                stored.people.retain(|one| one.member != member);
                Ok(())
            })
        })
        .await
    }

    pub(super) async fn live_page_served(&self, page: &str) -> Served<LivePage> {
        self.serve("live_page", page, |world, account| {
            let stored = world.stored(page)?;
            let invited = stored.people.iter_mut().find(|member| {
                member.account.is_none() && member.email.as_deref() == Some(&email_of(account))
            });
            if let Some(member) = invited {
                member.account = Some(account.to_owned());
                member.state = MemberState::Joined;
                member.revision += 1;
            }
            stored.role(account).ok_or(PagesProblem::NotFound)?;
            Ok(stored.live())
        })
        .await
    }

    pub(super) async fn saves_served(&self, room: &str, after: Option<&str>) -> Served<SavePage> {
        self.serve("saves", room, |world, account| {
            let stored = by_room(world, room)?;
            stored.builds(account)?;
            let (items, next) = listed(&stored.saves, after)?;
            Ok(SavePage { items, next })
        })
        .await
    }

    pub(super) async fn restore_save_served(
        &self,
        room: &str,
        save: &str,
        request: &RestoreSaveRequest,
    ) -> Served<ReplacedContent> {
        self.serve("restore_save", save, |world, account| {
            by_room(world, room)?.owns(account)?;
            world.once(&request.request_id, request, |world| {
                let id = world.mint("save");
                let at_ms = world.tick();
                let stored = by_room(world, room)?;
                if !stored.saves.iter().any(|one| one.save == save) {
                    return Err(PagesProblem::NotFound);
                }
                if stored.live_revision != request.revision {
                    return Err(PagesProblem::Changed);
                }
                stored.live_revision += 1;
                let replaced = Save {
                    save: id,
                    at_ms,
                    by: Person::Account {
                        account: account.to_owned(),
                    },
                    by_name: "Dana".into(),
                    replaced: true,
                    bytes: 10,
                };
                stored.saves.insert(0, replaced.clone());
                Ok(ReplacedContent {
                    replaced: Some(replaced),
                    page: stored.live(),
                })
            })
        })
        .await
    }
}

fn role_of(role: InviteRole) -> PageRole {
    match role {
        InviteRole::View => PageRole::View,
        InviteRole::Comment => PageRole::Comment,
        InviteRole::Edit => PageRole::Edit,
        InviteRole::Build => PageRole::Build,
    }
}

fn to_copy<'world>(world: &'world mut World, address: &str) -> Answer<&'world Stored> {
    let stored = world
        .pages
        .values()
        .find(|stored| stored.page.address == address && stored.page.reach == PageReach::Public)
        .ok_or(PagesProblem::NotFound)?;
    if stored.page.options.copies {
        Ok(stored)
    } else {
        Err(PagesProblem::CopiesOff)
    }
}

fn by_room<'world>(world: &'world mut World, room: &str) -> Answer<&'world mut Stored> {
    world
        .pages
        .values_mut()
        .find(|stored| stored.page.room == room)
        .ok_or(PagesProblem::NotFound)
}

fn read<Out>(served: Served<Out>) -> Answer<Out> {
    match served {
        Served::Answered(answer) => answer,
        Served::NotSent | Served::NoAnswer => Err(PagesProblem::Unavailable),
        Served::Garbage => Err(PagesProblem::Malformed),
    }
}

fn changed<Out>(served: Served<Out>) -> Answer<Out> {
    match served {
        Served::Answered(answer) => answer,
        Served::NotSent => Err(PagesProblem::Unavailable),
        Served::NoAnswer | Served::Garbage => Err(PagesProblem::Unconfirmed),
    }
}

#[async_trait]
impl Pages for StandInPages {
    async fn account(&self) -> Option<String> {
        Some(self.account.clone())
    }

    async fn page(&self, page: &str) -> Answer<Page> {
        read(self.page_served(page).await)
    }

    async fn releases(&self, page: &str, after: Option<&str>) -> Answer<ReleaseSummaryPage> {
        read(self.releases_served(page, after).await)
    }

    async fn release(&self, page: &str, release: &str) -> Answer<Release> {
        read(self.release_served(page, release).await)
    }

    async fn file(&self, page: &str, release: &str, digest: &str, _: u64) -> Answer<Vec<u8>> {
        read(self.file_served(page, release, digest).await)
    }

    async fn page_to_copy(&self, address: &str) -> Answer<PageToCopy> {
        read(self.page_to_copy_served(address).await)
    }

    async fn file_to_copy(
        &self,
        address: &str,
        release: &str,
        digest: &str,
        _: u64,
    ) -> Answer<Vec<u8>> {
        read(self.file_to_copy_served(address, release, digest).await)
    }

    async fn set_draft(&self, page: &str, request: &SetDraftRequest) -> Answer<Page> {
        changed(self.set_draft_served(page, request).await)
    }

    async fn close_draft(&self, page: &str, request: &CloseDraftRequest) -> Answer<Page> {
        changed(self.close_draft_served(page, request).await)
    }

    async fn members(&self, page: &str, after: Option<&str>) -> Answer<MemberPage> {
        read(self.members_served(page, after).await)
    }

    async fn invite(&self, page: &str, request: &InviteRequest) -> Answer<Member> {
        changed(self.invite_served(page, request).await)
    }

    async fn set_role(
        &self,
        page: &str,
        member: &str,
        request: &MemberRoleRequest,
    ) -> Answer<Member> {
        changed(self.set_role_served(page, member, request).await)
    }

    async fn remove(&self, page: &str, member: &str, request: &RemoveMemberRequest) -> Answer<()> {
        changed(self.remove_served(page, member, request).await)
    }

    async fn live_page(&self, page: &str) -> Answer<LivePage> {
        read(self.live_page_served(page).await)
    }

    async fn saves(&self, room: &str, after: Option<&str>) -> Answer<SavePage> {
        read(self.saves_served(room, after).await)
    }

    async fn restore_save(
        &self,
        room: &str,
        save: &str,
        request: &RestoreSaveRequest,
    ) -> Answer<ReplacedContent> {
        changed(self.restore_save_served(room, save, request).await)
    }
}
