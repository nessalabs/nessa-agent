pub mod access;
pub mod capture;
pub mod capture_rules;
pub mod overview;
pub mod revert_watch;
pub mod rules_steers;
pub mod send;
pub mod tools;

pub use nessa_projection::scorecard::{
    ScorecardChanges, ScorecardExternalWait, ScorecardLongestWait, ScorecardMore,
    ScorecardOverview, ScorecardPart, ScorecardRule, ScorecardRuleState, ScorecardRuleUse,
    ScorecardRulesSummary, ScorecardSpot, ScorecardStanding, ScorecardSteer, ScorecardSteerAsk,
    ScorecardSteerOrigin, ScorecardSteerPlace, ScorecardSteerSend, ScorecardTestsStand,
    ScorecardTestsState, ScorecardTimeSpent, ScorecardToolAsk, ScorecardToolFailure,
    ScorecardToolGroup, ScorecardToolGroupKind, ScorecardToolNotRunBy, ScorecardToolRun,
    ScorecardToolRunEnd, ScorecardToolSection, ScorecardToolSectionId, ScorecardToolShow,
    SteerOriginKind,
};

use super::{ConversationCaller, ConversationError, ConversationService};
use crate::application::ConversationFuture;
use nessa_auth_ports::domain::OrganizationId;
use nessa_conversation_core::{
    scorecard::{ScorecardPolicyEvaluator, ScorecardStore},
    ConversationId,
};
use std::sync::Arc;

pub trait SessionCostReader: Send + Sync {
    fn conversation_cost_micros<'a>(
        &'a self,
        organization_id: &'a OrganizationId,
        conversation_id: &'a ConversationId,
    ) -> ConversationFuture<'a, Option<u64>>;
}

#[derive(Default)]
pub(super) struct ScorecardState {
    pub(super) store: Option<Arc<dyn ScorecardStore>>,
    pub(super) policy: Option<Arc<dyn ScorecardPolicyEvaluator>>,
    pub(super) cost_reader: Option<Arc<dyn SessionCostReader>>,
    revert_watch: revert_watch::RevertWatch,
}

impl ScorecardState {
    pub(super) fn new(
        store: Option<Arc<dyn ScorecardStore>>,
        policy: Option<Arc<dyn ScorecardPolicyEvaluator>>,
        cost_reader: Option<Arc<dyn SessionCostReader>>,
    ) -> Self {
        Self {
            store,
            policy,
            cost_reader,
            revert_watch: revert_watch::RevertWatch::default(),
        }
    }
}

impl ConversationService {
    pub(in crate::application::service) fn scorecard_store(
        &self,
    ) -> Option<&Arc<dyn ScorecardStore>> {
        self.inner.scorecard.store.as_ref()
    }

    pub(in crate::application::service) fn scorecard_policy(
        &self,
    ) -> Option<&Arc<dyn ScorecardPolicyEvaluator>> {
        self.inner.scorecard.policy.as_ref()
    }

    pub(in crate::application::service) async fn conversation_title_or_default(
        &self,
        id: &ConversationId,
    ) -> String {
        match self.inner.summaries.load(id).await {
            Ok(Some(summary)) => summary
                .title()
                .map_or_else(|| "Untitled chat".to_owned(), |t| t.as_str().to_owned()),
            _ => "Untitled chat".to_owned(),
        }
    }

    pub(in crate::application::service) fn owner_subject_parts(
        owner: &nessa_auth_ports::domain::Owner,
    ) -> (&'static str, String) {
        match owner.subject() {
            nessa_auth_ports::domain::OwnerRef::Person(p) => ("person", p.as_str().to_owned()),
            nessa_auth_ports::domain::OwnerRef::Group(g) => ("group", g.as_str().to_owned()),
        }
    }
}
