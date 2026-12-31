use std::{collections::HashMap, slice};

use super::sharing::shared_use::SharesSteady;
use super::{load_conversation, to_its_end, ConversationService};
use crate::application::{
    chat_services, AccessAction, AccessAsk, AccessDecision, AccessDenial, CompanionError,
    CompanionKey, CompanionOf, CompanionOwner, ConversationCaller, ConversationError,
    KeptCompanion, LendsEverywhere, PlacedCompanion,
};
use crate::domain::Conversation;
use nessa_auth_ports::{
    application::owner_moves::OwnersSteady,
    domain::{OrganizationId, PrincipalId},
};
use nessa_conversation_core::ConversationId;
use nessa_projection::bound_view;
use nessa_session_view::view::{CompanionUseNumber, ConversationCompanion, ConversationView};
use nessa_types::app_rights::PluginRight;

struct CompanionFacts {
    declared: Vec<bool>,
    holds: HashMap<PrincipalId, Vec<PluginRight>>,
}

pub(in crate::application::service) struct FoundCompanions {
    kept: Vec<KeptCompanion>,
    facts: Result<CompanionFacts, ConversationError>,
}

pub(in crate::application::service) fn with_companions(
    mut view: ConversationView,
    companions: Vec<ConversationCompanion>,
) -> ConversationView {
    if companions.is_empty() {
        return view;
    }
    view.companions = companions;
    bound_view(view)
}

#[must_use = "what is lent stays so only while this is held"]
pub struct LendsSteady {
    _owners: OwnersSteady,
    _shares: Option<SharesSteady>,
}

impl LendsSteady {
    fn of_owners(owners: OwnersSteady) -> Self {
        Self {
            _owners: owners,
            _shares: None,
        }
    }
}

