//! Causes that several operations share.

use crate::agent_execution::agents::{
    AgentExit, AgentStartupStep, ProviderDiagnostic, UsageLimit as SavedLimit, UsageLimitRecovery,
};
use crate::agent_execution::providers::{ImageInputRefusal, UserFileError, UserImageError};
use crate::agent_execution::sessions::{StorageError, UnknownApp};
use std::{error::Error, fmt};

/// Why a message cannot be sent as it is. Change it, and send it again.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum InputRefusal {
    /// It breaks a rule, which this names: it is empty, for example, or longer
    /// than the model can read.
    Invalid(String),
    /// It is larger than the agent program takes in one message.
    TooLarge {
        /// Its size as it would be sent.
        bytes: u64,
        /// The most the program takes.
        limit: u64,
    },
    /// The agent or its model does not take this image.
    Image(ImageInputRefusal),
    /// The stored bytes of an image could not be used.
    ImageBytes(UserImageError),
    /// A file could not be given to the agent.
    File(UserFileError),
    /// It names an app that the session does not know.
    UnknownApp(UnknownApp),
    /// It is a press on a view that is no longer open at that version.
    ViewChanged,
    /// The agent's access changed after the message was written.
    AccessChanged,
}

impl fmt::Display for InputRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(why) => write!(f, "the message cannot be sent: {why}"),
            Self::TooLarge { bytes, limit } => write!(
                f,
                "the message is {bytes} bytes and the agent takes at most {limit}"
            ),
            Self::Image(why) => write!(f, "the image cannot be sent: {why}"),
            Self::ImageBytes(why) => write!(f, "the image cannot be read: {why}"),
            Self::File(why) => write!(
                f,
                "a file cannot be given to the agent: {}",
                file_sentence(*why)
            ),
            Self::UnknownApp(why) => write!(f, "the message names an unknown app: {why}"),
            Self::ViewChanged => f.write_str("the view changed after it was pressed"),
            Self::AccessChanged => {
                f.write_str("the agent's access changed after the message was written")
            }
        }
    }
}
impl Error for InputRefusal {}

/// Why an agent could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StartFault {
    /// A setting is wrong. Correct it and build a new agent.
    Settings(String),
    /// This agent is not offered where it was asked to run.
    NotOffered,
    /// The agent program cannot do something that was asked of it.
    Unsupported(String),
    /// The instructions for the agent cannot be used as they are.
    Input(InputRefusal),
    /// The session could not be read or saved.
    Store(StorageError),
    /// The agent program failed.
    Provider(ProviderFault),
    /// The agent program did not finish this step of its start in time.
    TookTooLong(AgentStartupStep),
    /// The agent program did not take up the saved session again.
    ContextNotRestored {
        /// What the program said about it.
        said: Option<String>,
    },
    /// A record that must be kept of the start was not.
    Unrecorded(EvidenceFault),
    /// The start was cut short, and nothing says by what.
    Interrupted,
    /// The agent was closed before it had started.
    Closed,
}

impl fmt::Display for StartFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Settings(why) => write!(f, "a setting is wrong: {why}"),
            Self::NotOffered => f.write_str("this agent is not offered here"),
            Self::Unsupported(what) => write!(f, "the agent program does not support it: {what}"),
            Self::Input(why) => write!(f, "the agent's instructions cannot be used: {why}"),
            Self::Store(why) => f.write_str(&store_sentence(why)),
            Self::Provider(why) => why.fmt(f),
            Self::TookTooLong(step) => {
                write!(f, "the agent program took too long to start ({step})")
            }
            Self::ContextNotRestored { said } => {
                f.write_str("the agent program did not take up the saved session")?;
                add_words(f, said.as_deref())
            }
            Self::Unrecorded(what) => write!(f, "the start was not recorded: {what}"),
            Self::Interrupted => f.write_str("the start was cut short"),
            Self::Closed => f.write_str("the agent was closed before it had started"),
        }
    }
}
impl Error for StartFault {}

/// What went wrong with the agent program.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProviderFault {
    /// The person has to sign in to the agent's own service.
    SignIn {
        /// What the program said about it.
        said: Option<String>,
    },
    /// The account has used what it may.
    UsageLimit(UsageLimit),
    /// The program answered with an error.
    Refused {
        /// The program's own error code.
        code: i64,
        /// What the program said about it.
        said: Option<String>,
    },
    /// The connection to the program broke.
    Lost(String),
    /// The program said something that breaks its protocol.
    BrokeProtocol(String),
    /// The program did not answer in time.
    Silent,
    /// The program ended before it was ready.
    Exited(AgentExit),
    /// The program sent more than could be held at once.
    Overran,
}

