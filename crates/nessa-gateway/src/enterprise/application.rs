use super::publication::{asked_teams, content_of, members_of, publication_of, Content, OwnFacts};
use async_trait::async_trait;
use nessa_auth::application::credential_admin::AuthRevisionSource;
use nessa_auth::application::org_publication::{
    LeaveOutcome, LeaveRequest, OrganizationRegistry, RuleChangeError,
};
use nessa_auth::application::ports::{Clock, RegistryFence};
use nessa_auth::domain::{
    pairing::DeviceKey, DomainError, GroupId, GroupName, OrganizationId, PersonName, PrincipalId,
};
use nessa_enterprise::application::{SignedView, SignedViewCheck};
use nessa_enterprise::domain::{
    fresh, sibling_facts, Binding, Change, ClientId, Dropped, EnterpriseId, EnterpriseName,
    EnterpriseOfOne, EnterpriseView, HeldMark, IdentitySource, Issuer, MembershipSource, OrgKeys,
    OrgName, OrgState, PersonId, PinnedKeys, Refusal, VerifiedEmail, ViewApplied, MAX_ID_BYTES,
    MAX_NAME_CHARS, MAX_PUBLISHED_PEOPLE, MAX_PUBLISHED_TEAMS, MAX_SUBJECT_BYTES,
};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

pub const MAX_STATUS_ORGANIZATIONS: usize = 1_000;
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FeedAnswer {
    View(Box<SignedView>),
    NotModified,
    NotHeld,
    Unreachable,
}

