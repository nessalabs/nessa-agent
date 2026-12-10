use std::fmt;

pub struct ArtifactCommentLimits;

impl ArtifactCommentLimits {
    pub const MAX_THREADS: usize = 500;
    pub const MAX_REPLIES: usize = 50;
    pub const MAX_TEXT_BYTES: usize = 4096;
    pub const MAX_QUOTE_BYTES: usize = 2048;
    pub const MAX_CONTEXT_CHARS: usize = 32;
    pub const WRITES_PER_WINDOW: usize = 20;
    pub const WINDOW_MS: u64 = 60_000;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentValueError {
    Id,
    Text,
    Quote,
    Context,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommentId([u8; 16]);

impl CommentId {
    pub const TEXT_BYTES: usize = 32;

    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    pub fn parse(value: &str) -> Result<Self, CommentValueError> {
        if value.len() != Self::TEXT_BYTES
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(CommentValueError::Id);
        }
        let mut bytes = [0; 16];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16)
                .map_err(|_| CommentValueError::Id)?;
        }
        Ok(Self(bytes))
    }
}

impl fmt::Display for CommentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentText(String);

impl CommentText {
    pub fn new(value: impl Into<String>) -> Result<Self, CommentValueError> {
        let value = value.into();
        if value.trim().is_empty() || value.len() > ArtifactCommentLimits::MAX_TEXT_BYTES {
            return Err(CommentValueError::Text);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentAnchor {
    quote: String,
    prefix: String,
    suffix: String,
}

impl CommentAnchor {
    pub fn new(
        quote: impl Into<String>,
        prefix: impl Into<String>,
        suffix: impl Into<String>,
    ) -> Result<Self, CommentValueError> {
        let (quote, prefix, suffix) = (quote.into(), prefix.into(), suffix.into());
        if quote.is_empty() || quote.len() > ArtifactCommentLimits::MAX_QUOTE_BYTES {
            return Err(CommentValueError::Quote);
        }
        let context = |text: &str| text.chars().count() <= ArtifactCommentLimits::MAX_CONTEXT_CHARS;
        if !context(&prefix) || !context(&suffix) {
            return Err(CommentValueError::Context);
        }
        Ok(Self {
            quote,
            prefix,
            suffix,
        })
    }

    pub fn quote(&self) -> &str {
        &self.quote
    }

    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    pub fn suffix(&self) -> &str {
        &self.suffix
    }

    pub fn taken_from(&self, version: &[u8]) -> bool {
        let whole = [
            self.prefix.as_bytes(),
            self.quote.as_bytes(),
            self.suffix.as_bytes(),
        ]
        .concat();
        contains(version, &whole)
    }

    pub fn found_in(&self, version: &[u8]) -> bool {
        contains(version, self.quote.as_bytes())
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.len() <= haystack.len()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentAuthorKind {
    Person,
    Agent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentAuthor {
    pub kind: CommentAuthorKind,
    pub person: String,
    pub surface: String,
    pub execution: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentReply {
    pub id: CommentId,
    pub author: CommentAuthor,
    pub text: CommentText,
    pub created_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentThread {
    pub id: CommentId,
    pub version: u32,
    pub anchor: Option<CommentAnchor>,
    pub author: CommentAuthor,
    pub text: CommentText,
    pub created_at_ms: u64,
    pub replies: Vec<CommentReply>,
    pub resolved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommentChange {
    Thread {
        id: CommentId,
        version: u32,
        anchor: Option<CommentAnchor>,
        text: CommentText,
    },
    Reply {
        thread: CommentId,
        id: CommentId,
        text: CommentText,
    },
    Resolve {
        thread: CommentId,
        resolved: bool,
    },
}

impl CommentChange {
    pub fn thread(&self) -> CommentId {
        match self {
            Self::Thread { id, .. } => *id,
            Self::Reply { thread, .. } | Self::Resolve { thread, .. } => *thread,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentRefusal {
    ThreadsFull,
    RepliesFull,
    RateLimited,
    ThreadGone,
}

pub fn admit_change(
    change: &CommentChange,
    threads: usize,
    replies: Option<usize>,
    recent_writes: usize,
) -> Result<(), CommentRefusal> {
    if recent_writes >= ArtifactCommentLimits::WRITES_PER_WINDOW {
        return Err(CommentRefusal::RateLimited);
    }
    match change {
        CommentChange::Thread { .. } if threads >= ArtifactCommentLimits::MAX_THREADS => {
            Err(CommentRefusal::ThreadsFull)
        }
        CommentChange::Thread { .. } => Ok(()),
        CommentChange::Reply { .. } => match replies {
            None => Err(CommentRefusal::ThreadGone),
            Some(count) if count >= ArtifactCommentLimits::MAX_REPLIES => {
                Err(CommentRefusal::RepliesFull)
            }
            Some(_) => Ok(()),
        },
        CommentChange::Resolve { .. } => replies.map(|_| ()).ok_or(CommentRefusal::ThreadGone),
    }
}

pub fn artifact_change(newest_version: u32, comment_changes: u64) -> u64 {
    u64::from(newest_version).saturating_add(comment_changes)
}
