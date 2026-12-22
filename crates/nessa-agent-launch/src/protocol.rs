use serde::{Deserialize, Serialize};

use crate::spec::EgressProvider;

pub const TOKEN_PREFIX: &str = "nt1";
pub const SIGNING_DOMAIN: &[u8] = b"nessa-turn-token/v1";
pub const TOKEN_SOCKET: &str = "/run/nessa/turn-token.sock";
pub const GIT_CREDENTIAL_SOCKET: &str = "/run/nessa/git-credential.sock";
macro_rules! runner_model_port {
    () => {
        7480
    };
}
macro_rules! runner_proxy_port {
    () => {
        7481
    };
}
pub const RUNNER_MODEL_PORT: u16 = runner_model_port!();
pub const RUNNER_PROXY_PORT: u16 = runner_proxy_port!();
pub const RUNNER_MODEL_BASE_URL: &str = concat!("http://127.0.0.1:", runner_model_port!());
pub const RUNNER_EGRESS_PROXY: &str = concat!("http://127.0.0.1:", runner_proxy_port!());
pub const HELPER_VERSION: u8 = 1;
pub const RUNNER_NO_PROXY: &str = "127.0.0.1,localhost";

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PayerKind {
    Team,
    Organization,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Payer {
    pub kind: PayerKind,
    pub group: String,
    pub fallback: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TurnAccounts {
    pub organization: String,
    pub team: Option<String>,
    pub person: String,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OriginKind {
    Person,
    Grant,
    Agent,
    Resumed,
    Continued,
    Event,
    AutoPick,
    DecisionHelper,
    App,
    Internal,
}

pub const TURN_FACTS_VERSION: u8 = 1;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TurnPrices {
    pub digest: String,
}

impl TurnPrices {
    pub fn well_formed(&self) -> bool {
        self.digest.len() == 64
            && self
                .digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TurnFactsRecord {
    pub v: u8,
    pub owning_team: String,
    pub payer: Payer,
    pub accounts: TurnAccounts,
    pub initiator: String,
    pub origin_kind: OriginKind,
    pub profile: String,
    pub profile_revision: u64,
    pub agent: String,
    pub model: String,
    pub prices: TurnPrices,
}

impl TurnFactsRecord {
    pub fn encode(&self) -> Option<Vec<u8>> {
        serde_json::to_vec(self).ok()
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(bytes)
            .ok()
            .filter(|record| record.v == TURN_FACTS_VERSION)
    }
}

pub const TURN_OUTCOME_VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BudgetScopeKind {
    Organization,
    Team,
    Person,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BudgetPeriodKind {
    Day,
    Month,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetExhaustedOutcome {
    pub scope: BudgetScopeKind,
    pub period: BudgetPeriodKind,
    pub period_end_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TurnOutcomeRecord {
    pub v: u8,
    pub budget_exhausted: BudgetExhaustedOutcome,
}

impl TurnOutcomeRecord {
    pub fn budget_exhausted(outcome: BudgetExhaustedOutcome) -> Self {
        Self {
            v: TURN_OUTCOME_VERSION,
            budget_exhausted: outcome,
        }
    }

    pub fn encode(&self) -> Option<Vec<u8>> {
        serde_json::to_vec(self).ok()
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(bytes)
            .ok()
            .filter(|record| record.v == TURN_OUTCOME_VERSION)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TurnTokenClaims {
    pub deployment: String,
    pub org: String,
    pub conversation: String,
    pub turn: String,
    pub store_incarnation: String,
    pub run_epoch: u64,
    pub initiator: String,
    pub origin_kind: OriginKind,
    pub owning_group: String,
    pub payer: Payer,
    pub accounts: TurnAccounts,
    pub provider: EgressProvider,
    pub workload: String,
    pub prices: TurnPrices,
    pub exp: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenRefusal {
    Malformed,
    BadSignature,
    Expired,
    ForeignDeployment,
    WorkloadMismatch,
    IncarnationMismatch,
    StaleEpoch,
    Revoked,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HelperRequest {
    pub v: u8,
    pub provider: EgressProvider,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HelperRefusal {
    NotThisTurn,
    NoLiveTurn,
    LeaderUnreachable,
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum HelperAnswer {
    #[serde(rename_all = "camelCase")]
    Token {
        v: u8,
        token: String,
        expires_at_ms: u64,
    },
    Refused {
        v: u8,
        refused: HelperRefusal,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MintRequest {
    pub request: String,
    pub conversation_id: String,
    pub execution_id: String,
    pub run_epoch: u64,
    pub epoch: u64,
    pub store_incarnation: String,
    pub provider: EgressProvider,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MintRefusal {
    RunNotLive,
    EpochMismatch,
    IncarnationMismatch,
    ModelAccountMissing,
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum MintAnswer {
    #[serde(rename = "turnToken.issued", rename_all = "camelCase")]
    Issued {
        request: String,
        token: String,
        expires_at_ms: u64,
    },
    #[serde(rename = "turnToken.refused")]
    Refused {
        request: String,
        reason: MintRefusal,
    },
}

const HIDDEN: &str = "<secret>";

impl std::fmt::Debug for HelperAnswer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Token {
                v, expires_at_ms, ..
            } => formatter
                .debug_struct("Token")
                .field("v", v)
                .field("token", &HIDDEN)
                .field("expires_at_ms", expires_at_ms)
                .finish(),
            Self::Refused { v, refused } => formatter
                .debug_struct("Refused")
                .field("v", v)
                .field("refused", refused)
                .finish(),
        }
    }
}

impl std::fmt::Debug for MintAnswer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Issued {
                request,
                expires_at_ms,
                ..
            } => formatter
                .debug_struct("Issued")
                .field("request", request)
                .field("token", &HIDDEN)
                .field("expires_at_ms", expires_at_ms)
                .finish(),
            Self::Refused { request, reason } => formatter
                .debug_struct("Refused")
                .field("request", request)
                .field("reason", reason)
                .finish(),
        }
    }
}
