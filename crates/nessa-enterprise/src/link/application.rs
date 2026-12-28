use super::publication::{asked_teams, content_of, members_of, publication_of, Content, OwnFacts};
use crate::application::{
    AdminCaller, AdminChange, AdminRelayAnswer, ApplyAnswer, AuthorityAdmin, AuthorityApply,
    AuthorityFeed, EnterpriseWireCodec, FeedAnswer, JoinAnswer, JoinTarget, OrgBindAnswer,
    SignedView, SignedViewCheck,
};
use crate::domain::{
    fresh, sibling_facts, Acceptance, AuthorityAddress, AuthorityTlsRoots, Change, ClientId,
    Digest, Dropped, EnterpriseId, EnterpriseName, EnterpriseOfOne, EnterpriseView, HeldMark,
    IdentitySource, InviteRef, Issuer, JoiningPeople, JoiningPerson, MembershipSource, OrgKeys,
    OrgName, OrgState, PersonId, PinnedKeys, Refusal, Revision, Standing, ViewApplied, ViewPerson,
    MAX_ID_BYTES, MAX_NAME_CHARS, MAX_PUBLISHED_PEOPLE, MAX_PUBLISHED_TEAMS, MAX_SUBJECT_BYTES,
};
use nessa_auth::{
    application::{
        credential_admin::AuthRevisionSource,
        org_publication::{LeaveOutcome, LeaveRequest, OrganizationRegistry, RuleChangeError},
        ports::{Clock, RegistryFence},
    },
    domain::{
        org_statement::split_org_qualified, DomainError, GroupId, GroupName, OrganizationId,
        PrincipalId,
    },
};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_types::http_origin::HttpOrigin;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::Duration;

