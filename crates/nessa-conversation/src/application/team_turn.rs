use nessa_agent_domain::agent_execution::executions::HostTurnFacts;
use nessa_agent_launch::protocol::{
    OriginKind, Payer, TurnAccounts, TurnFactsRecord, TurnPrices, TURN_FACTS_VERSION,
};
use nessa_auth_ports::{domain::GroupId, domain::OrganizationId, domain::PrincipalId};
use nessa_deployment_core::Revision;
use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::AgentId;

use crate::application::agent_profiles::AgentProfile;
use crate::application::model_accounts::{payer, ModelAccounts, PayerMissing};
use crate::domain::ProfileId;
use nessa_agent_launch::spec::{EgressProvider, LaunchAgent};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TeamTurnFacts {
    pub owning_team: GroupId,
    pub payer: Payer,
    pub accounts: TurnAccounts,
    pub initiator: PrincipalId,
    pub origin_kind: OriginKind,
    pub profile: ProfileId,
    pub profile_revision: Revision,
    pub agent: AgentId,
    pub model: ConversationModelId,
    pub prices: TurnPrices,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StampRefusal {
    ModelUnpriced,
    Unwritten,
}

#[async_trait::async_trait]
pub trait TurnPriceStamp: Send + Sync {
    async fn stamp(
        &self,
        provider: EgressProvider,
        model: &ConversationModelId,
    ) -> Result<TurnPrices, StampRefusal>;
}

impl From<StampRefusal> for crate::application::ConversationError {
    fn from(refused: StampRefusal) -> Self {
        match refused {
            StampRefusal::ModelUnpriced => Self::ModelUnavailable,
            StampRefusal::Unwritten => Self::Unavailable,
        }
    }
}

impl From<StartRefusal> for crate::application::ConversationError {
    fn from(refused: StartRefusal) -> Self {
        match refused {
            StartRefusal::AgentUnsupported => Self::AgentUnsupported,
            StartRefusal::ModelAccountMissing => Self::ModelAccountMissing,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TeamTurnStart {
    pub profile: AgentProfile,
    pub revision: Revision,
    pub owner: GroupId,
    pub root: GroupId,
}

#[derive(Clone, Copy, Debug)]
pub struct TurnBy<'a> {
    pub organization: &'a OrganizationId,
    pub initiator: &'a PrincipalId,
    pub origin_kind: OriginKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StartRefusal {
    AgentUnsupported,
    ModelAccountMissing,
}

pub fn payer_for(
    owner: &GroupId,
    root: &GroupId,
    agent: AgentId,
    accounts: &ModelAccounts,
) -> Result<(EgressProvider, Payer), StartRefusal> {
    let provider = LaunchAgent::named(agent.name())
        .ok_or(StartRefusal::AgentUnsupported)?
        .provider();
    let payer = payer(accounts, owner, root, provider)
        .map_err(|PayerMissing| StartRefusal::ModelAccountMissing)?;
    Ok((provider, payer))
}

impl TeamTurnStart {
    pub fn runs(&self, agent: Option<AgentId>, model: &ConversationModelId) -> bool {
        agent == Some(self.profile.agent) && model == &self.profile.model
    }

    pub fn paid(
        &self,
        agent: AgentId,
        accounts: &ModelAccounts,
    ) -> Result<EgressProvider, StartRefusal> {
        payer_for(&self.owner, &self.root, agent, accounts).map(|(provider, _)| provider)
    }

    pub fn facts(
        &self,
        agent: AgentId,
        model: &ConversationModelId,
        accounts: &ModelAccounts,
        by: TurnBy<'_>,
        prices: TurnPrices,
    ) -> Result<TeamTurnFacts, StartRefusal> {
        let TurnBy {
            organization,
            initiator,
            origin_kind,
        } = by;
        let (_, payer) = payer_for(&self.owner, &self.root, agent, accounts)?;
        Ok(TeamTurnFacts {
            owning_team: self.owner.clone(),
            payer,
            accounts: TurnAccounts {
                organization: organization.as_str().to_owned(),
                team: (self.owner != self.root).then(|| self.owner.as_str().to_owned()),
                person: initiator.as_str().to_owned(),
            },
            initiator: initiator.clone(),
            origin_kind,
            profile: self.profile.id.clone(),
            profile_revision: self.revision,
            agent,
            model: model.clone(),
            prices,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FactsError {
    Unreadable,
    TooLarge,
    Invalid(&'static str),
}

impl std::fmt::Display for FactsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable => formatter.write_str("team turn facts are unreadable"),
            Self::TooLarge => formatter.write_str("team turn facts do not fit a turn record"),
            Self::Invalid(field) => write!(formatter, "team turn facts carry an invalid {field}"),
        }
    }
}

impl std::error::Error for FactsError {}

impl TeamTurnFacts {
    pub fn encode(&self) -> Result<HostTurnFacts, FactsError> {
        check_accounts(&self.payer, &self.accounts)?;
        check_prices(&self.prices)?;
        let encoded = TurnFactsRecord {
            v: TURN_FACTS_VERSION,
            owning_team: self.owning_team.as_str().to_owned(),
            payer: self.payer.clone(),
            accounts: self.accounts.clone(),
            initiator: self.initiator.as_str().to_owned(),
            origin_kind: self.origin_kind,
            profile: self.profile.as_str().to_owned(),
            profile_revision: self.profile_revision.get(),
            agent: self.agent.name().to_owned(),
            model: self.model.as_str().to_owned(),
            prices: self.prices.clone(),
        };
        let bytes = encoded.encode().ok_or(FactsError::Unreadable)?;
        HostTurnFacts::new(bytes).ok_or(FactsError::TooLarge)
    }

    pub fn decode(facts: &HostTurnFacts) -> Result<Self, FactsError> {
        let encoded = TurnFactsRecord::decode(facts.as_bytes()).ok_or(FactsError::Unreadable)?;
        check_accounts(&encoded.payer, &encoded.accounts)?;
        check_prices(&encoded.prices)?;
        Ok(Self {
            owning_team: GroupId::new(encoded.owning_team)
                .map_err(|_| FactsError::Invalid("owning team"))?,
            payer: encoded.payer,
            accounts: encoded.accounts,
            initiator: PrincipalId::new(encoded.initiator)
                .map_err(|_| FactsError::Invalid("initiator"))?,
            origin_kind: encoded.origin_kind,
            profile: ProfileId::new(encoded.profile).ok_or(FactsError::Invalid("profile id"))?,
            profile_revision: Revision::new(encoded.profile_revision),
            agent: AgentId::parse(&encoded.agent).ok_or(FactsError::Invalid("agent"))?,
            model: ConversationModelId::new(encoded.model)
                .map_err(|_| FactsError::Invalid("model"))?,
            prices: encoded.prices,
        })
    }
}

fn check_prices(prices: &TurnPrices) -> Result<(), FactsError> {
    prices
        .well_formed()
        .then_some(())
        .ok_or(FactsError::Invalid("price digest"))
}

fn check_accounts(payer: &Payer, accounts: &TurnAccounts) -> Result<(), FactsError> {
    GroupId::new(payer.group.as_str()).map_err(|_| FactsError::Invalid("payer group"))?;
    OrganizationId::new(accounts.organization.as_str())
        .map_err(|_| FactsError::Invalid("organization account"))?;
    if let Some(team) = &accounts.team {
        GroupId::new(team.as_str()).map_err(|_| FactsError::Invalid("team account"))?;
    }
    PrincipalId::new(accounts.person.as_str())
        .map_err(|_| FactsError::Invalid("person account"))?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/conversation/team_turn.rs"]
mod tests;
