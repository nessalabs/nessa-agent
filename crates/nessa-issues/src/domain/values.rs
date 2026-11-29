//! The plain values an issue is made of. Each one can only hold what is
//! valid, so the store and the methods never check them again.
use std::fmt;

/// Why a value was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueError {
    Empty,
    TooLong,
    Malformed,
}

/// Up to `max` bytes of trimmed text, never empty.
fn bounded(value: &str, max: usize) -> Result<String, ValueError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(ValueError::Empty);
    }
    if value.len() > max {
        return Err(ValueError::TooLong);
    }
    if value
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(ValueError::Malformed);
    }
    Ok(value.to_owned())
}

macro_rules! text_value {
    ($name:ident, $max:expr, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub struct $name(String);

        impl $name {
            pub const MAX_BYTES: usize = $max;

            pub fn new(value: &str) -> Result<Self, ValueError> {
                bounded(value, $max).map(Self)
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

text_value!(Title, 256, "What the issue is called: one line, trimmed.");
text_value!(Label, 64, "One label on an issue.");
text_value!(CommentBody, 16 * 1024, "What a comment says, in Markdown.");

/// What should be true when the issue is done, in Markdown. May be empty.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Description(String);

impl Description {
    pub const MAX_BYTES: usize = 16 * 1024;

    /// Trimmed, at most [`Self::MAX_BYTES`], and with no control
    /// character but a newline or a tab: JSON writes any other as six
    /// bytes, which would break the frame budget a page is cut to.
    pub fn new(value: &str) -> Result<Self, ValueError> {
        let value = value.trim();
        if value.len() > Self::MAX_BYTES {
            return Err(ValueError::TooLong);
        }
        if value
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
        {
            return Err(ValueError::Malformed);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Where an issue stands. The moves between them are [`crate::domain::Issue`]'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    Backlog,
    Todo,
    Working,
    Review,
    Done,
    Canceled,
}

impl Status {
    pub fn is_closed(self) -> bool {
        matches!(self, Self::Done | Self::Canceled)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Backlog => "backlog",
            Self::Todo => "todo",
            Self::Working => "working",
            Self::Review => "review",
            Self::Done => "done",
            Self::Canceled => "canceled",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "backlog" => Self::Backlog,
            "todo" => Self::Todo,
            "working" => Self::Working,
            "review" => Self::Review,
            "done" => Self::Done,
            "canceled" => Self::Canceled,
            _ => return None,
        })
    }
}

/// How soon an issue matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Priority {
    #[default]
    None,
    Urgent,
    High,
    Medium,
    Low,
}

impl Priority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Urgent => "urgent",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "none" => Self::None,
            "urgent" => Self::Urgent,
            "high" => Self::High,
            "medium" => Self::Medium,
            "low" => Self::Low,
            _ => return None,
        })
    }
}

/// What a comment is for, so the timeline can show a plan apart from a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Intent {
    #[default]
    Note,
    Plan,
    Update,
    Question,
    Review,
    Done,
}

impl Intent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Plan => "plan",
            Self::Update => "update",
            Self::Question => "question",
            Self::Review => "review",
            Self::Done => "done",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "note" => Self::Note,
            "plan" => Self::Plan,
            "update" => Self::Update,
            "question" => Self::Question,
            "review" => Self::Review,
            "done" => Self::Done,
            _ => return None,
        })
    }
}

/// An issue's labels: at most [`Labels::MAX`], each once, in the order given.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Labels(Vec<Label>);

impl Labels {
    pub const MAX: usize = 16;

    pub fn new(labels: Vec<Label>) -> Result<Self, ValueError> {
        if labels.len() > Self::MAX {
            return Err(ValueError::TooLong);
        }
        let mut kept: Vec<Label> = Vec::with_capacity(labels.len());
        for label in labels {
            if !kept.contains(&label) {
                kept.push(label);
            }
        }
        Ok(Self(kept))
    }

    pub fn as_slice(&self) -> &[Label] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_trimmed_bounded_and_never_empty() {
        assert_eq!(Title::new("  Fix it  ").unwrap().as_str(), "Fix it");
        assert_eq!(Title::new("   "), Err(ValueError::Empty));
        assert_eq!(Title::new(&"a".repeat(257)), Err(ValueError::TooLong));
        assert_eq!(Title::new("a\u{7}b"), Err(ValueError::Malformed));
        assert_eq!(Description::new("").unwrap().as_str(), "");
        // JSON writes a control character as six bytes: refused, as in a
        // title, except the newline and tab Markdown needs.
        assert_eq!(Description::new("a\u{1}b"), Err(ValueError::Malformed));
        assert!(Description::new("a\n\tb").is_ok());
    }

    #[test]
    fn every_status_priority_and_intent_reads_back_from_its_name() {
        for status in [
            Status::Backlog,
            Status::Todo,
            Status::Working,
            Status::Review,
            Status::Done,
            Status::Canceled,
        ] {
            assert_eq!(Status::parse(status.as_str()), Some(status));
        }
        for priority in [
            Priority::None,
            Priority::Urgent,
            Priority::High,
            Priority::Medium,
            Priority::Low,
        ] {
            assert_eq!(Priority::parse(priority.as_str()), Some(priority));
        }
        for intent in [
            Intent::Note,
            Intent::Plan,
            Intent::Update,
            Intent::Question,
            Intent::Review,
            Intent::Done,
        ] {
            assert_eq!(Intent::parse(intent.as_str()), Some(intent));
        }
    }

    #[test]
    fn labels_keep_each_once_and_refuse_too_many() {
        let a = Label::new("a").unwrap();
        let labels = Labels::new(vec![a.clone(), a.clone()]).unwrap();
        assert_eq!(labels.as_slice(), &[a]);
        let many = (0..17)
            .map(|n| Label::new(&n.to_string()).unwrap())
            .collect();
        assert_eq!(Labels::new(many), Err(ValueError::TooLong));
    }
}