impl ConversationService {
    pub async fn is_gone(&self, id: &ConversationId) -> Result<bool, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id).await?;
        Ok(record.is_none_or(|record| record.deletion().is_some()))
    }

    pub fn beside_chat_changed(&self, id: &ConversationId) {
        self.inner.live_changes.publish(id);
    }

    pub fn companion_views_changed(&self) {
        self.inner.companions.wake(&self.inner.live_changes);
    }

    async fn may_change(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Conversation, ConversationError> {
        caller.actor()?;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, caller)?;
        Ok(record)
    }

    async fn may_change_companion(
        &self,
        action: AccessAction,
        id: &ConversationId,
        caller: &ConversationCaller,
        key: &CompanionKey,
    ) -> Result<Conversation, CompanionError> {
        let record = self.may_change(id, caller).await?;
        let by = (&caller.organization_id, &caller.principal_id);
        if self.may_place(action, &record, by, key)? {
            Ok(record)
        } else {
            Err(CompanionError::NotAllowed)
        }
    }

    fn may_place(
        &self,
        action: AccessAction,
        record: &Conversation,
        (organization, person): (&OrganizationId, &PrincipalId),
        key: &CompanionKey,
    ) -> Result<bool, ConversationError> {
        let mut ask = AccessAsk::person(action, record, organization, person);
        ask.request.companion_of = Some(match &key.owner {
            CompanionOwner::Nessa => CompanionOf::Nessa,
            CompanionOwner::App(app) => CompanionOf::App(app),
        });
        self.is_allowed(&ask)
    }

    fn is_allowed(&self, ask: &AccessAsk<'_>) -> Result<bool, ConversationError> {
        match self.inner.access_policy.evaluate(ask) {
            AccessDecision::Allow { .. } => Ok(true),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Unavailable),
            AccessDecision::Deny(_) => Ok(false),
        }
    }

    fn may_lend(
        &self,
        record: &Conversation,
        kept: &KeptCompanion,
    ) -> Result<bool, ConversationError> {
        let by = (&kept.organization, &kept.set_by);
        match kept.companion.key.owner {
            CompanionOwner::Nessa => {
                let act = AccessAsk::person(AccessAction::Act, record, by.0, by.1);
                Ok(self.is_allowed(&act)?
                    && self.may_place(
                        AccessAction::CompanionSet,
                        record,
                        by,
                        &kept.companion.key,
                    )?)
            }
            CompanionOwner::App(_) => Ok(true),
        }
    }

    async fn companion_facts(
        &self,
        kept: &[KeptCompanion],
    ) -> Result<CompanionFacts, ConversationError> {
        let of_apps: Vec<_> = kept
            .iter()
            .filter_map(|one| match &one.companion.key {
                CompanionKey {
                    owner: CompanionOwner::App(app),
                    view,
                } => Some((app.clone(), view.clone())),
                CompanionKey {
                    owner: CompanionOwner::Nessa,
                    ..
                } => None,
            })
            .collect();
        let mut answers = match self.inner.companions.views() {
            Some(views) if !of_apps.is_empty() => views.declared(&of_apps).await?,
            _ => Vec::new(),
        }
        .into_iter();
        let declared: Vec<bool> = kept
            .iter()
            .map(|one| {
                one.companion.key.owner != CompanionOwner::Nessa && answers.next().unwrap_or(false)
            })
            .collect();
        let mut holds = HashMap::new();
        for (one, _) in kept.iter().zip(&declared).filter(|(_, is)| **is) {
            if !holds.contains_key(&one.set_by) {
                holds.insert(one.set_by.clone(), self.rights_of_app(&one.set_by).await?);
            }
        }
        Ok(CompanionFacts { declared, holds })
    }

    fn standing(
        &self,
        record: &Conversation,
        kept: &[KeptCompanion],
        facts: &CompanionFacts,
    ) -> Result<Vec<bool>, ConversationError> {
        let mut decided: HashMap<(&PrincipalId, &PrincipalId), bool> = HashMap::new();
        let mut standing = Vec::with_capacity(kept.len());
        for (one, declared) in kept.iter().zip(&facts.declared) {
            if one.companion.key.owner == CompanionOwner::Nessa {
                standing.push(one.companion.key.is_nessas_own());
                continue;
            }
            let holds = facts.holds.get(&one.set_by).filter(|_| *declared);
            let Some(holds) = holds else {
                standing.push(false);
                continue;
            };
            let shown = match decided.get(&(&one.set_by, &one.set_for)) {
                Some(shown) => *shown,
                None => {
                    let shown = self.may_show_companion(record, one, holds)?;
                    decided.insert((&one.set_by, &one.set_for), shown);
                    shown
                }
            };
            standing.push(shown);
        }
        Ok(standing)
    }

    fn may_show_companion(
        &self,
        record: &Conversation,
        kept: &KeptCompanion,
        holds: &[PluginRight],
    ) -> Result<bool, ConversationError> {
        let mut ask = AccessAsk::person(
            AccessAction::CompanionShow,
            record,
            record.organization(),
            &kept.set_by,
        );
        ask.request.app_holds = Some(holds);
        ask.request.app_acts_for = Some(&kept.set_for);
        self.is_allowed(&ask)
    }

    pub(in crate::application::service) async fn found_companions(
        &self,
        id: &ConversationId,
    ) -> FoundCompanions {
        let kept = self.inner.companions.kept(id);
        let facts = self.companion_facts(&kept).await;
        FoundCompanions { kept, facts }
    }

    pub(in crate::application::service) fn companions_shown(
        &self,
        record: &Conversation,
        found: FoundCompanions,
    ) -> Vec<ConversationCompanion> {
        let FoundCompanions { kept, facts } = found;
        let standing = facts.and_then(|facts| self.standing(record, &kept, &facts));
        let standing = standing.unwrap_or_else(|error| {
            tracing::warn!(%error, "what stands beside a chat could not be checked");
            kept.iter()
                .map(|one| one.companion.key.is_nessas_own())
                .collect()
        });
        let services = self.inner.chat_services.as_ref();
        let services = services.and_then(|services| services.beside(record.id()));
        let set = kept.into_iter().zip(standing);
        let set = set.filter(|(_, stands)| *stands).map(|(one, _)| one.view());
        let services = services.map(|words| chat_services::companion(words).view());
        set.chain(services).collect()
    }

    pub async fn standing_companions(
        &self,
        id: &ConversationId,
    ) -> Result<Vec<KeptCompanion>, ConversationError> {
        let kept = self.inner.companions.kept(id);
        if kept.is_empty() {
            return Ok(kept);
        }
        let facts = self.companion_facts(&kept).await?;
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), id).await? else {
            return Ok(Vec::new());
        };
        let standing = self.standing(&record, &kept, &facts)?;
        let mut lending = Vec::with_capacity(kept.len());
        for (one, stands) in kept.into_iter().zip(standing) {
            if stands && self.may_lend(&record, &one)? {
                lending.push(one);
            }
        }
        Ok(lending)
    }

    pub async fn companion_lends_steady(
        &self,
        id: &ConversationId,
        read: &KeptCompanion,
    ) -> Result<Option<LendsSteady>, ConversationError> {
        let one = slice::from_ref(read);
        let facts = self.companion_facts(one).await?;
        let steady = self.inner.owner_moves.steady().await;
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), id).await? else {
            return Ok(None);
        };
        let lends = self.standing(&record, one, &facts)? == [true]
            && self.may_lend(&record, read)?
            && self.inner.companions.still_lends(id, read);
        Ok(lends.then_some(LendsSteady::of_owners(steady)))
    }

    pub async fn lend_everywhere(
        &self,
        id: &ConversationId,
    ) -> Result<Vec<LendsEverywhere>, ConversationError> {
        let Some(tools) = self.inner.companions.lent_tools.as_ref() else {
            return Ok(Vec::new());
        };
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), id).await? else {
            return Ok(Vec::new());
        };
        let everywhere = tools.everywhere(record.organization()).await?;
        if everywhere.is_empty() {
            return Ok(everywhere);
        }
        let shared = self.is_shared(&record).await?;
        let mut lending = Vec::with_capacity(everywhere.len());
        for one in everywhere {
            if self.may_lend_everywhere(&record, &one, shared)? {
                lending.push(one);
            }
        }
        Ok(lending)
    }

    pub async fn lends_everywhere_steady(
        &self,
        id: &ConversationId,
        read: &LendsEverywhere,
    ) -> Result<Option<LendsSteady>, ConversationError> {
        let steady = LendsSteady {
            _owners: self.inner.owner_moves.steady().await,
            _shares: Some(self.shares_steady().await),
        };
        let lending = self.lend_everywhere(id).await?;
        Ok(lending.contains(read).then_some(steady))
    }

    async fn is_shared(&self, record: &Conversation) -> Result<bool, ConversationError> {
        if self.shared_with_people(record)? {
            return Ok(true);
        }
        match self.inner.sending.share_grants() {
            Some(grants) => Ok(!grants.grants(record.id()).await?.grants.is_empty()),
            None => Ok(true),
        }
    }

    fn may_lend_everywhere(
        &self,
        record: &Conversation,
        lender: &LendsEverywhere,
        shared: bool,
    ) -> Result<bool, ConversationError> {
        let mut ask = AccessAsk::person(
            AccessAction::AppLend,
            record,
            &lender.organization,
            &lender.principal,
        );
        ask.request.app_acts_for = Some(&lender.acts_for);
        ask.request.shared = Some(shared);
        self.is_allowed(&ask)
    }

    pub fn companion_used(
        &self,
        id: &ConversationId,
        read: &KeptCompanion,
        tool: &str,
        sent: Vec<CompanionUseNumber>,
    ) -> Option<u64> {
        let now = self.inner.clock.unix_milliseconds();
        let number = self.inner.companions.used(id, read, tool, sent, now)?;
        self.inner.live_changes.publish(id);
        Some(number)
    }

    pub fn companion_answered(
        &self,
        id: &ConversationId,
        number: u64,
        answered: Vec<CompanionUseNumber>,
    ) {
        if self.inner.companions.answered(id, number, answered) {
            self.inner.live_changes.publish(id);
        }
    }

    pub async fn set_companion(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        placed: PlacedCompanion,
    ) -> Result<bool, CompanionError> {
        let service = self.clone();
        to_its_end(async move {
            let _admission = service.admit().await.map_err(ConversationError::from)?;
            let companions = &service.inner.companions;
            let _order = companions.in_order().await;
            let set = AccessAction::CompanionSet;
            service
                .may_change_companion(set, &id, &caller, &placed.companion.key)
                .await?;
            let kept = KeptCompanion {
                companion: placed.companion,
                set_for: service.catalogue_person(&caller)?,
                organization: caller.organization_id.clone(),
                set_by: caller.principal_id.clone(),
                signed_in: placed.signed_in,
                last_use: None,
            };
            let facts = service.companion_facts(slice::from_ref(&kept)).await?;
            let others = if companions.has_no_room(&id, &kept.companion.key) {
                companions.kept(&id)
            } else {
                Vec::new()
            };
            let of_others = service.companion_facts(&others).await?;
            let record = service
                .may_change_companion(set, &id, &caller, &kept.companion.key)
                .await?;
            if service.standing(&record, slice::from_ref(&kept), &facts)? != [true] {
                return Err(ConversationError::MethodUnavailable.into());
            }
            let standing = service.standing(&record, &others, &of_others)?;
            for (other, _) in others.iter().zip(standing).filter(|(_, stands)| !stands) {
                companions.remove(&id, &other.companion.key, None);
            }
            let changed = companions
                .set(&id, kept)
                .map_err(|_| ConversationError::PrincipalLimitReached)?;
            if changed {
                service.inner.live_changes.publish(&id);
            }
            Ok(changed)
        })
        .await?
    }

    pub async fn remove_companion(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        key: CompanionKey,
        at: Option<String>,
    ) -> Result<bool, CompanionError> {
        let service = self.clone();
        to_its_end(async move {
            let _admission = service.admit().await.map_err(ConversationError::from)?;
            let companions = &service.inner.companions;
            let _order = companions.in_order().await;
            let remove = AccessAction::CompanionRemove;
            service
                .may_change_companion(remove, &id, &caller, &key)
                .await?;
            let removed = companions.remove(&id, &key, at.as_deref());
            if removed {
                service.inner.live_changes.publish(&id);
            }
            Ok(removed)
        })
        .await?
    }

    #[cfg(test)]
    pub(crate) fn no_companions(&self) -> bool {
        self.inner.companions.is_empty()
    }
}
