#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationModelId(String);

impl ConversationModelId {
    pub const MAX_BYTES: usize = 256;

    pub fn new(value: impl Into<String>) -> Result<Self, &'static str> {
        let value = value.into();
        if value.is_empty()
            || value.len() > Self::MAX_BYTES
            || value.trim() != value
            || value.chars().any(char::is_control)
        {
            return Err("invalid conversation model id");
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationApprovalMode {
    Ask,
    Auto,
    Full,
}

impl ConversationApprovalMode {
    pub const ALL: &[Self] = &[Self::Ask, Self::Auto, Self::Full];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Auto => "auto",
            Self::Full => "full",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|mode| mode.as_str() == value)
    }
}
