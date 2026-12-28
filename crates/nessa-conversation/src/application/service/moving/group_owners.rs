use super::super::{
    to_its_end, ChannelError, ConversationCaller, ConversationError, ConversationService,
};
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    Catalogue, ListedConversation, OwnerTransfer, Reader, RequestShape,
};
use crate::domain::{Channel, ChannelId, Conversation, ConversationRefusal};
use nessa_auth_ports::{
    application::app_credential::is_app_principal, application::app_credential::AppReach,
    application::app_credential::AppReaches, application::group_admin::GroupClosureReader,
    application::ports::AccessError,
};
use nessa_auth_ports::{
    application::owner_moves::OwnerMoves, application::owner_moves::OwnerMoving,
    application::owner_moves::OwnersSteady,
};
use nessa_auth_ports::{
    domain::AppNamespace, domain::Owner, domain::OwnerRef, domain::PrincipalId,
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_types::app_identity::ExtensionAppId;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferredWork {
    Conversation(ConversationId),
    Channel(ChannelId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerTransferred {
    pub from: Owner,
    pub to: Owner,
    pub conversations: usize,
}

pub trait ChannelWork: Send + Sync {
    fn holds(&self, owner: &Owner, channel: &ChannelId) -> Result<bool, ConversationError>;
}

#[derive(Clone)]
pub enum ChannelWorkStore {
    Open(Arc<dyn ChannelWork>),
    NotOpened,
}

#[derive(Clone)]
pub struct ChannelWorkStores {
    pub issues: ChannelWorkStore,
}

impl ChannelWorkStores {
    fn holds(&self, owner: &Owner, channel: &ChannelId) -> Result<bool, ConversationError> {
        let Self { issues } = self;
        match issues {
            ChannelWorkStore::Open(store) => store.holds(owner, channel),
            ChannelWorkStore::NotOpened => Err(ConversationError::Unavailable),
        }
    }
}

impl ConversationService {
    pub(in crate::application::service) fn group_closure(
        &self,
    ) -> Option<&Arc<dyn GroupClosureReader>> {
        self.inner.moving.group_closure.get()
    }

    pub fn bind_channel_work(&self, work: ChannelWorkStores) {
        assert!(
            self.inner.moving.channel_work.set(work).is_ok(),
            "channel_work wired once"
        );
    }

    pub fn owner_moves(&self) -> &OwnerMoves {
        &self.inner.owner_moves
    }

    pub(in crate::application::service) async fn channel_owner_now(
        &self,
        channel: &Channel,
        _steady: &OwnersSteady,
    ) -> Result<Owner, ConversationError> {
        Ok(match self.channel_store() {
            Some(store) => store
                .get(channel.id())
                .await?
                .map_or_else(|| channel.owner().clone(), |now| now.owner().clone()),
            None => channel.owner().clone(),
        })
    }

    pub fn bind_group_closure(&self, groups: Arc<dyn GroupClosureReader>) {
        assert!(
            self.inner.moving.group_closure.set(groups).is_ok(),
            "group_closure wired once"
        );
    }

    pub fn bind_app_reaches(&self, apps: Arc<dyn AppReaches>) {
        assert!(
            self.inner.moving.app_reaches.set(apps).is_ok(),
            "app_reaches wired once"
        );
    }

    fn app_reach(
        &self,
        caller: &ConversationCaller,
    ) -> Result<Option<AppReach>, ConversationError> {
        let Some(apps) = self.inner.moving.app_reaches.get() else {
            return Ok(None);
        };
        apps.reach(
            &caller.organization_id,
            &caller.principal_id,
            self.inner.clock.unix_milliseconds() / 1000,
        )
        .map_err(|_| ConversationError::Unavailable)
    }

    pub(super) fn app_acts_for(
        &self,
        caller: &ConversationCaller,
    ) -> Result<Option<Owner>, ConversationError> {
        if !is_app_principal(&caller.principal_id) {
            return Ok(None);
        }
        Ok(self
            .app_reach(caller)?
            .map(|reach| Owner::person(caller.organization_id.clone(), reach.acts_for)))
    }

    pub fn catalogue_owner(&self, caller: &ConversationCaller) -> Result<Owner, ConversationError> {
        self.catalogue_person(caller)
            .map(|person| Owner::person(caller.organization_id.clone(), person))
    }

    pub(in crate::application::service) fn catalogue_person(
        &self,
        caller: &ConversationCaller,
    ) -> Result<PrincipalId, ConversationError> {
        if !is_app_principal(&caller.principal_id) || self.inner.moving.app_reaches.get().is_none()
        {
            return Ok(caller.principal_id.clone());
        }
        self.app_reach(caller)?
            .map(|reach| reach.acts_for)
            .ok_or(ConversationError::NotFound)
    }

    pub(in crate::application::service) fn sending_plugin(
        &self,
        caller: &ConversationCaller,
    ) -> Result<Option<ExtensionAppId>, ConversationError> {
        if !is_app_principal(&caller.principal_id) || self.inner.moving.app_reaches.get().is_none()
        {
            return Ok(None);
        }
        match self.app_reach(caller)? {
            Some(reach) => Ok(Some(reach.app)),
            None => Err(ConversationError::NotFound),
        }
    }

    pub(in crate::application::service) fn writing_app(
        &self,
        caller: &ConversationCaller,
    ) -> Result<Option<AppReach>, ConversationError> {
        if !is_app_principal(&caller.principal_id) {
            return Ok(None);
        }
        self.app_reach(caller)?
            .map(Some)
            .ok_or(ConversationError::NotFound)
    }

    pub(in crate::application::service) fn opener(
        record: &Conversation,
        caller: &ConversationCaller,
    ) -> Result<ConversationCaller, ConversationError> {
        if !is_app_principal(&caller.principal_id) {
            return Ok(caller.clone());
        }
        ConversationCaller::owner_of(record, &caller.surface_id, &caller.action_id)
    }

    fn listed_for_app(
        &self,
        caller: &ConversationCaller,
    ) -> Result<Option<Owner>, ConversationError> {
        let Some(person) = self.app_acts_for(caller)? else {
            return Ok(None);
        };
        let ask = AccessAsk {
            subject: AccessSubject::Person {
                organization: &caller.organization_id,
                principal: &caller.principal_id,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action: AccessAction::List,
            resource: AccessResource::Catalogue {
                owner: &person,
                app_namespace: &AppNamespace::DEFAULT,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        };
        match self.inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { .. } => Ok(Some(person)),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Unavailable),
            AccessDecision::Deny(_) => Ok(None),
        }
    }

    pub(in crate::application::service) async fn listed_in_app_projects(
        &self,
        caller: &ConversationCaller,
        archived: bool,
    ) -> Result<Vec<ListedConversation>, ConversationError> {
        if self.app_acts_for(caller)?.is_none() {
            return Ok(Vec::new());
        }
        let ids = self
            .inner
            .metadata
            .of_app(&caller.organization_id, &caller.principal_id)
            .await?;
        self.inner
            .listing
            .listed(&ids, archived, &Reader::Owner)
            .await
    }

    pub(in crate::application::service) fn unplaced_owner(
        &self,
        caller: &ConversationCaller,
        proposed: impl Fn(Owner) -> Result<Conversation, ConversationError>,
    ) -> Result<Owner, ConversationError> {
        if let Some(person) = self.app_acts_for(caller)? {
            match self.access().admit(&proposed(person.clone())?, caller) {
                Ok(()) => return Ok(person),
                Err(ConversationRefusal::NotFound | ConversationRefusal::Deleted) => {}
                Err(refusal) => return Err(refusal.into()),
            }
        }
        Ok(caller.owner())
    }

    pub async fn reached_catalogues(
        &self,
        caller: &ConversationCaller,
        first: Owner,
    ) -> Result<Vec<Catalogue>, ConversationError> {
        let whole = self.reached_owners(caller, first)?;
        let mut part = Vec::new();
        if let Some(person) = self.app_acts_for(caller)? {
            let (organization, app) = (&caller.organization_id, &caller.principal_id);
            part.push(person);
            part.extend(self.inner.listing.owners_of_app(organization, app).await?);
            part.retain(|owner| !whole.contains(owner));
        }
        let whole = whole.into_iter().map(Catalogue::whole);
        let part = part.into_iter().map(|owner| Catalogue {
            owner,
            only_of_app: Some(caller.principal_id.clone()),
        });
        let mut catalogues: Vec<_> = whole.chain(part).collect();
        catalogues.sort_by_cached_key(|catalogue| {
            let subject = catalogue.owner.subject();
            (subject.kind(), subject.id().to_owned())
        });
        catalogues.dedup();
        Ok(catalogues)
    }

    pub(in crate::application::service) fn reached_owners(
        &self,
        caller: &ConversationCaller,
        first: Owner,
    ) -> Result<Vec<Owner>, ConversationError> {
        let mut owners = vec![first];
        owners.extend(self.listed_for_app(caller)?);
        let Some(groups) = self.inner.moving.group_closure.get() else {
            return Ok(owners);
        };
        match groups.closure(&caller.organization_id, &caller.principal_id) {
            Ok(closure) => {
                if let Some(person) = closure.stands_for {
                    let owner = Owner::person(caller.organization_id.clone(), person);
                    if !owners.contains(&owner) {
                        owners.push(owner);
                    }
                }
                owners.extend(closure.groups.into_iter().map(|group| {
                    Owner::new(caller.organization_id.clone(), OwnerRef::Group(group))
                }))
            }
            Err(AccessError::Denied | AccessError::InactiveMembership) => {}
            Err(_) => return Err(ConversationError::Unavailable),
        }
        Ok(owners)
    }

    pub async fn transfer_owner(
        &self,
        caller: &ConversationCaller,
        work: &TransferredWork,
        to: Owner,
        profile: Option<&crate::domain::ProfileId>,
    ) -> Result<OwnerTransferred, ChannelError> {
        let service = self.clone();
        let (caller, work, profile) = (caller.clone(), work.clone(), profile.cloned());
        to_its_end(async move {
            let profile = profile.as_ref();
            service.move_owner(&caller, &work, to, profile).await
        })
        .await
        .map_err(|_| ChannelError::Unavailable)?
    }

    async fn move_owner(
        &self,
        caller: &ConversationCaller,
        work: &TransferredWork,
        to: Owner,
        profile: Option<&crate::domain::ProfileId>,
    ) -> Result<OwnerTransferred, ChannelError> {
        let _admission = self.admit().await.map_err(|_| ChannelError::Unavailable)?;
        let moving = self.inner.owner_moves.moving().await;
        caller.actor().map_err(|_| ChannelError::InvalidInput)?;
        if to.organization() != &caller.organization_id {
            return Err(ChannelError::Forbidden);
        }
        match work {
            TransferredWork::Conversation(id) => {
                let record = self
                    .inner
                    .metadata
                    .load(id)
                    .await?
                    .filter(|record| record.organization() == &caller.organization_id)
                    .ok_or(ChannelError::Forbidden)?;
                if let Some(store) = self.channel_store() {
                    if store.channel_of(id).await?.is_some() {
                        return Err(ChannelError::InvalidInput);
                    }
                }
                self.admit_channel(
                    caller,
                    AccessAction::OwnerTransfer,
                    AccessResource::Conversation {
                        id: None,
                        owner: record.owner(),
                        app_namespace: record.app_namespace(),
                        deleted: record.deletion().is_some(),
                        created_by: None,
                        project_lead: None,
                        asked_of: None,
                        agent: None,
                        made_for: record.made_for(),
                        full_access: record.approval_mode() == ConversationApprovalMode::Full,
                        decision_helper: record.is_decision_helper(),
                    },
                )?;
                self.admit_channel(
                    caller,
                    AccessAction::OwnerTransfer,
                    AccessResource::Catalogue {
                        owner: &to,
                        app_namespace: record.app_namespace(),
                    },
                )?;
                let from = record.owner().clone();
                let profiles = self
                    .plan_profile_moves(caller, std::slice::from_ref(id), &to, profile)
                    .await?;
                let moved = usize::from(
                    self.move_conversation(caller, &record, &to, &moving)
                        .await?,
                );
                self.apply_profile_moves(caller, profiles.as_ref())
                    .await
                    .map_err(cut_short)?;
                Ok(OwnerTransferred {
                    from,
                    to,
                    conversations: moved,
                })
            }
            TransferredWork::Channel(id) => {
                let store = self
                    .channel_store()
                    .cloned()
                    .ok_or(ChannelError::NotConfigured)?;
                let channel = store
                    .get(id)
                    .await?
                    .filter(|channel| channel.owner().organization() == &caller.organization_id)
                    .ok_or(ChannelError::Forbidden)?;
                let from = channel.owner().clone();
                self.admit_channel(
                    caller,
                    AccessAction::OwnerTransfer,
                    AccessResource::Channel {
                        id: None,
                        owner: &from,
                        made_for: None,
                    },
                )?;
                if from != to {
                    self.admit_channel(
                        caller,
                        AccessAction::OwnerTransfer,
                        AccessResource::Catalogue {
                            owner: &to,
                            app_namespace: &AppNamespace::DEFAULT,
                        },
                    )?;
                }
                let mut inside = Vec::new();
                for conversation in store.conversations_in(id).await? {
                    if let Some(record) = self.inner.metadata.load(&conversation).await? {
                        if record.deletion().is_none() {
                            inside.push(conversation);
                        }
                    }
                }
                let profiles = self
                    .plan_profile_moves(caller, &inside, &to, profile)
                    .await?;
                if from != to {
                    let work = self
                        .inner
                        .moving
                        .channel_work
                        .get()
                        .ok_or(ChannelError::Unavailable)?;
                    if work.holds(&from, id)? {
                        return Err(ChannelError::HoldsIssues);
                    }
                    let transfer = OwnerTransfer {
                        from: from.clone(),
                        to: to.clone(),
                        initiator: caller.principal_id.clone(),
                        surface: caller.surface_id.clone(),
                        action: caller.action_id.clone(),
                        at_ms: self.inner.clock.unix_milliseconds(),
                    };
                    if !store.transfer(id, &transfer, &moving).await? {
                        return Err(ChannelError::RequestConflict);
                    }
                }
                let mut moved = 0;
                let there = store.conversations_in(id).await;
                for conversation in there.map_err(cut_short)? {
                    let record = self.inner.metadata.load(&conversation).await;
                    let Some(record) = record.map_err(cut_short)? else {
                        continue;
                    };
                    if record.deletion().is_none()
                        && self
                            .move_conversation(caller, &record, &to, &moving)
                            .await
                            .map_err(cut_short)?
                    {
                        moved += 1;
                    }
                }
                self.apply_profile_moves(caller, profiles.as_ref())
                    .await
                    .map_err(cut_short)?;
                Ok(OwnerTransferred {
                    from,
                    to,
                    conversations: moved,
                })
            }
        }
    }

    async fn move_conversation(
        &self,
        caller: &ConversationCaller,
        record: &Conversation,
        to: &Owner,
        moving: &OwnerMoving,
    ) -> Result<bool, ConversationError> {
        let from = record.owner().clone();
        let moved = self
            .inner
            .metadata
            .transfer(
                record.id(),
                &OwnerTransfer {
                    from: from.clone(),
                    to: to.clone(),
                    initiator: caller.principal_id.clone(),
                    surface: caller.surface_id.clone(),
                    action: caller.action_id.clone(),
                    at_ms: self.inner.clock.unix_milliseconds(),
                },
                moving,
            )
            .await?;
        if moved || &from == to {
            let artifacts = self.move_artifacts(caller, record.id(), to).await;
            artifacts.map_err(|_| ConversationError::Metadata)?;
        }
        Ok(moved)
    }

    pub async fn left_owner(
        &self,
        id: &ConversationId,
        owner: &Owner,
    ) -> Result<bool, ConversationError> {
        let _admission = self.admit().await?;
        Ok(self
            .inner
            .metadata
            .load(id)
            .await?
            .is_none_or(|record| record.deletion().is_some() || record.owner() != owner))
    }

    pub async fn maker_of(
        &self,
        id: &ConversationId,
        surface: &str,
        action: &str,
    ) -> Result<Option<ConversationCaller>, ConversationError> {
        match self.inner.metadata.load(id).await? {
            Some(record) => ConversationCaller::owner_of(&record, surface, action).map(Some),
            None => Ok(None),
        }
    }
}

fn cut_short(error: impl Into<ChannelError>) -> ChannelError {
    match error.into() {
        ChannelError::Storage => ChannelError::Storage,
        _ => ChannelError::Unavailable,
    }
}
