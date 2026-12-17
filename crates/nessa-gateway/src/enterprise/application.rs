use async_trait::async_trait;
use nessa_auth::domain::{pairing::DeviceKey, DomainError, OrganizationId};
use nessa_enterprise::application::{SignedView, SignedViewCheck};
use nessa_enterprise::domain::{
    fresh, sibling_facts, ClientId, Dropped, EnterpriseId, EnterpriseName, EnterpriseOfOne,
    EnterpriseView, HeldMark, IdentitySource, Issuer, MembershipSource, OrgKeys, OrgName, OrgState,
    PersonId, PinnedKeys, ViewApplied, MAX_ID_BYTES, MAX_NAME_CHARS, MAX_SUBJECT_BYTES,
};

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

pub struct EnterpriseLink {
    organization: OrganizationId,
    feed: Arc<dyn AuthorityFeed>,
    cache: Arc<ViewCache>,
}

impl EnterpriseLink {
    pub fn new(
        organization: OrganizationId,
        feed: Arc<dyn AuthorityFeed>,
        cache: Arc<ViewCache>,
    ) -> Self {
        Self {
            organization,
            feed,
            cache,
        }
    }

    pub fn cache(&self) -> &Arc<ViewCache> {
        &self.cache
    }

    pub fn trust(&self) -> SiblingTrust {
        SiblingTrust::new(self.cache.clone())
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

pub async fn keep_fresh(link: Arc<EnterpriseLink>, fallback_max_age_ms: u64) {
    loop {
        match link.refresh().await {
            Refreshed::Applied | Refreshed::Kept => {}
            Refreshed::Dropped(reason) => {
                tracing::warn!(reason = reason.as_str(), "enterprise view dropped");
            }
            Refreshed::NotHeld => tracing::warn!("the authority does not hold this organization"),
            Refreshed::Unreachable => tracing::warn!("the enterprise authority is unreachable"),
        }
        let max_age_ms = link
            .cache
            .held()
            .map_or(fallback_max_age_ms, |view| view.max_age_ms());
        nessa_timer::clock::sleep(std::time::Duration::from_millis(
            (max_age_ms / 4).max(1_000),
        ))
        .await;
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