#[async_trait]
pub trait AuthorityFeed: Send + Sync {
    async fn view(&self, organization: &OrganizationId, after: Option<HeldMark>) -> FeedAnswer;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApplyAnswer {
    Committed,
    Unchanged,
    Refused(Refusal),
    Busy,
    Unreachable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BindAnswer {
    Bound(PersonId),
    Refused(Refusal),
    Busy,
    Unreachable,
}

#[async_trait]
pub trait AuthorityApply: Send + Sync {
    async fn apply(&self, organization: &OrganizationId, change: Change) -> ApplyAnswer;

    async fn bind(
        &self,
        organization: &OrganizationId,
        binding: Binding,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
    ) -> BindAnswer;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Offered {
    Applied,
    Dropped(Dropped),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Freshness {
    NoView,
    Fresh,
    TooOld,
}

struct Held {
    pinned: PinnedKeys,
    view: Option<EnterpriseView>,
}

pub struct ViewCache {
    held: Mutex<Held>,
    check: Arc<dyn SignedViewCheck>,
}

impl ViewCache {
    pub fn new(pinned: PinnedKeys, check: Arc<dyn SignedViewCheck>) -> Self {
        Self {
            held: Mutex::new(Held { pinned, view: None }),
            check,
        }
    }

    fn with<T>(&self, read: impl FnOnce(&mut Held) -> T) -> T {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        read(&mut held)
    }

    pub fn held(&self) -> Option<EnterpriseView> {
        self.with(|held| held.view.clone())
    }

    pub fn mark(&self) -> Option<HeldMark> {
        self.with(|held| {
            held.view.as_ref().map(|view| HeldMark {
                enterprise: view.enterprise().clone(),
                revision: view.revision(),
                issued_at_ms: view.issued_at_ms(),
            })
        })
    }

    pub fn offer(&self, signed: &SignedView) -> Offered {
        self.with(|held| {
            let received = self.check.receive(held.view.as_ref(), signed, &held.pinned);
            held.pinned = received.pinned;
            for rotation in &received.rotated {
                tracing::info!(
                    from = ?rotation.from,
                    to = ?rotation.to,
                    "the enterprise authority's view key rotated"
                );
            }
            match received.view {
                ViewApplied::Applied(view) => {
                    held.view = Some(*view);
                    Offered::Applied
                }
                ViewApplied::Dropped(reason) => Offered::Dropped(reason),
            }
        })
    }

    pub fn freshness(&self, now_ms: u64) -> Freshness {
        self.with(|held| match &held.view {
            None => Freshness::NoView,
            Some(view) if fresh(view, now_ms) => Freshness::Fresh,
            Some(_) => Freshness::TooOld,
        })
    }

    pub fn cross_org_open(&self, now_ms: u64) -> bool {
        self.freshness(now_ms) == Freshness::Fresh
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Vouch {
    Keys(OrgKeys),
    NotSibling,
    NotMember,
    ViewTooOld,
}

impl Vouch {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Keys(_) => "keys",
            Self::NotSibling => "not_sibling",
            Self::NotMember => "not_member",
            Self::ViewTooOld => "enterprise_view_too_old",
        }
    }
}

pub struct SiblingTrust {
    cache: Arc<ViewCache>,
}

impl SiblingTrust {
    pub fn new(cache: Arc<ViewCache>) -> Self {
        Self { cache }
    }

    pub fn vouches(&self, signer: &OrganizationId, person: &PersonId, now_ms: u64) -> Vouch {
        let Some(view) = self.cache.held() else {
            return Vouch::ViewTooOld;
        };
        let facts = sibling_facts(&view, signer, person, now_ms);
        if !facts.view_fresh {
            return Vouch::ViewTooOld;
        }
        let Some(entry) = view.org(signer).filter(|_| facts.signer_joined) else {
            return Vouch::NotSibling;
        };
        if !facts.active_member_of_signer {
            return Vouch::NotMember;
        }
        Vouch::Keys(entry.keys.clone())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refreshed {
    Applied,
    Dropped(Dropped),
    Kept,
    NotHeld,
    Unreachable,
}

pub const LEAVE_HOLD: Duration = Duration::from_secs(4);
pub const SETTLE_READ: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Passed {
    Published,
    Unchanged,
    Bound,
    NoView,
    Refused(Refusal),
    Busy,
    Unreachable,
    RegistryUnavailable,
    TooLarge,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Left {
    Leaving,
    Refused(Refusal),
    NotPublished(Passed),
    Busy,
    Unreachable,
    RegistryUnavailable,
}

struct Lane {
    published: Option<(EnterpriseId, Content)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnTeam {
    pub group: GroupId,
    pub name: GroupName,
    pub members: BTreeSet<PersonId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OwnTeamsRefused {
    NoView,
    ViewTooOld,
    RegistryUnavailable,
}

pub struct LinkPorts {
    pub feed: Arc<dyn AuthorityFeed>,
    pub apply: Arc<dyn AuthorityApply>,
}

pub struct EnterpriseLink {
    organization: OrganizationId,
    feed: Arc<dyn AuthorityFeed>,
    apply: Arc<dyn AuthorityApply>,
    cache: Arc<ViewCache>,
    own: OwnFacts,
    lane: tokio::sync::Mutex<Lane>,
}

impl EnterpriseLink {
    pub fn new(
        organization: OrganizationId,
        ports: LinkPorts,
        cache: Arc<ViewCache>,
        own: OwnFacts,
    ) -> Self {
        Self {
            organization,
            feed: ports.feed,
            apply: ports.apply,
            cache,
            own,
            lane: tokio::sync::Mutex::new(Lane { published: None }),
        }
    }

    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn cache(&self) -> &Arc<ViewCache> {
        &self.cache
    }

    pub fn trust(&self) -> SiblingTrust {
        SiblingTrust::new(self.cache.clone())
    }

    pub fn state(&self) -> Option<OrgState> {
        let view = self.cache.held()?;
        view.org(&self.organization).map(|entry| entry.state)
    }

    pub async fn own_teams(
        &self,
        registry: &dyn OrganizationRegistry,
        clock: &dyn Clock,
    ) -> Result<Vec<OwnTeam>, OwnTeamsRefused> {
        let Ok(snapshot) = registry.snapshot(&self.organization).await else {
            return Err(OwnTeamsRefused::RegistryUnavailable);
        };
        let Some(view) = self.cache.held() else {
            return Err(OwnTeamsRefused::NoView);
        };
        if !fresh(&view, clock.unix_milliseconds()) {
            return Err(OwnTeamsRefused::ViewTooOld);
        }
        let listed = members_of(&view, &self.organization, &self.own, &snapshot.people).listed;
        Ok(snapshot
            .teams
            .into_iter()
            .map(|team| OwnTeam {
                members: team
                    .members
                    .iter()
                    .filter_map(|principal| listed.get(principal).cloned())
                    .collect(),
                group: team.group,
                name: team.name,
            })
            .collect())
    }

    pub async fn refresh(&self) -> Refreshed {
        match self.feed.view(&self.organization, self.cache.mark()).await {
            FeedAnswer::View(delivered) => match self.cache.offer(&delivered) {
                Offered::Applied => Refreshed::Applied,
                Offered::Dropped(reason) => Refreshed::Dropped(reason),
            },
            FeedAnswer::NotModified => Refreshed::Kept,
            FeedAnswer::NotHeld => Refreshed::NotHeld,
            FeedAnswer::Unreachable => Refreshed::Unreachable,
        }
    }

    pub async fn publish(&self, registry: &dyn OrganizationRegistry) -> Passed {
        let mut lane = self.lane.lock().await;
        self.pass(&mut lane, registry).await
    }

    pub async fn leave(
        &self,
        registry: &dyn OrganizationRegistry,
        fence: &dyn RegistryFence,
    ) -> Left {
        let held = nessa_timer::clock::timeout(LEAVE_HOLD, async {
            let mut lane = self.lane.lock().await;
            let Ok(_steady) = fence.steady().await else {
                return Left::RegistryUnavailable;
            };
            self.leave_held(&mut lane, registry).await
        })
        .await;
        match held {
            Ok(left) => left,
            Err(_) => {
                let _ = nessa_timer::clock::timeout(SETTLE_READ, self.refresh()).await;
                self.settled(Left::Unreachable)
            }
        }
    }

    fn settled(&self, otherwise: Left) -> Left {
        match self.state() {
            Some(OrgState::Leaving | OrgState::Left) => Left::Leaving,
            Some(OrgState::Joined) | None => otherwise,
        }
    }

    async fn leave_held(&self, lane: &mut Lane, registry: &dyn OrganizationRegistry) -> Left {
        self.refresh().await;
        if let Some(OrgState::Leaving | OrgState::Left) = self.state() {
            return Left::Leaving;
        }
        match self.pass(lane, registry).await {
            Passed::Published | Passed::Unchanged => {}
            Passed::Bound => return self.settled(Left::Refused(Refusal::NotJoined)),
            Passed::Refused(refusal) => return self.settled(Left::Refused(refusal)),
            Passed::Busy => return Left::Busy,
            Passed::Unreachable => return Left::Unreachable,
            Passed::RegistryUnavailable => return Left::RegistryUnavailable,
            other @ (Passed::NoView | Passed::TooLarge) => return Left::NotPublished(other),
        }
        let change = Change::Leave {
            organization: self.organization.clone(),
        };
        let answer = self.apply.apply(&self.organization, change).await;
        self.refresh().await;
        match answer {
            ApplyAnswer::Committed | ApplyAnswer::Unchanged => Left::Leaving,
            ApplyAnswer::Refused(refusal) => self.settled(Left::Refused(refusal)),
            ApplyAnswer::Busy => Left::Busy,
            ApplyAnswer::Unreachable => Left::Unreachable,
        }
    }

    async fn pass(&self, lane: &mut Lane, registry: &dyn OrganizationRegistry) -> Passed {
        let Ok(snapshot) = registry.snapshot(&self.organization).await else {
            return Passed::RegistryUnavailable;
        };
        if snapshot.people.len() > MAX_PUBLISHED_PEOPLE
            || snapshot.teams.len() > MAX_PUBLISHED_TEAMS
        {
            return Passed::TooLarge;
        }
        if self.cache.held().is_none() {
            self.refresh().await;
        }
        let Some(view) = self.cache.held() else {
            return Passed::NoView;
        };
        let Some(state) = view.org(&self.organization).map(|entry| entry.state) else {
            return Passed::NoView;
        };
        let members = members_of(&view, &self.organization, &self.own, &snapshot.people);
        let mut people: BTreeMap<PrincipalId, PersonId> = members.listed;
        for member in members.unlisted {
            match self
                .apply
                .bind(&self.organization, member.binding, None, member.name)
                .await
            {
                BindAnswer::Bound(person) => {
                    people.insert(member.principal, person);
                }
                BindAnswer::Refused(Refusal::PersonRemoved) => {}
                BindAnswer::Refused(refusal) => return Passed::Refused(refusal),
                BindAnswer::Busy => return Passed::Busy,
                BindAnswer::Unreachable => return Passed::Unreachable,
            }
        }
        if state != OrgState::Joined {
            return Passed::Bound;
        }
        let content = content_of(&snapshot, &people, &asked_teams(&view, &self.organization));
        let enterprise = view.enterprise().clone();
        if lane
            .published
            .as_ref()
            .is_some_and(|(sent_to, sent)| *sent_to == enterprise && *sent == content)
        {
            return Passed::Unchanged;
        }
        let Ok(publication) =
            publication_of(&self.organization, snapshot.revision, &content, &self.own)
        else {
            return Passed::TooLarge;
        };
        let answer = self
            .apply
            .apply(&self.organization, Change::Publish { publication })
            .await;
        match answer {
            ApplyAnswer::Committed => {
                lane.published = Some((enterprise, content));
                self.refresh().await;
                Passed::Published
            }
            ApplyAnswer::Unchanged => {
                lane.published = Some((enterprise, content));
                Passed::Unchanged
            }
            ApplyAnswer::Refused(refusal) => {
                self.refresh().await;
                Passed::Refused(refusal)
            }
            ApplyAnswer::Busy => Passed::Busy,
            ApplyAnswer::Unreachable => Passed::Unreachable,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StatusRow {
    pub organization: OrganizationId,
    pub name: String,
    pub state: OrgState,
    pub yours: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EnterpriseStatus {
    pub enterprise: EnterpriseId,
    pub name: String,
    pub of_one: bool,
    pub admin: Option<bool>,
    pub organizations: Vec<StatusRow>,
    pub revision: u64,
    pub issued_at_ms: u64,
    pub age_ms: u64,
    pub max_age_ms: u64,
    pub fresh: bool,
}

pub fn status_of(
    link: &EnterpriseLink,
    organization_admin: bool,
    now_ms: u64,
) -> Option<EnterpriseStatus> {
    let view = link.cache.held()?;
    let own = view.organization().clone();
    let mut organizations: Vec<StatusRow> = view
        .orgs()
        .iter()
        .map(|entry| StatusRow {
            organization: entry.organization.clone(),
            name: entry.name.as_str().to_owned(),
            state: entry.state,
            yours: entry.organization == own,
        })
        .collect();
    organizations.sort_by_key(|row| !row.yours);
    Some(EnterpriseStatus {
        enterprise: view.enterprise().clone(),
        name: view.name().as_str().to_owned(),
        of_one: view.of_one(),
        admin: view.of_one().then_some(organization_admin),
        organizations,
        revision: view.revision().get(),
        issued_at_ms: view.issued_at_ms(),
        age_ms: now_ms.saturating_sub(view.issued_at_ms()),
        max_age_ms: view.max_age_ms(),
        fresh: fresh(&view, now_ms),
    })
}

pub struct LinkedOrganization {
    pub link: Arc<EnterpriseLink>,
    pub registry: Arc<dyn OrganizationRegistry>,
    pub fence: Arc<dyn RegistryFence>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Asked {
    Left(Left),
    NotMember,
    NotRecorded,
}

impl LinkedOrganization {
    pub async fn leave(&self, request: LeaveRequest) -> Asked {
        let organization = request.organization.clone();
        let noted = match self.registry.note_leave(request).await {
            Ok(noted) => noted,
            Err(RuleChangeError::NotMember) => return Asked::NotMember,
            Err(_) => return Asked::NotRecorded,
        };
        let left = self
            .link
            .leave(self.registry.as_ref(), self.fence.as_ref())
            .await;
        let outcome = match left {
            Left::Leaving => LeaveOutcome::Leaving,
            Left::Refused(refusal) => LeaveOutcome::Refused(refusal.as_str().to_owned()),
            Left::NotPublished(Passed::TooLarge) => {
                LeaveOutcome::Refused("enterprise_publication_too_large".to_owned())
            }
            Left::NotPublished(_) | Left::Busy | Left::Unreachable | Left::RegistryUnavailable => {
                LeaveOutcome::Unanswered
            }
        };
        match self
            .registry
            .settle_leave(&organization, noted, outcome)
            .await
        {
            Ok(_) => Asked::Left(left),
            Err(error) => {
                tracing::warn!(?error, "the leave's outcome was not recorded");
                Asked::NotRecorded
            }
        }
    }
}

pub const RETRY_AFTER: Duration = Duration::from_secs(2);

pub struct LinkRegistry {
    pub registry: Arc<dyn OrganizationRegistry>,
    pub revisions: Arc<dyn AuthRevisionSource>,
}

fn noted(refreshed: Refreshed) {
    match refreshed {
        Refreshed::Applied | Refreshed::Kept => {}
        Refreshed::Dropped(reason) => {
            tracing::warn!(reason = reason.as_str(), "enterprise view dropped");
        }
        Refreshed::NotHeld => tracing::warn!("the authority does not hold this organization"),
        Refreshed::Unreachable => tracing::warn!("the enterprise authority is unreachable"),
    }
}

fn follow(revisions: &dyn AuthRevisionSource, wake: std::sync::Weak<tokio::sync::Notify>) {
    let notices = match revisions.subscribe() {
        Ok(notices) => notices,
        Err(error) => {
            tracing::warn!(
                ?error,
                "the registry's change notice could not be subscribed"
            );
            return;
        }
    };
    let spawned = std::thread::Builder::new()
        .name("enterprise-publication".into())
        .spawn(move || {
            while notices.recv().is_ok() {
                let Some(wake) = wake.upgrade() else {
                    return;
                };
                wake.notify_one();
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(?error, "the registry's change notice could not be followed");
    }
}

fn held_revision(link: &EnterpriseLink) -> Option<(EnterpriseId, u64)> {
    link.cache
        .held()
        .map(|view| (view.enterprise().clone(), view.revision().get()))
}

pub async fn keep_fresh(
    link: Arc<EnterpriseLink>,
    registry: LinkRegistry,
    fallback_max_age_ms: u64,
) {
    let wake = Arc::new(tokio::sync::Notify::new());
    follow(registry.revisions.as_ref(), Arc::downgrade(&wake));
    let mut refreshed_at = None;
    let mut passed = None;
    loop {
        let max_age_ms = link
            .cache
            .held()
            .map_or(fallback_max_age_ms, |view| view.max_age_ms());
        let every = Duration::from_millis((max_age_ms / 4).max(1_000));
        let now = nessa_timer::clock::now();
        if refreshed_at.is_none_or(|at| now - at >= every) {
            noted(link.refresh().await);
            refreshed_at = Some(now);
        }
        let inputs = (registry.revisions.revision().ok(), held_revision(&link));
        let mut wait = every;
        if inputs.0.is_none() || passed.as_ref() != Some(&inputs) {
            match link.publish(registry.registry.as_ref()).await {
                Passed::Published | Passed::Unchanged | Passed::Bound => {
                    passed = Some((inputs.0, held_revision(&link)));
                }
                Passed::TooLarge => {
                    tracing::warn!("the organization is too large for one publication");
                    passed = Some(inputs);
                }
                other => {
                    tracing::warn!(outcome = ?other, "the organization's publication did not land");
                    wait = RETRY_AFTER.min(every);
                }
            }
        }
        let _ = nessa_timer::clock::timeout(wait, wake.notified()).await;
    }
}

pub const OF_ONE_FALLBACK_NAME: &str = "Organization";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignInSource {
    pub issuer: String,
    pub client: String,
    pub membership: MembershipSource,
}

#[derive(Clone, Debug)]
pub struct OfOneSettings<'a> {
    pub organization: &'a OrganizationId,
    pub organization_name: Option<&'a str>,
    pub key: DeviceKey,
    pub sign_in: Option<SignInSource>,
    pub gateway: &'a str,
}

fn token_of(prefix: &str, text: &str, max: usize) -> String {
    let mut token: String = prefix
        .chars()
        .chain(text.chars())
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.' | ':') {
                character
            } else {
                '-'
            }
        })
        .collect();
    token.truncate(max);
    token
}

fn bounded_text(text: &str, max_bytes: usize) -> String {
    let mut end = text.len().min(max_bytes);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

fn display_name(settings: &OfOneSettings<'_>) -> String {
    [
        settings.organization_name,
        Some(settings.organization.as_str()),
    ]
    .into_iter()
    .flatten()
    .map(|name| {
        name.chars()
            .filter(|character| !character.is_control())
            .take(MAX_NAME_CHARS)
            .collect::<String>()
            .trim()
            .to_owned()
    })
    .find(|name| OrgName::new(name.clone()).is_ok())
    .unwrap_or_else(|| OF_ONE_FALLBACK_NAME.to_owned())
}

pub fn of_one_start(settings: &OfOneSettings<'_>) -> Result<EnterpriseOfOne, DomainError> {
    let sign_in = settings.sign_in.clone().unwrap_or_else(|| SignInSource {
        issuer: format!("nessa-local:{}", settings.gateway),
        client: "owner".to_owned(),
        membership: MembershipSource::Roster,
    });
    let name = display_name(settings);
    Ok(EnterpriseOfOne {
        id: EnterpriseId::new(token_of(
            "of-one-",
            settings.organization.as_str(),
            MAX_ID_BYTES,
        ))?,
        name: EnterpriseName::new(name.clone())?,
        identity: IdentitySource {
            issuer: Issuer::new(bounded_text(&sign_in.issuer, MAX_SUBJECT_BYTES))?,
            client: ClientId::new(bounded_text(&sign_in.client, MAX_SUBJECT_BYTES))?,
            membership: sign_in.membership,
        },
        organization: settings.organization.clone(),
        organization_name: OrgName::new(name)?,
        keys: OrgKeys::new(vec![settings.key])?,
        origin: None,
    })
}
