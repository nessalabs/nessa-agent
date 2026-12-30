#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleChangeActor {
    Person,
    Helper,
    Agent,
}

impl RuleChangeActor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Helper => "helper",
            Self::Agent => "agent",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleChangeOp {
    Propose,
    Confirm,
    Reject,
    Edit,
    Retire,
    Decline,
    AskQuestion,
}

impl RuleChangeOp {
    pub const ALL: [Self; 7] = [
        Self::Propose,
        Self::Confirm,
        Self::Reject,
        Self::Edit,
        Self::Retire,
        Self::Decline,
        Self::AskQuestion,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Propose => "propose",
            Self::Confirm => "confirm",
            Self::Reject => "reject",
            Self::Edit => "edit",
            Self::Retire => "retire",
            Self::Decline => "decline",
            Self::AskQuestion => "ask_question",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleChangeFact {
    pub actor: RuleChangeActor,
    pub operation: RuleChangeOp,
}
