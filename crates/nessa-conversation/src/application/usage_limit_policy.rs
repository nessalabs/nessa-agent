use nessa_auth_ports::application::ports::AccessError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageLimitPreferenceGrant {
    pub action: String,
    pub resource_id: String,
    pub organization_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageLimitPreferenceFacts {
    pub principal_id: String,
    pub organization_id: String,
    pub role: String,
    pub active: bool,
    pub grants: Vec<UsageLimitPreferenceGrant>,
    pub gateway_id: String,
    pub gateway_organization: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsageLimitPreferenceDecision {
    Allow { policies: Vec<String> },
    Deny { policies: Vec<String> },
}

pub trait UsageLimitPreferencePolicyEvaluator: Send + Sync {
    fn evaluate(
        &self,
        facts: &UsageLimitPreferenceFacts,
    ) -> Result<UsageLimitPreferenceDecision, AccessError>;
}