pub const MAX_STATUS_ORGANIZATIONS: usize = 1_000;
pub const MAX_OPEN_INVITES: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Offered {
    Applied,
    Dropped(Dropped),
    PersistFailed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Freshness {
    NoView,
    Fresh,
    TooOld,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PersistedLinkState {
    pub pinned: PinnedKeys,
    pub tls_root: Option<Digest>,
    pub authority_origin: Option<String>,
    pub last_view: Option<SignedView>,
}

pub trait LinkStateStore: Send + Sync {
    fn load(&self) -> Result<Option<PersistedLinkState>, String>;
    fn save(&self, state: &PersistedLinkState) -> Result<(), String>;
}

pub struct SavedPins {
    pinned: PinnedKeys,
    view: Option<EnterpriseView>,
    signed: Option<SignedView>,
    tls_root: Option<Digest>,
    tls_root_override: Option<Digest>,
    authority_origin: Option<String>,
}

struct Held {
    pinned: PinnedKeys,
    view: Option<EnterpriseView>,
    before_switch: Option<EnterpriseView>,
    signed: Option<SignedView>,
    tls_root: Option<Digest>,
    tls_root_override: Option<Digest>,
    authority_origin: Option<String>,
    provisional: bool,
}

pub struct ViewCache {
    held: Mutex<Held>,
    check: Arc<dyn SignedViewCheck>,
    store: Option<Arc<dyn LinkStateStore>>,
    view_revisions: tokio::sync::watch::Sender<u64>,
}

impl ViewCache {
    pub fn new(pinned: PinnedKeys, check: Arc<dyn SignedViewCheck>) -> Self {
        let (view_revisions, _) = tokio::sync::watch::channel(0);
        Self {
            held: Mutex::new(Held {
                pinned,
                view: None,
                before_switch: None,
                signed: None,
                tls_root: None,
                tls_root_override: None,
                authority_origin: None,
                provisional: false,
            }),
            check,
            store: None,
            view_revisions,
        }
    }

    pub fn with_store(
        pinned: PinnedKeys,
        tls_root: Option<Digest>,
        authority_origin: Option<String>,
        persisted_view: Option<SignedView>,
        check: Arc<dyn SignedViewCheck>,
        store: Arc<dyn LinkStateStore>,
    ) -> Result<Self, String> {
        let mut initial_pinned = pinned;
        let mut initial_view = None;
        let mut initial_signed = None;
        if let Some(signed) = persisted_view {
            let received = check.receive(None, &signed, &initial_pinned);
            initial_pinned = received.pinned;
            match received.view {
                ViewApplied::Applied(view) => {
                    initial_view = Some(*view);
                    initial_signed = Some(signed);
                }
                ViewApplied::Dropped(reason) => {
                    return Err(format!(
                        "persisted enterprise view failed verification ({})",
                        reason.as_str()
                    ));
                }
            }
        }
        let state = PersistedLinkState {
            pinned: initial_pinned.clone(),
            tls_root,
            authority_origin: authority_origin.clone(),
            last_view: initial_signed.clone(),
        };
        store.save(&state)?;
        let initial_rev = initial_view
            .as_ref()
            .map(|view| view.revision().get())
            .unwrap_or(0);
        let (view_revisions, _) = tokio::sync::watch::channel(initial_rev);
        Ok(Self {
            held: Mutex::new(Held {
                pinned: initial_pinned,
                view: initial_view,
                before_switch: None,
                signed: initial_signed,
                tls_root,
                tls_root_override: None,
                authority_origin,
                provisional: false,
            }),
            check,
            store: Some(store),
            view_revisions,
        })
    }

    pub fn subscribe_views(&self) -> tokio::sync::watch::Receiver<u64> {
        self.view_revisions.subscribe()
    }

    fn persist_state(&self, state: &PersistedLinkState) -> Result<(), String> {
        if let Some(store) = &self.store {
            if let Err(error) = store.save(state) {
                tracing::warn!(%error, "could not persist enterprise link state");
                return Err(error);
            }
        }
        Ok(())
    }

    fn with<T>(&self, read: impl FnOnce(&mut Held) -> T) -> T {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        read(&mut held)
    }

    pub fn held(&self) -> Option<EnterpriseView> {
        self.with(|held| held.view.clone())
    }

    fn for_standings(&self) -> Option<EnterpriseView> {
        self.with(|held| held.view.as_ref().or(held.before_switch.as_ref()).cloned())
    }

    pub fn enterprise(&self) -> EnterpriseId {
        self.with(|held| held.pinned.enterprise().clone())
    }

    pub fn tls_roots(&self, fallback: Digest) -> AuthorityTlsRoots {
        self.with(|held| {
            if let Some(override_root) = held.tls_root_override {
                return AuthorityTlsRoots::single(override_root);
            }
            held.view
                .as_ref()
                .map(|view| view.authority_tls_roots().clone())
                .unwrap_or_else(|| AuthorityTlsRoots::single(held.tls_root.unwrap_or(fallback)))
        })
    }

    pub fn tls_roots_for(&self, enterprise: &EnterpriseId, fallback: Digest) -> AuthorityTlsRoots {
        self.with(|held| {
            if held.pinned.enterprise() == enterprise {
                if let Some(override_root) = held.tls_root_override {
                    return AuthorityTlsRoots::single(override_root);
                }
            }
            if let Some(view) = held
                .view
                .as_ref()
                .filter(|view| view.enterprise() == enterprise)
            {
                return view.authority_tls_roots().clone();
            }
            if held.pinned.enterprise() == enterprise {
                return AuthorityTlsRoots::single(held.tls_root.unwrap_or(fallback));
            }
            AuthorityTlsRoots::single(fallback)
        })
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
            let pins_changed = received.pinned != held.pinned;
            let was_provisional = held.provisional;
            match received.view {
                ViewApplied::Applied(view) => {
                    let state = PersistedLinkState {
                        pinned: received.pinned.clone(),
                        tls_root: held.tls_root,
                        authority_origin: held.authority_origin.clone(),
                        last_view: Some(signed.clone()),
                    };
                    if self.persist_state(&state).is_err() {
                        return Offered::PersistFailed;
                    }
                    for rotation in &received.rotated {
                        tracing::info!(
                            from = ?rotation.from,
                            to = ?rotation.to,
                            "the enterprise authority's view key rotated"
                        );
                    }
                    let applied_rev = view.revision().get();
                    held.pinned = received.pinned;
                    held.view = Some(*view);
                    held.before_switch = None;
                    held.signed = Some(signed.clone());
                    held.tls_root_override = None;
                    held.provisional = false;
                    let _ = self.view_revisions.send(applied_rev);
                    Offered::Applied
                }
                ViewApplied::Dropped(Dropped::NotNewer) => {
                    let next_signed = if was_provisional {
                        Some(signed.clone())
                    } else {
                        held.signed.clone()
                    };
                    if pins_changed || was_provisional {
                        let state = PersistedLinkState {
                            pinned: received.pinned.clone(),
                            tls_root: held.tls_root,
                            authority_origin: held.authority_origin.clone(),
                            last_view: next_signed.clone(),
                        };
                        if self.persist_state(&state).is_err() {
                            return Offered::PersistFailed;
                        }
                    }
                    for rotation in &received.rotated {
                        tracing::info!(
                            from = ?rotation.from,
                            to = ?rotation.to,
                            "the enterprise authority's view key rotated"
                        );
                    }
                    held.pinned = received.pinned;
                    held.signed = next_signed;
                    held.tls_root_override = None;
                    held.provisional = false;
                    Offered::Dropped(Dropped::NotNewer)
                }
                ViewApplied::Dropped(reason) => {
                    if pins_changed && !was_provisional {
                        let state = PersistedLinkState {
                            pinned: received.pinned.clone(),
                            tls_root: held.tls_root,
                            authority_origin: held.authority_origin.clone(),
                            last_view: held.signed.clone(),
                        };
                        if self.persist_state(&state).is_err() {
                            return Offered::PersistFailed;
                        }
                        for rotation in &received.rotated {
                            tracing::info!(
                                from = ?rotation.from,
                                to = ?rotation.to,
                                "the enterprise authority's view key rotated"
                            );
                        }
                        held.pinned = received.pinned;
                    }
                    Offered::Dropped(reason)
                }
            }
        })
    }

    pub fn verify_view(&self, signed: &SignedView, pinned: &PinnedKeys) -> Option<EnterpriseView> {
        match self.check.receive(None, signed, pinned).view {
            ViewApplied::Applied(view) => Some(*view),
            ViewApplied::Dropped(_) => None,
        }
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

    pub fn swap_pins(
        &self,
        pinned: PinnedKeys,
        tls_root: Option<Digest>,
    ) -> Result<SavedPins, String> {
        self.swap_pins_with_origin(pinned, tls_root, None)
    }

    pub fn swap_pins_with_origin(
        &self,
        pinned: PinnedKeys,
        tls_root: Option<Digest>,
        authority_origin: Option<String>,
    ) -> Result<SavedPins, String> {
        self.with(|held| {
            let state = PersistedLinkState {
                pinned: pinned.clone(),
                tls_root,
                authority_origin: authority_origin.clone(),
                last_view: None,
            };
            self.persist_state(&state)?;
            let saved = SavedPins {
                pinned: std::mem::replace(&mut held.pinned, pinned),
                view: held.view.take(),
                signed: held.signed.take(),
                tls_root: std::mem::replace(&mut held.tls_root, tls_root),
                tls_root_override: held.tls_root_override.take(),
                authority_origin: std::mem::replace(&mut held.authority_origin, authority_origin),
            };
            held.before_switch = saved.view.clone();
            held.provisional = false;
            Ok(saved)
        })
    }

    pub fn repin_same_enterprise(&self, pinned: PinnedKeys, tls_root: Option<Digest>) -> SavedPins {
        self.with(|held| {
            let saved = SavedPins {
                pinned: std::mem::replace(&mut held.pinned, pinned),
                view: held.view.clone(),
                signed: held.signed.clone(),
                tls_root: std::mem::replace(&mut held.tls_root, tls_root),
                tls_root_override: std::mem::replace(&mut held.tls_root_override, tls_root),
                authority_origin: held.authority_origin.clone(),
            };
            held.provisional = true;
            saved
        })
    }

    pub fn restore(&self, saved: SavedPins) {
        self.with(|held| {
            let was_provisional = held.provisional;
            let keep_live_view = match (&held.view, &saved.view) {
                (Some(live), Some(prev))
                    if live.enterprise() == saved.pinned.enterprise()
                        && (live.revision() > prev.revision()
                            || (live.revision() == prev.revision()
                                && live.issued_at_ms() > prev.issued_at_ms())) =>
                {
                    true
                }
                (Some(live), None) if live.enterprise() == saved.pinned.enterprise() => true,
                _ => false,
            };
            held.pinned = saved.pinned;
            if !keep_live_view {
                held.view = saved.view;
                held.signed = saved.signed;
            }
            held.tls_root = saved.tls_root;
            held.tls_root_override = saved.tls_root_override;
            held.authority_origin = saved.authority_origin;
            held.provisional = false;
            if !was_provisional {
                let state = PersistedLinkState {
                    pinned: held.pinned.clone(),
                    tls_root: held.tls_root,
                    authority_origin: held.authority_origin.clone(),
                    last_view: held.signed.clone(),
                };
                let _ = self.persist_state(&state);
            }
        });
    }
}

pub struct ViewCachePersonStandings {
    cache: Arc<ViewCache>,
    local_issuer: Option<String>,
}

impl ViewCachePersonStandings {
    pub fn new(cache: Arc<ViewCache>) -> Self {
        Self {
            cache,
            local_issuer: None,
        }
    }

    pub fn with_local_issuer(cache: Arc<ViewCache>, local_issuer: Option<String>) -> Self {
        Self {
            cache,
            local_issuer,
        }
    }
}

impl nessa_auth::application::ports::PersonStandings for ViewCachePersonStandings {
    fn standing(
        &self,
        principal: &PrincipalId,
    ) -> (nessa_auth::application::ports::PersonStanding, Option<u64>) {
        use crate::domain::Standing;
        use nessa_auth::application::ports::PersonStanding;
        let Some(view) = self.cache.for_standings() else {
            return (PersonStanding::Unlisted, None);
        };
        let rev = Some(view.revision().get());
        let person = PersonId::new(principal.as_str())
            .ok()
            .and_then(|id| view.person(&id))
            .or_else(|| {
                let issuer = self.local_issuer.as_deref()?;
                view.people().iter().find(|each| {
                    each.bindings().any(|binding| {
                        binding.issuer.as_str() == issuer
                            && binding.subject.as_str() == principal.as_str()
                    })
                })
            });
        let standing = match person.map(|person| person.standing()) {
            Some(Standing::Active) => PersonStanding::Active,
            Some(Standing::Suspended) => PersonStanding::Suspended,
            Some(Standing::Removed) => PersonStanding::Removed,
            None => PersonStanding::Unlisted,
        };
        (standing, rev)
    }
}

pub struct EnterpriseLinkSignIn {
    link: Arc<EnterpriseLink>,
}

impl EnterpriseLinkSignIn {
    pub fn new(link: Arc<EnterpriseLink>) -> Self {
        Self { link }
    }

    fn is_admissible_for_org(
        view: &EnterpriseView,
        organization: &OrganizationId,
        person_id: &PersonId,
    ) -> bool {
        view.of_one() || view.is_member(person_id, organization) || view.is_carried(person_id)
    }

    fn admit_from_view(
        view: &EnterpriseView,
        organization: &OrganizationId,
        person_id: &PersonId,
    ) -> nessa_auth::application::identity_verifier::EnterpriseSignInOutcome {
        use crate::domain::{ProviderRole, Standing};
        use nessa_auth::application::identity_verifier::{
            EnterprisePerson, EnterpriseSignInOutcome, ExternalRole,
        };
        if !Self::is_admissible_for_org(view, organization, person_id) {
            return EnterpriseSignInOutcome::Unlisted;
        }
        let Some(person) = view.person(person_id) else {
            return EnterpriseSignInOutcome::Unlisted;
        };
        match person.standing() {
            Standing::Removed => EnterpriseSignInOutcome::Refused,
            Standing::Suspended => {
                if person.awaits_listing() {
                    EnterpriseSignInOutcome::Unlisted
                } else {
                    EnterpriseSignInOutcome::Refused
                }
            }
            Standing::Active => {
                let Ok(principal) = PrincipalId::new(person.id().as_str()) else {
                    return EnterpriseSignInOutcome::Unavailable;
                };
                let email = person.email().and_then(|email| {
                    nessa_auth::domain::NormalizedEmail::parse(email.as_str()).ok()
                });
                let provider_role = person.provider_role().map(|role| match role {
                    ProviderRole::Admin => ExternalRole::Admin,
                    ProviderRole::Member => ExternalRole::Member,
                });
                EnterpriseSignInOutcome::Admitted(EnterprisePerson {
                    person_id: principal,
                    display_name: person.display_name().clone(),
                    email,
                    provider_role,
                    of_one: view.of_one(),
                })
            }
        }
    }
}

impl nessa_auth::application::identity_verifier::EnterpriseSignIn for EnterpriseLinkSignIn {
    fn sign_in<'a>(
        &'a self,
        identity: &'a nessa_auth::application::identity_verifier::ExternalIdentity,
        client_id: &'a str,
    ) -> nessa_auth::application::ports::PortFuture<
        'a,
        nessa_auth::application::identity_verifier::EnterpriseSignInOutcome,
    > {
        Box::pin(async move {
            use crate::domain::{Binding, VerifiedEmail};
            use nessa_auth::application::identity_verifier::EnterpriseSignInOutcome;
            let Ok(issuer) = Issuer::new(identity.issuer.as_str()) else {
                return Ok(EnterpriseSignInOutcome::Refused);
            };
            let Ok(client) = ClientId::new(client_id) else {
                return Ok(EnterpriseSignInOutcome::Refused);
            };
            let Ok(subject) = crate::domain::Subject::new(identity.subject.as_str()) else {
                return Ok(EnterpriseSignInOutcome::Refused);
            };
            let binding = Binding {
                issuer,
                client,
                subject,
            };
            let email = identity
                .profile
                .email
                .as_ref()
                .and_then(|email| VerifiedEmail::parse(email.as_str()).ok());
            let given_name = identity
                .profile
                .display_name
                .as_deref()
                .and_then(|name| nessa_auth::domain::PersonName::new(name).ok());
            let organization = self.link.organization();
            let held = self.link.cache().held();
            let bound = held.as_ref().and_then(|view| {
                let person = view.people().iter().find(|person| {
                    Self::is_admissible_for_org(view, organization, person.id())
                        && person.bindings().any(|each| each == &binding)
                })?;
                let needs_profile_sync = if !view.identity().membership.has_follower() {
                    let email_changed = email
                        .as_ref()
                        .is_some_and(|next| person.email() != Some(next));
                    let name_changed = given_name
                        .as_ref()
                        .is_some_and(|given| person.display_name() != given)
                        && (email.is_some() || person.email().is_none());
                    email_changed || name_changed
                } else {
                    false
                };
                Some((person.id().clone(), needs_profile_sync))
            });
            let display_name = given_name.unwrap_or_else(nessa_auth::domain::PersonName::unnamed);
            if let Some((person_id, false)) = bound.as_ref() {
                match self.link.refresh().await {
                    Refreshed::Applied
                    | Refreshed::Kept
                    | Refreshed::Dropped(Dropped::NotNewer) => {
                        let Some(view) = self.link.cache().held() else {
                            return Ok(EnterpriseSignInOutcome::Unavailable);
                        };
                        if !view.directory_caught_up() {
                            return Ok(EnterpriseSignInOutcome::Unavailable);
                        }
                        return Ok(Self::admit_from_view(&view, organization, person_id));
                    }
                    Refreshed::Unreachable => {
                        let Some(view) = held else {
                            return Ok(EnterpriseSignInOutcome::Unavailable);
                        };
                        return Ok(Self::admit_from_view(&view, organization, person_id));
                    }
                    Refreshed::NotHeld | Refreshed::Dropped(_) | Refreshed::PersistFailed => {
                        return Ok(EnterpriseSignInOutcome::Unavailable);
                    }
                }
            }
            match self
                .link
                .apply()
                .bind(organization, binding, email, display_name)
                .await
            {
                OrgBindAnswer::Bound { person, revision } => {
                    let _ = self.link.refresh().await;
                    let Some(view) = self.link.cache().held() else {
                        return Ok(EnterpriseSignInOutcome::Unavailable);
                    };
                    if view.revision() < revision || !view.directory_caught_up() {
                        return Ok(EnterpriseSignInOutcome::Unavailable);
                    }
                    Ok(Self::admit_from_view(&view, organization, &person))
                }
                OrgBindAnswer::Refused(Refusal::PersonRemoved) => {
                    Ok(EnterpriseSignInOutcome::Refused)
                }
                OrgBindAnswer::Busy | OrgBindAnswer::Unreachable => {
                    if let (Some(view), Some((person_id, _))) = (held, bound) {
                        return Ok(Self::admit_from_view(&view, organization, &person_id));
                    }
                    Ok(EnterpriseSignInOutcome::Unavailable)
                }
                OrgBindAnswer::Refused(_) => Ok(EnterpriseSignInOutcome::Unavailable),
            }
        })
    }
}