impl fmt::Display for ProviderFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SignIn { said } => {
                f.write_str("the agent needs its user to sign in")?;
                add_words(f, said.as_deref())
            }
            Self::UsageLimit(limit) => limit.fmt(f),
            Self::Refused { code, said } => {
                write!(f, "the agent program answered with error {code}")?;
                add_words(f, said.as_deref())
            }
            Self::Lost(why) => write!(f, "the connection to the agent program broke: {why}"),
            Self::BrokeProtocol(why) => write!(f, "the agent program broke its protocol: {why}"),
            Self::Silent => f.write_str("the agent program did not answer in time"),
            Self::Exited(AgentExit {
                code: Some(code), ..
            }) => write!(f, "the agent program ended with code {code}"),
            Self::Exited(_) => f.write_str("the agent program ended"),
            Self::Overran => f.write_str("the agent program sent more than could be held"),
        }
    }
}
impl Error for ProviderFault {}

/// The account's usage limit, and what lifts it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageLimit(SavedLimit);

impl UsageLimit {
    pub(super) fn new(limit: SavedLimit) -> Self {
        Self(limit)
    }

    /// When the limit ends by itself, in Unix milliseconds, if the agent said.
    pub fn resets_at_ms(&self) -> Option<u64> {
        self.0.resets_at_ms()
    }

    /// Whether only the person can lift it, for example by changing the plan.
    pub fn needs_a_person(&self) -> bool {
        self.0.recovery() == UsageLimitRecovery::UserAction
    }

    /// What the program said about it.
    pub fn said(&self) -> Option<&str> {
        self.0.diagnostic().map(ProviderDiagnostic::as_str)
    }
}

impl fmt::Display for UsageLimit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the account has reached its usage limit")?;
        add_words(f, self.said())
    }
}

/// Which record that must be kept is missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EvidenceFault {
    /// The audit sink did not take it.
    Audit,
    /// The session store did not.
    Store,
}

impl fmt::Display for EvidenceFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Audit => "the audit sink did not take the record",
            Self::Store => "the session store did not take the record",
        })
    }
}
impl Error for EvidenceFault {}

/// What a close could not release. Closing again tries again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Leftover {
    /// The agent program may still run.
    Program,
    /// The program has ended, and its executable is still marked as in use.
    ExecutableUse,
}

impl fmt::Display for Leftover {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Program => "the agent program may still run",
            Self::ExecutableUse => "the agent's executable is still marked as in use",
        })
    }
}

/// What else failed after the first failure, oldest first. It is for people to
/// read, at most [`Aftermath::MOST`] sentences; no decision depends on it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Aftermath(Vec<String>);

impl Aftermath {
    /// The most sentences it keeps. When more things failed, the last one says so.
    pub const MOST: usize = 32;

    pub(super) fn add(&mut self, failure: &impl fmt::Display) {
        let sentence = failure.to_string();
        if self.0.contains(&sentence) {
            return;
        }
        if self.0.len() < Self::MOST {
            self.0.push(sentence);
        } else if let Some(last) = self.0.last_mut() {
            "more failed than is listed here".clone_into(last);
        }
    }

    /// The same list, with `first` ahead of it.
    pub(super) fn after(self, first: &impl fmt::Display) -> Self {
        let mut all = Self::default();
        all.add(first);
        for sentence in self.0 {
            all.add(&sentence);
        }
        all
    }

    /// Whether nothing else failed.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The failures, as sentences.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

impl fmt::Display for Aftermath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for sentence in &self.0 {
            write!(f, "; then {sentence}")?;
        }
        Ok(())
    }
}

fn file_sentence(error: UserFileError) -> &'static str {
    match error {
        UserFileError::NotOffered => "files are not offered here",
        UserFileError::NotHeld => "the session no longer holds it",
        UserFileError::Unavailable => "it is not available now",
        UserFileError::Mismatch => "it is not the file the message names",
        UserFileError::Occupied => "another file is in its place",
        UserFileError::Cancelled => "the turn was stopped first",
        UserFileError::Audit => "its delivery was not recorded",
        UserFileError::Uncertain => "nothing confirms that it arrived",
    }
}

pub(super) fn store_sentence(error: &StorageError) -> String {
    match error {
        StorageError::Busy => "the session is open somewhere else".into(),
        StorageError::Closed => "the session store is closed".into(),
        StorageError::TooLarge => "the session is too large to save".into(),
        StorageError::AnotherVersion { .. } => {
            "the session was saved by another version of this library".into()
        }
        StorageError::Io(why) | StorageError::Store(why) | StorageError::Corrupt(why) => {
            format!("the session could not be saved or read: {why}")
        }
        StorageError::ReadCapacity
        | StorageError::ReadWorkerPanicked
        | StorageError::DiagnosticLimit
        | StorageError::ShutdownFailures(_)
        | StorageError::IdentityMismatch
        | StorageError::ChangesRequired
        | StorageError::Unresolved
        | StorageError::CommittedReadUnavailable => {
            format!("the session could not be saved or read ({error:?})")
        }
    }
}

fn add_words(f: &mut fmt::Formatter<'_>, said: Option<&str>) -> fmt::Result {
    said.map_or(Ok(()), |said| write!(f, ": {said}"))
}
