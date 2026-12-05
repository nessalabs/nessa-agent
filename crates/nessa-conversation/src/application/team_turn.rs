use nessa_agent_launch::protocol::{OriginKind, Payer, TurnAccounts};
use nessa_auth::domain::{GroupId, OrganizationId, PrincipalId};
use nessa_deployment::application::Revision;
use nessa_protocol::agents::AgentId;
use nessa_protocol::conversation::domain::ConversationModelId;
use nessa_sdk::domain::agent_execution::executions::HostTurnFacts;
use serde::{Deserialize, Serialize};

use crate::domain::ProfileId;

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

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Encoded {
    v: u8,
    owning_team: String,
    payer: Payer,
    accounts: TurnAccounts,
    initiator: String,
    origin_kind: OriginKind,
    profile: String,
    profile_revision: u64,
    agent: String,
    model: String,
}

const VERSION: u8 = 1;

impl TeamTurnFacts {
    pub fn encode(&self) -> Result<HostTurnFacts, FactsError> {
        check_accounts(&self.payer, &self.accounts)?;
        let encoded = Encoded {
            v: VERSION,
            owning_team: self.owning_team.as_str().to_owned(),
            payer: self.payer.clone(),
            accounts: self.accounts.clone(),
            initiator: self.initiator.as_str().to_owned(),
            origin_kind: self.origin_kind,
            profile: self.profile.as_str().to_owned(),
            profile_revision: self.profile_revision.get(),
            agent: self.agent.name().to_owned(),
            model: self.model.as_str().to_owned(),
        };
        let bytes = serde_json::to_vec(&encoded).map_err(|_| FactsError::Unreadable)?;
        HostTurnFacts::new(bytes).ok_or(FactsError::TooLarge)
    }

    pub fn decode(facts: &HostTurnFacts) -> Result<Self, FactsError> {
        let encoded: Encoded =
            serde_json::from_slice(facts.as_bytes()).map_err(|_| FactsError::Unreadable)?;
        if encoded.v != VERSION {
            return Err(FactsError::Unreadable);
        }
        check_accounts(&encoded.payer, &encoded.accounts)?;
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
        })
    }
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
