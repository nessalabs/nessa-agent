use nessa_session_view::view::CompanionLends;
use nessa_types::app_rights::AppRightAccess;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LentToolFacts<'a> {
    pub name: &'a str,
    pub access: Option<AppRightAccess>,
    pub view_lends: CompanionLends,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LentToolDecision {
    Allow,
    Deny,
}

pub trait LentToolPolicyEvaluator: Send + Sync {
    fn decide(&self, facts: &LentToolFacts<'_>) -> LentToolDecision;
}
