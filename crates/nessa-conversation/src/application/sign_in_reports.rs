use nessa_types::agents::AgentId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnSignIn {
    Worked,
    Refused,
}

pub trait AgentSignInReports: Send + Sync {
    fn turn_settled(&self, agent: AgentId, settled_at_ms: u64, outcome: TurnSignIn);
}
