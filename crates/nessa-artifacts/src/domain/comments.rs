use nessa_agent_domain::agent_execution::prompts::ArtifactId;
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_types::app_identity::ExtensionAppId;
use sha2::{Digest, Sha256};
use std::fmt;

pub struct ArtifactCommentLimits;

pub const ANCHORABLE_MEDIA_TYPE: &str = "text/markdown";

impl ArtifactCommentLimits {
    pub const MAX_THREADS: usize = 500;
    pub const MAX_REPLIES: usize = 50;
    pub const MAX_TEXT_BYTES: usize = 4096;
    pub const MAX_QUOTE_BYTES: usize = 2048;
    pub const MAX_CONTEXT_CHARS: usize = 32;
    pub const WRITES_PER_WINDOW: usize = 20;
    pub const WINDOW_MS: u64 = 60_000;
    pub const PAGE_BYTES: usize = 48 * 1024;
    pub const PAST_NEWEST: u64 = i64::MAX as u64;
    pub const PAGE_THREADS: usize = 32;
    pub const PAGE_REPLIES: usize = 16;
    pub const THREAD_FRAME_BYTES: usize = 640;
    pub const REPLY_FRAME_BYTES: usize = 384;
    pub const AUTHOR_NAME_BYTES: usize = nessa_auth_ports::domain::MAX_PERSON_NAME_CHARS * 6;
    pub const MAX_ANCHORED_VERSION_BYTES: u64 = 4 * 1024 * 1024;
    pub const MAX_RELPOS_BYTES: usize = 256;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommentValueError {
    Id,
    Text,
    Quote,
    Context,
    RelativePosition,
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

    pub fn as_artifact_id(self) -> ArtifactId {
        ArtifactId::from_bytes(self.0)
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
        if value.chars().all(|character| {
            (character.is_whitespace() && character != '\u{85}') || character == '\u{feff}'
        }) || value.len() > ArtifactCommentLimits::MAX_TEXT_BYTES
            || value.contains('\0')
        {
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
    start_relpos: Option<Vec<u8>>,
    end_relpos: Option<Vec<u8>>,
}

impl CommentAnchor {
    pub fn new(
        quote: impl Into<String>,
        prefix: impl Into<String>,
        suffix: impl Into<String>,
    ) -> Result<Self, CommentValueError> {
        let (quote, prefix, suffix) = (quote.into(), prefix.into(), suffix.into());
        if quote.is_empty()
            || quote.len() > ArtifactCommentLimits::MAX_QUOTE_BYTES
            || quote.contains('\0')
        {
            return Err(CommentValueError::Quote);
        }
        let context = |text: &str| {
            text.chars().count() <= ArtifactCommentLimits::MAX_CONTEXT_CHARS && !text.contains('\0')
        };
        if !context(&prefix) || !context(&suffix) {
            return Err(CommentValueError::Context);
        }
        Ok(Self {
            quote,
            prefix,
            suffix,
            start_relpos: None,
            end_relpos: None,
        })
    }

    pub fn with_relative_positions(
        mut self,
        start: Vec<u8>,
        end: Vec<u8>,
    ) -> Result<Self, CommentValueError> {
        let valid = |bytes: &[u8]| {
            !bytes.is_empty() && bytes.len() <= ArtifactCommentLimits::MAX_RELPOS_BYTES
        };
        if !valid(&start) || !valid(&end) {
            return Err(CommentValueError::RelativePosition);
        }
        self.start_relpos = Some(start);
        self.end_relpos = Some(end);
        Ok(self)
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

    pub fn relative_positions(&self) -> Option<(&[u8], &[u8])> {
        Some((self.start_relpos.as_deref()?, self.end_relpos.as_deref()?))
    }

    pub fn start_relpos(&self) -> Option<&[u8]> {
        self.start_relpos.as_deref()
    }

    pub fn end_relpos(&self) -> Option<&[u8]> {
        self.end_relpos.as_deref()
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
    memchr::memmem::find(haystack, needle).is_some()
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

const APP_SURFACE_PREFIX: &str = "app:";

impl CommentAuthor {
    pub fn app_surface(app: &ExtensionAppId) -> String {
        format!("{APP_SURFACE_PREFIX}{}", app.as_str())
    }

    pub fn app(&self) -> Option<ExtensionAppId> {
        Self::app_on(&self.surface)
    }

    pub fn app_on(surface: &str) -> Option<ExtensionAppId> {
        surface
            .strip_prefix(APP_SURFACE_PREFIX)
            .and_then(|app| ExtensionAppId::new(app).ok())
    }

    pub fn budget(&self) -> String {
        match self.app() {
            Some(app) => format!("{APP_SURFACE_PREFIX}{}:{}", app.as_str(), self.person),
            None => self.person.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentReply {
    pub id: CommentId,
    pub position: u64,
    pub author: CommentAuthor,
    pub text: CommentText,
    pub created_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentThread {
    pub id: CommentId,
    pub position: u64,
    pub version: u32,
    pub anchor: Option<CommentAnchor>,
    pub author: CommentAuthor,
    pub text: CommentText,
    pub created_at_ms: u64,
    pub replies: Vec<CommentReply>,
    pub reply_count: usize,
    pub resolved: bool,
}

impl CommentThread {
    pub fn earlier(&self) -> Option<u64> {
        (self.replies.len() < self.reply_count).then(|| {
            self.replies
                .first()
                .map_or(ArtifactCommentLimits::PAST_NEWEST, |reply| reply.position)
        })
    }

    fn head_bytes(&self) -> usize {
        let anchor = self.anchor.as_ref().map_or(0, |anchor| {
            let relpos = anchor.relative_positions().map_or(0, |(start, end)| {
                start.len().div_ceil(3) * 4 + end.len().div_ceil(3) * 4 + 34
            });
            json_text_bytes(anchor.quote())
                + json_text_bytes(anchor.prefix())
                + json_text_bytes(anchor.suffix())
                + relpos
        });
        ArtifactCommentLimits::THREAD_FRAME_BYTES
            + self.author.bytes()
            + json_text_bytes(self.text.as_str())
            + anchor
    }
}

impl CommentReply {
    fn bytes(&self) -> usize {
        ArtifactCommentLimits::REPLY_FRAME_BYTES
            + self.author.bytes()
            + json_text_bytes(self.text.as_str())
    }
}

impl CommentAuthor {
    fn bytes(&self) -> usize {
        ArtifactCommentLimits::AUTHOR_NAME_BYTES
            + json_text_bytes(&self.person)
            + json_text_bytes(&self.surface)
            + self.execution.as_deref().map_or(0, json_text_bytes)
    }
}

fn json_text_bytes(text: &str) -> usize {
    text.chars()
        .map(|character| match character {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            character if u32::from(character) < 0x20 => 6,
            character => character.len_utf8(),
        })
        .sum()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionText {
    Unanchorable,
    Text(Vec<u8>),
}

pub fn anchorable(media_type: &str, size: u64) -> bool {
    media_type == ANCHORABLE_MEDIA_TYPE && size <= ArtifactCommentLimits::MAX_ANCHORED_VERSION_BYTES
}

pub fn anchor_admitted(anchor: &CommentAnchor, version: &VersionText) -> bool {
    match version {
        VersionText::Unanchorable => false,
        VersionText::Text(text) => anchor.taken_from(text),
    }
}

pub fn outdated(thread: &CommentThread, newest_version: u32, newest: &VersionText) -> bool {
    match (&thread.anchor, newest) {
        (None, _) => false,
        (Some(anchor), VersionText::Text(_)) if anchor.relative_positions().is_some() => false,
        (Some(_), _) if thread.version == newest_version => false,
        (Some(anchor), VersionText::Text(text)) => !anchor.found_in(text),
        (Some(_), VersionText::Unanchorable) => true,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadPage {
    pub threads: Vec<CommentThread>,
    pub next: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplyPage {
    pub replies: Vec<CommentReply>,
    pub earlier: Option<u64>,
}

pub fn fill_thread_page(threads: Vec<CommentThread>, more: bool) -> ThreadPage {
    let mut used = 0;
    let mut page: Vec<CommentThread> = Vec::new();
    let mut cut = false;
    for mut thread in threads {
        let head = thread.head_bytes();
        if !page.is_empty() && used + head > ArtifactCommentLimits::PAGE_BYTES {
            cut = true;
            break;
        }
        used += head;
        let mut kept = Vec::new();
        for reply in thread.replies.drain(..).rev() {
            let bytes = reply.bytes();
            if used + bytes > ArtifactCommentLimits::PAGE_BYTES {
                break;
            }
            used += bytes;
            kept.push(reply);
        }
        kept.reverse();
        thread.replies = kept;
        page.push(thread);
    }
    let next = (cut || more)
        .then(|| page.last().map(|thread| thread.position))
        .flatten();
    ThreadPage {
        threads: page,
        next,
    }
}

pub fn fill_reply_page(newest_first: Vec<CommentReply>, more: bool) -> ReplyPage {
    let mut used = 0;
    let mut page = Vec::new();
    let mut cut = false;
    for reply in newest_first {
        let bytes = reply.bytes();
        if !page.is_empty() && used + bytes > ArtifactCommentLimits::PAGE_BYTES {
            cut = true;
            break;
        }
        used += bytes;
        page.push(reply);
    }
    page.reverse();
    let earlier = (cut || more)
        .then(|| page.first().map(|reply| reply.position))
        .flatten();
    ReplyPage {
        replies: page,
        earlier,
    }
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

    pub fn fits(&self, newest: u32) -> bool {
        match self {
            Self::Thread { version, .. } => (1..=newest).contains(version),
            Self::Reply { .. } | Self::Resolve { .. } => true,
        }
    }

    pub fn ask(&self) -> Sha256Digest {
        let mut hash = Sha256::new();
        let mut part = |value: &[u8]| {
            hash.update((value.len() as u64).to_be_bytes());
            hash.update(value);
        };
        match self {
            Self::Thread {
                version,
                anchor,
                text,
                ..
            } => {
                part(b"thread");
                part(&version.to_be_bytes());
                match anchor {
                    None => part(b"unanchored"),
                    Some(anchor) => {
                        part(anchor.quote().as_bytes());
                        part(anchor.prefix().as_bytes());
                        part(anchor.suffix().as_bytes());
                        if let Some((start, end)) = anchor.relative_positions() {
                            part(b"relpos");
                            part(start);
                            part(end);
                        }
                    }
                }
                part(text.as_str().as_bytes());
            }
            Self::Reply { thread, text, .. } => {
                part(b"reply");
                part(thread.to_string().as_bytes());
                part(text.as_str().as_bytes());
            }
            Self::Resolve { thread, resolved } => {
                part(b"resolve");
                part(thread.to_string().as_bytes());
                part(&[u8::from(*resolved)]);
            }
        }
        Sha256Digest::from_bytes(hash.finalize().into())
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

#[cfg(test)]
#[path = "../../tests/artifacts/comment_rules.rs"]
mod tests;