pub struct ViewCachePersonNames {
    linked: Arc<LinkedOrganization>,
    fallback: Arc<dyn nessa_auth::application::people_admin::PersonAdmin>,
}

impl ViewCachePersonNames {
    pub fn new(
        linked: Arc<LinkedOrganization>,
        fallback: Arc<dyn nessa_auth::application::people_admin::PersonAdmin>,
    ) -> Self {
        Self { linked, fallback }
    }
}

fn person_named<'a>(view: &'a EnterpriseView, principal: &PrincipalId) -> Option<&'a ViewPerson> {
    let Some((organization, id)) = split_org_qualified(principal.as_str()) else {
        return view.person(&PersonId::new(principal.as_str()).ok()?);
    };
    let organization = OrganizationId::new(organization).ok()?;
    let person = view.person(&PersonId::new(id).ok()?)?;
    view.is_member(person.id(), &organization).then_some(person)
}

impl nessa_auth::application::people_admin::PersonAdmin for ViewCachePersonNames {
    fn rename<'a>(
        &'a self,
        request: nessa_auth::application::people_admin::PersonRenameRequest,
    ) -> nessa_auth::application::ports::PortFuture<
        'a,
        u64,
        nessa_auth::application::people_admin::PersonAdminError,
    > {
        use nessa_auth::application::people_admin::PersonAdminError;
        Box::pin(async move {
            let Some(view) = self.linked.link.cache().held() else {
                return self.fallback.rename(request).await;
            };
            if !view.of_one() {
                return Err(PersonAdminError::Unavailable);
            }
            let Some(initiator) = self.linked.local_person(&request.initiator).await else {
                return Err(PersonAdminError::Unavailable);
            };
            let person = match PersonId::new(request.person.as_str()) {
                Ok(id) => id,
                Err(_) => match self.linked.local_person(&request.person).await {
                    Some(id) => id,
                    None => return Err(PersonAdminError::NotFound),
                },
            };
            let Ok(expected) = Revision::new(request.base_revision) else {
                return Err(PersonAdminError::RevisionConflict {
                    revision: view.revision().get(),
                });
            };
            match self
                .linked
                .relay_admin(
                    expected,
                    AdminCaller::Local(initiator),
                    AdminChange::Rename {
                        person,
                        display_name: request.name,
                    },
                )
                .await
            {
                AdminRelayAnswer::Committed(revision) => Ok(revision.get()),
                AdminRelayAnswer::Refused(Refusal::UnknownPerson) => {
                    Err(PersonAdminError::NotFound)
                }
                AdminRelayAnswer::Conflict => Err(self.linked.moved_from(expected).await.map_or(
                    PersonAdminError::Unavailable,
                    |revision| PersonAdminError::RevisionConflict {
                        revision: revision.get(),
                    },
                )),
                _ => Err(PersonAdminError::Unavailable),
            }
        })
    }

    fn names<'a>(
        &'a self,
        organization: &'a OrganizationId,
        principals: &'a [PrincipalId],
    ) -> nessa_auth::application::ports::PortFuture<
        'a,
        BTreeMap<PrincipalId, nessa_auth::domain::PersonName>,
        nessa_auth::application::people_admin::PersonAdminError,
    > {
        Box::pin(async move { Ok(self.names_with_revision(organization, principals).await?.0) })
    }

    fn names_with_revision<'a>(
        &'a self,
        organization: &'a OrganizationId,
        principals: &'a [PrincipalId],
    ) -> nessa_auth::application::ports::PortFuture<
        'a,
        (
            BTreeMap<PrincipalId, nessa_auth::domain::PersonName>,
            Option<u64>,
        ),
        nessa_auth::application::people_admin::PersonAdminError,
    > {
        Box::pin(async move {
            let mut found = BTreeMap::new();
            let mut missing = Vec::new();
            let mut revision = None;
            if let Some(view) = self.linked.link.cache().held() {
                revision = Some(view.revision().get());
                let local_issuer = self
                    .linked
                    .link
                    .own()
                    .local_issuer
                    .as_ref()
                    .map(|issuer| issuer.as_str());
                for principal in principals {
                    let person = person_named(&view, principal).or_else(|| {
                        let issuer = local_issuer?;
                        view.people().iter().find(|each| {
                            each.bindings().any(|binding| {
                                binding.issuer.as_str() == issuer
                                    && binding.subject.as_str() == principal.as_str()
                            })
                        })
                    });
                    let name = person
                        .map(|person| person.display_name())
                        .filter(|name| **name != nessa_auth::domain::PersonName::unnamed());
                    if let Some(name) = name {
                        found.insert(principal.clone(), name.clone());
                    } else {
                        missing.push(principal.clone());
                    }
                }
            } else {
                missing.extend(principals.iter().cloned());
            }
            if !missing.is_empty() {
                let fallback_names = self.fallback.names(organization, &missing).await?;
                found.extend(fallback_names);
            }
            Ok((found, revision))
        })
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
    PersistFailed,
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
    ports: RwLock<LinkPorts>,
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
            ports: RwLock::new(ports),
            cache,
            own,
            lane: tokio::sync::Mutex::new(Lane { published: None }),
        }
    }

    fn feed(&self) -> Arc<dyn AuthorityFeed> {
        self.ports
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .feed
            .clone()
    }

    fn apply(&self) -> Arc<dyn AuthorityApply> {
        self.ports
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .apply
            .clone()
    }

    pub fn switch_ports(&self, ports: LinkPorts) {
        *self.ports.write().unwrap_or_else(PoisonError::into_inner) = ports;
    }

    pub fn organization(&self) -> &OrganizationId {
        &self.organization
    }

    pub fn cache(&self) -> &Arc<ViewCache> {
        &self.cache
    }

    pub fn own(&self) -> &OwnFacts {
        &self.own
    }

    pub fn swap_pins(
        &self,
        pinned: PinnedKeys,
        tls_root: Option<Digest>,
    ) -> Result<SavedPins, String> {
        self.cache.swap_pins(pinned, tls_root)
    }

    pub fn repin_same_enterprise(&self, pinned: PinnedKeys, tls_root: Option<Digest>) -> SavedPins {
        self.cache.repin_same_enterprise(pinned, tls_root)
    }

    pub fn restore_pins(&self, saved: SavedPins) {
        self.cache.restore(saved);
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
        match self
            .feed()
            .view(&self.organization, self.cache.mark())
            .await
        {
            FeedAnswer::View(delivered) => match self.cache.offer(&delivered) {
                Offered::Applied => Refreshed::Applied,
                Offered::Dropped(reason) => Refreshed::Dropped(reason),
                Offered::PersistFailed => Refreshed::PersistFailed,
            },
            FeedAnswer::NotModified => Refreshed::Kept,
            FeedAnswer::NotHeld => Refreshed::NotHeld,
            FeedAnswer::Unreachable => Refreshed::Unreachable,
        }
    }

    pub async fn catch_up(&self) {
        let _ = nessa_timer::clock::timeout(SETTLE_READ, self.refresh()).await;
    }

    pub async fn refresh_unconditional(&self) -> Refreshed {
        match self.feed().view(&self.organization, None).await {
            FeedAnswer::View(delivered) => match self.cache.offer(&delivered) {
                Offered::Applied => Refreshed::Applied,
                Offered::Dropped(reason) => Refreshed::Dropped(reason),
                Offered::PersistFailed => Refreshed::PersistFailed,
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
                self.catch_up().await;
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
        let answer = self.apply().apply(&self.organization, change).await;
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
                .apply()
                .bind(&self.organization, member.binding, None, member.name)
                .await
            {
                OrgBindAnswer::Bound { person, .. } => {
                    people.insert(member.principal, person);
                }
                OrgBindAnswer::Refused(Refusal::PersonRemoved) => {}
                OrgBindAnswer::Refused(refusal) => return Passed::Refused(refusal),
                OrgBindAnswer::Busy => return Passed::Busy,
                OrgBindAnswer::Unreachable => return Passed::Unreachable,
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
            && view
                .org(&self.organization)
                .is_some_and(|entry| entry.origin == self.own.origin)
        {
            return Passed::Unchanged;
        }
        let Ok(publication) =
            publication_of(&self.organization, snapshot.revision, &content, &self.own)
        else {
            return Passed::TooLarge;
        };
        let answer = self
            .apply()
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

    pub async fn offer(
        &self,
        subject: crate::domain::ShareSubject,
        offer_revision: u64,
    ) -> ApplyAnswer {
        let Ok(revision) = Revision::new(offer_revision) else {
            return ApplyAnswer::Unchanged;
        };
        let answer = self
            .apply()
            .apply(
                &self.organization,
                Change::Offer {
                    resource_org: self.organization.clone(),
                    subject,
                    offer_revision: revision,
                },
            )
            .await;
        if matches!(answer, ApplyAnswer::Committed | ApplyAnswer::Refused(_)) {
            self.refresh().await;
        }
        answer
    }

    pub async fn withdraw_offer(
        &self,
        subject: crate::domain::ShareSubject,
        offer_revision: u64,
    ) -> ApplyAnswer {
        let Ok(revision) = Revision::new(offer_revision) else {
            return ApplyAnswer::Unchanged;
        };
        let answer = self
            .apply()
            .apply(
                &self.organization,
                Change::WithdrawOffer {
                    resource_org: self.organization.clone(),
                    subject,
                    offer_revision: revision,
                },
            )
            .await;
        if matches!(answer, ApplyAnswer::Committed | ApplyAnswer::Refused(_)) {
            self.refresh().await;
        }
        answer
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

pub fn status_of(view: &EnterpriseView, admin: Option<bool>, now_ms: u64) -> EnterpriseStatus {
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
    EnterpriseStatus {
        enterprise: view.enterprise().clone(),
        name: view.name().as_str().to_owned(),
        of_one: view.of_one(),
        admin,
        organizations,
        revision: view.revision().get(),
        issued_at_ms: view.issued_at_ms(),
        age_ms: now_ms.saturating_sub(view.issued_at_ms()),
        max_age_ms: view.max_age_ms(),
        fresh: fresh(view, now_ms),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InspectedInvite {
    pub enterprise: EnterpriseId,
    pub enterprise_name: String,
    pub organization_name: String,
    pub expires_at_ms: u64,
    pub authority_origin: String,
    pub fingerprint: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InspectInviteError {
    InvalidToken,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum JoinOutcome {
    Joined {
        enterprise: EnterpriseId,
        revision: Revision,
    },
    InviteTokenInvalid,
    Refused(Refusal),
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RepinOutcome {
    Repinned { revision: Revision },
    InviteTokenInvalid,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenInvite {
    pub invite: InviteRef,
    pub organization_name: String,
    pub issued_by: Option<(PersonId, String)>,
    pub expires_at_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedAdmin {
    pub expected_revision: Revision,
    pub nonce: Option<String>,
    pub issuer: String,
    pub client_id: String,
}

pub struct ConnectedAuthority {
    pub feed: Arc<dyn AuthorityFeed>,
    pub apply: Arc<dyn AuthorityApply>,
    pub join: Arc<dyn JoinTarget>,
    pub admin: Arc<dyn AuthorityAdmin>,
}

pub trait AuthorityConnector: Send + Sync {
    fn connect(
        &self,
        enterprise: EnterpriseId,
        address: AuthorityAddress,
        cache: Arc<ViewCache>,
    ) -> ConnectedAuthority;
}

pub struct LinkedOrganization {
    pub link: Arc<EnterpriseLink>,
    pub registry: Arc<dyn OrganizationRegistry>,
    pub fence: Arc<dyn RegistryFence>,
    pub codec: Option<Arc<dyn EnterpriseWireCodec>>,
    pub connector: Option<Arc<dyn AuthorityConnector>>,
    pub admin_relay: RwLock<Option<Arc<dyn AuthorityAdmin>>>,
    pub policy: Option<Arc<dyn crate::application::EnterprisePolicyEvaluator>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Asked {
    Left(Left),
    NotMember,
    NotRecorded,
}

impl LinkedOrganization {
    fn current_admin_relay(&self) -> Option<Arc<dyn AuthorityAdmin>> {
        self.admin_relay
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
    pub fn inspect_invite(&self, raw_token: &str) -> Result<InspectedInvite, InspectInviteError> {
        let Some(codec) = &self.codec else {
            return Err(InspectInviteError::Unavailable);
        };
        let token = codec
            .decode_invite_token(raw_token)
            .ok_or(InspectInviteError::InvalidToken)?;
        Ok(InspectedInvite {
            enterprise: token.enterprise.clone(),
            enterprise_name: token.enterprise_name.as_str().to_owned(),
            organization_name: token.organization_name.as_str().to_owned(),
            expires_at_ms: token.expires_at_ms.get(),
            authority_origin: token.authority.origin().as_str().to_owned(),
            fingerprint: token.fingerprint().as_str().to_owned(),
        })
    }

    pub fn waits(&self, raw_token: &str, now_ms: u64) -> bool {
        let of_one = self.link.cache().held().is_some_and(|view| view.of_one());
        let token = self.codec.as_ref().filter(|_| of_one);
        token
            .and_then(|codec| codec.decode_invite_token(raw_token))
            .is_some_and(|token| now_ms < token.expires_at_ms.get())
    }

    pub async fn local_person(&self, principal: &PrincipalId) -> Option<PersonId> {
        let view = self.link.cache().held()?;
        let resolved = self
            .registry
            .person_of(self.link.organization(), principal)
            .await
            .ok()
            .flatten()
            .unwrap_or_else(|| principal.clone());
        let snapshot = self
            .registry
            .snapshot(self.link.organization())
            .await
            .ok()?;
        let listed = members_of(
            &view,
            self.link.organization(),
            self.link.own(),
            &snapshot.people,
        );
        listed.listed.get(&resolved).cloned()
    }

    pub async fn join(&self, raw_token: &str, principal: &PrincipalId) -> JoinOutcome {
        let Some(codec) = &self.codec else {
            return JoinOutcome::Unavailable;
        };
        let Some(token) = codec.decode_invite_token(raw_token) else {
            return JoinOutcome::InviteTokenInvalid;
        };
        let Some(connector) = &self.connector else {
            return JoinOutcome::Unavailable;
        };
        let Ok(_steady) = self.fence.steady().await else {
            return JoinOutcome::Unavailable;
        };
        let mut lane = self.link.lane.lock().await;
        let _ = self.link.pass(&mut lane, self.registry.as_ref()).await;
        let Some(view) = self.link.cache().held() else {
            return JoinOutcome::Unavailable;
        };
        let Some(accepted_by) = self.local_person(principal).await else {
            return JoinOutcome::Unavailable;
        };
        let identity = view.identity();
        let mut joining = Vec::new();
        for person_record in view.people() {
            let binding = person_record
                .bindings()
                .find(|binding| {
                    binding.issuer == identity.issuer && binding.client == identity.client
                })
                .or_else(|| person_record.bindings().next());
            if let Some(binding) = binding {
                joining.push(JoiningPerson {
                    person: person_record.id().clone(),
                    binding: binding.clone(),
                    standing: if person_record.awaits_listing() {
                        Standing::Active
                    } else {
                        person_record.standing()
                    },
                });
            }
        }
        let Ok(people) = JoiningPeople::new(joining) else {
            return JoinOutcome::Unavailable;
        };
        let acceptance = Acceptance {
            invite: token.invite.clone(),
            enterprise: token.enterprise.clone(),
            organization: self.link.organization().clone(),
            current_enterprise: view.enterprise().clone(),
            keys: self.link.own().keys.clone(),
            origin: self.link.own().origin.clone(),
            people,
            accepted_by,
        };
        let connected = connector.connect(
            token.enterprise.clone(),
            token.authority.clone(),
            self.link.cache().clone(),
        );
        let origin = Some(token.authority.origin().as_str().to_owned());
        match connected.join.join(acceptance).await {
            JoinAnswer::Joined {
                enterprise,
                revision,
            } => {
                if self
                    .link
                    .cache()
                    .swap_pins_with_origin(
                        token.pins(self.link.organization().clone()),
                        Some(*token.authority.tls_root_sha256()),
                        origin,
                    )
                    .is_err()
                {
                    return JoinOutcome::Unavailable;
                }
                self.link.switch_ports(LinkPorts {
                    feed: connected.feed,
                    apply: connected.apply,
                });
                *self
                    .admin_relay
                    .write()
                    .unwrap_or_else(PoisonError::into_inner) = Some(connected.admin);
                lane.published = None;
                let _ = self.link.refresh().await;
                JoinOutcome::Joined {
                    enterprise,
                    revision,
                }
            }
            JoinAnswer::Refused(refusal) if !view.of_one() => JoinOutcome::Refused(refusal),
            unfinished => {
                let pins = token.pins(self.link.organization().clone());
                if let FeedAnswer::View(signed) =
                    connected.feed.view(self.link.organization(), None).await
                {
                    if let Some(verified) = self.link.cache().verify_view(&signed, &pins) {
                        let joined_there = verified.enterprise() == &token.enterprise
                            && verified
                                .org(self.link.organization())
                                .is_some_and(|org| org.state == OrgState::Joined);
                        if joined_there {
                            let revision = verified.revision();
                            if self
                                .link
                                .cache()
                                .swap_pins_with_origin(
                                    pins,
                                    Some(*token.authority.tls_root_sha256()),
                                    origin,
                                )
                                .is_err()
                            {
                                return JoinOutcome::Unavailable;
                            }
                            self.link.switch_ports(LinkPorts {
                                feed: connected.feed,
                                apply: connected.apply,
                            });
                            *self
                                .admin_relay
                                .write()
                                .unwrap_or_else(PoisonError::into_inner) = Some(connected.admin);
                            lane.published = None;
                            let _ = self.link.cache().offer(&signed);
                            return JoinOutcome::Joined {
                                enterprise: token.enterprise,
                                revision,
                            };
                        }
                    }
                }
                match unfinished {
                    JoinAnswer::Refused(refusal) => JoinOutcome::Refused(refusal),
                    _ => JoinOutcome::Unavailable,
                }
            }
        }
    }

    pub async fn repin(&self, raw_token: &str) -> RepinOutcome {
        let Some(codec) = &self.codec else {
            return RepinOutcome::Unavailable;
        };
        let Some(token) = codec.decode_invite_token(raw_token) else {
            return RepinOutcome::InviteTokenInvalid;
        };
        let _lane = self.link.lane.lock().await;
        let current_enterprise = self
            .link
            .cache()
            .held()
            .map(|view| view.enterprise().clone())
            .unwrap_or_else(|| self.link.cache().enterprise());
        if current_enterprise != token.enterprise {
            return RepinOutcome::Unavailable;
        }
        let saved = self.link.repin_same_enterprise(
            token.pins(self.link.organization().clone()),
            Some(*token.authority.tls_root_sha256()),
        );
        match self.link.refresh_unconditional().await {
            Refreshed::Applied | Refreshed::Dropped(Dropped::NotNewer) => {
                match self.link.cache().held() {
                    Some(refreshed) => RepinOutcome::Repinned {
                        revision: refreshed.revision(),
                    },
                    None => {
                        self.link.restore_pins(saved);
                        RepinOutcome::Unavailable
                    }
                }
            }
            Refreshed::Kept
            | Refreshed::Dropped(_)
            | Refreshed::PersistFailed
            | Refreshed::NotHeld
            | Refreshed::Unreachable => {
                self.link.restore_pins(saved);
                RepinOutcome::Unavailable
            }
        }
    }

    pub async fn status(
        &self,
        principal: &PrincipalId,
        organization_admin: bool,
        now_ms: u64,
    ) -> Option<EnterpriseStatus> {
        let person = self.local_person(principal).await;
        let view = self.link.cache().held()?;
        let admin = if view.of_one() {
            Some(organization_admin)
        } else {
            person.map(|person| view.is_admin(&person))
        };
        Some(status_of(&view, admin, now_ms))
    }

    pub async fn may_list_invites(&self, principal: &PrincipalId) -> bool {
        let Some(person) = self.local_person(principal).await else {
            return false;
        };
        let view = self.link.cache().held();
        match (&self.policy, view) {
            (Some(policy), Some(view)) => policy.may_list_invites(&person, &view),
            _ => false,
        }
    }

    pub fn invites(&self) -> Option<Vec<OpenInvite>> {
        let view = self.link.cache().held()?;
        Some(
            view.invites()
                .iter()
                .map(|inv| {
                    let issued_by = inv.issued_by.as_ref().map(|person| {
                        let name = view
                            .person(person)
                            .map(|record| record.display_name().as_str().to_owned())
                            .unwrap_or_else(|| person.as_str().to_owned());
                        (person.clone(), name)
                    });
                    OpenInvite {
                        invite: inv.invite.clone(),
                        organization_name: inv.organization_name.as_str().to_owned(),
                        issued_by,
                        expires_at_ms: inv.expires_at_ms.get(),
                    }
                })
                .collect(),
        )
    }

    pub fn prepare_admin(&self, change: &AdminChange) -> Option<PreparedAdmin> {
        let view = self.link.cache().held()?;
        let expected_revision = view.revision();
        let issuer = view.identity().issuer.as_str().to_owned();
        let client_id = view.identity().client.as_str().to_owned();
        if view.of_one() {
            return Some(PreparedAdmin {
                expected_revision,
                nonce: None,
                issuer,
                client_id,
            });
        }
        let audience = self.current_admin_relay()?.authority_origin()?;
        let codec = self.codec.as_ref()?;
        let nonce =
            codec.admin_intent_nonce(view.enterprise(), &audience, change, expected_revision);
        Some(PreparedAdmin {
            expected_revision,
            nonce: Some(nonce),
            issuer,
            client_id,
        })
    }

    pub async fn relay_admin(
        &self,
        expected: Revision,
        caller: AdminCaller<'_>,
        change: AdminChange,
    ) -> AdminRelayAnswer {
        let Some(view) = self.link.cache().held() else {
            return AdminRelayAnswer::Unavailable;
        };
        let Some(relay) = self.current_admin_relay() else {
            return AdminRelayAnswer::Unavailable;
        };
        let answer = relay
            .relay_admin(view.enterprise(), caller, expected, change)
            .await;
        if matches!(
            answer,
            AdminRelayAnswer::Committed(_) | AdminRelayAnswer::Invited { .. }
        ) {
            let _ = self.link.refresh().await;
        }
        answer
    }

    pub async fn moved_from(&self, expected: Revision) -> Option<Revision> {
        let read = matches!(
            self.link.refresh().await,
            Refreshed::Applied | Refreshed::Kept | Refreshed::Dropped(Dropped::NotNewer)
        );
        let now = self.link.cache().held()?.revision();
        (read && now != expected).then_some(now)
    }

    pub fn encode_invite_token(&self, token: &crate::domain::InviteToken) -> Option<String> {
        self.codec.as_ref()?.encode_invite_token(token)
    }

    pub async fn admin_people(
        &self,
        caller: &PrincipalId,
        query: Option<&str>,
        after: Option<&PersonId>,
        standing: Option<crate::domain::Standing>,
    ) -> crate::application::AdminPeopleAnswer {
        use crate::application::AdminPeopleAnswer;
        let Some(person) = self.local_person(caller).await else {
            return AdminPeopleAnswer::Refused(Refusal::NotPermitted);
        };
        let Some(relay) = self.current_admin_relay() else {
            return AdminPeopleAnswer::Unavailable;
        };
        relay.admin_people(&person, query, after, standing).await
    }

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
        Refreshed::PersistFailed => {
            tracing::warn!("the enterprise link state could not be persisted")
        }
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
    let mut views = link.cache.subscribe_views();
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
        let _ = views.borrow_and_update();
        let inputs = (registry.revisions.revision().ok(), held_revision(&link));
        let mut wait = every;
        if inputs.0.is_none() || passed.as_ref() != Some(&inputs) {
            match link.publish(registry.registry.as_ref()).await {
                Passed::Published | Passed::Unchanged | Passed::Bound => {
                    passed = Some(inputs);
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
        let _ = nessa_timer::clock::timeout(wait, async {
            tokio::select! {
                _ = wake.notified() => {}
                changed = views.changed() => {
                    let _ = changed;
                }
            }
        })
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
    pub origin: Option<HttpOrigin>,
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
    settings
        .organization_name
        .map(|name| {
            name.chars()
                .filter(|character| !character.is_control())
                .take(MAX_NAME_CHARS)
                .collect::<String>()
                .trim()
                .to_owned()
        })
        .filter(|name| OrgName::new(name.clone()).is_ok())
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
        origin: settings.origin.clone(),
    })
}
