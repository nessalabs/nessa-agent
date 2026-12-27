//! Directory grants (#1458): a paired subject's one folder on this computer.
//!
//! [`DirectoryAccess::decide_and_audit`] is the only place a directory allow
//! or deny is made. It reads the subject's constraint from the store, asks
//! Cedar, and writes the decision record before it returns, under the
//! subject's read guard; share and revoke take the write guard, so neither
//! lands between a decision and the effect the caller runs while it still
//! holds [`Decided`]. A record the store could not take is kept and written
//! on the next use, and the call is refused. Infrastructure returns facts or
//! errors and never claims a record was written.
//! `docs/state/services/gateway/directory-grants.md` is the model.

use crate::domain::{
    compact_argv, valid_directory_program, DirectoryConstraint, DirectoryGrant, DirectoryResource,
    DirectorySubject, DirectorySubjectKind, MAX_DIRECTORY_ARGV_ITEMS, MAX_DIRECTORY_PATH_BYTES,
};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, RwLock, RwLockReadGuard};

/// Cedar policy-port decision, not audited authority to perform an effect.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DirectoryPolicyAnswer {
    Permit { policy_ids: Box<[Box<str>]> },
    Deny(DirectoryDenialReason),
}

/// Whether a denial was Cedar's default or cites matched forbids.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DirectoryDenialReason {
    DefaultDeny,
    MatchedForbids { policy_ids: Box<[Box<str>]> },
}

/// Why the observation could not be made.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectoryPolicyError {
    InvalidFacts,
    Unavailable,
}

/// Cedar's answer for a subject's constraint (`None`: it never held a
/// directory grant) and an operation. Only [`DirectoryAccess`] asks it.
pub trait DirectoryPolicyEvaluator: Send + Sync {
    fn evaluate(
        &self,
        subject: DirectorySubjectKind,
        constraint: Option<&DirectoryConstraint>,
        operation: &DirectoryOperation,
    ) -> Result<DirectoryPolicyAnswer, DirectoryPolicyError>;
}

/// How the review of one call ended, and who answered it: facts the folder
/// policy decides on and the decision record keeps.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryApproval {
    /// The review's key; empty when none was opened.
    pub review: String,
    /// `allowed`, `denied`, `expired`, `withdrawn` or `not_asked`.
    pub answer: &'static str,
    /// Who answered; `None` when nobody did.
    pub answerer: Option<DirectoryAnswerer>,
}

impl DirectoryApproval {
    pub fn not_asked() -> Self {
        Self {
            review: String::new(),
            answer: "not_asked",
            answerer: None,
        }
    }
}

/// The principal that answered a review, and whether it answered as this
/// computer's owner.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryAnswerer {
    pub principal: String,
    pub owner: bool,
}

/// The facts of one operation. `within` is what the no-follow walk from the
/// granted folder's handle found; `approval` is how this exact call's review
/// ended.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DirectoryOperation {
    Read {
        within: bool,
    },
    Write {
        within: bool,
        approval: DirectoryApproval,
    },
    Exec {
        within: bool,
        enforced_boundary: bool,
        approval: DirectoryApproval,
        command: DirectoryCommand,
    },
    /// Any other tool a constrained turn asks for: a native file or search
    /// tool, or one this gate cannot bound.
    Tool,
    /// A share, revoke or list of folder grants (`action`): whether the
    /// caller is a paired session, and whether the pairing it names is the
    /// caller's own and still active.
    Manage {
        action: &'static str,
        paired: bool,
        owns_target: bool,
        target_active: bool,
    },
}

/// The pairing a share or revoke names: whether it is the caller's own,
/// in its organization, and whether it is still active.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DirectoryTarget {
    pub owned: bool,
    pub active: bool,
}

impl DirectoryOperation {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Read { .. } => "read",
            Self::Write { .. } => "write",
            Self::Exec { .. } => "exec",
            Self::Tool => "tool",
            Self::Manage { .. } => "manage",
        }
    }

    pub fn approval(&self) -> Option<&DirectoryApproval> {
        match self {
            Self::Write { approval, .. } | Self::Exec { approval, .. } => Some(approval),
            Self::Read { .. } | Self::Tool | Self::Manage { .. } => None,
        }
    }
}

/// Bounded immutable command text, not a verified host/sandbox fact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryCommand {
    program: Box<str>,
    argv: Box<[Box<str>]>,
}

impl DirectoryCommand {
    pub fn new(program: String, argv: Vec<String>) -> Result<Self, DirectoryPolicyError> {
        if !valid_directory_program(&program)
            || argv.len() > MAX_DIRECTORY_ARGV_ITEMS
            || argv.iter().any(|arg| {
                arg.len() > MAX_DIRECTORY_PATH_BYTES || arg.chars().any(char::is_control)
            })
        {
            return Err(DirectoryPolicyError::InvalidFacts);
        }
        Ok(Self {
            program: program.into_boxed_str(),
            argv: compact_argv(argv),
        })
    }

    pub fn program(&self) -> &str {
        &self.program
    }

    pub fn argv(&self) -> &[Box<str>] {
        &self.argv
    }
}

/// The call a decision is about, and who started its turn.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DirectoryCall {
    pub conversation: String,
    pub call: String,
    pub initiator: String,
    pub surface: String,
}

/// One decision, as it is recorded: the subject, the constraint revision it
/// was decided under (`None`: never held a grant), the operation, what it
/// named (a path, the original command text, or a tool), Cedar's answer and
/// the deciding policy ids, the review it was decided on, and the call.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryDecisionRecord {
    pub subject: DirectorySubject,
    pub revision: Option<i64>,
    pub operation: &'static str,
    pub target: String,
    pub allowed: bool,
    pub policy_ids: Vec<String>,
    pub reason: Option<String>,
    pub approval: Option<DirectoryApproval>,
    pub call: DirectoryCall,
}

/// Who changed a grant, from where, under which request. A retried request
/// is answered from its first change.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryChange {
    pub initiator: String,
    pub surface: String,
    pub request: String,
}

/// A store that could not answer, or refused what it was given.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectoryStoreError {
    Unavailable,
    /// The request id was already used for another change.
    Conflict,
}

/// The durable grants, their change journal and the decision records, in
/// one store. Every grant change commits with its journal row.
pub trait DirectoryGrantStore: Send + Sync {
    fn constraint(
        &self,
        subject: &DirectorySubject,
    ) -> Result<Option<DirectoryConstraint>, DirectoryStoreError>;
    /// Set `subject`'s grant; the answer is its revision.
    fn share(
        &self,
        subject: &DirectorySubject,
        resource: &DirectoryResource,
        grant: &DirectoryGrant,
        change: &DirectoryChange,
    ) -> Result<i64, DirectoryStoreError>;
    /// Revoke `subject`'s live grant; `None` when it held none.
    fn revoke(
        &self,
        subject: &DirectorySubject,
        change: &DirectoryChange,
    ) -> Result<Option<i64>, DirectoryStoreError>;
    fn record(&self, record: &DirectoryDecisionRecord) -> Result<(), DirectoryStoreError>;
    /// Every subject that holds or held a grant.
    fn list(&self) -> Result<Vec<(DirectorySubject, DirectoryConstraint)>, DirectoryStoreError>;
}

/// One name in a listed folder.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryEntry {
    pub name: String,
    pub directory: bool,
    pub file: bool,
}

/// Why the walk or its effect stopped. None of these is a policy answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WalkRefusal {
    /// A symlink, `..` or absolute path would leave the folder.
    Leaves,
    Missing,
    Exists,
    Changed,
    /// A path component that should be a folder is a file.
    NotFolder,
    /// Not a regular file or folder: a FIFO, socket or device.
    Special,
    TooLarge,
    Io,
    /// This computer has no no-follow walk.
    Unsupported,
}

/// The granted folder, opened from its handle. The caller decides on what
/// the walk found and runs the effect through the same handles.
pub trait DirectoryFiles: Send + Sync {
    /// The canonical path of an existing folder, to share.
    fn folder(&self, path: &str) -> Result<String, WalkRefusal>;
    fn place(&self, path: &str) -> Option<String>;
    fn walk(&self, root: &str, path: &str) -> Result<Box<dyn WalkedPath>, WalkRefusal>;
}

/// A walked path whose parent is held open.
pub trait WalkedPath: Send {
    fn list(&self, max: usize) -> Result<Vec<DirectoryEntry>, WalkRefusal>;
    fn read(&self, max: u64) -> Result<Vec<u8>, WalkRefusal>;
    /// Create or replace a regular file whose parent exists.
    fn write(&self, bytes: &[u8]) -> Result<(), WalkRefusal>;
    fn create(&self, bytes: &[u8]) -> Result<(), WalkRefusal>;
    fn replace(&self, was: &[u8], bytes: &[u8]) -> Result<(), WalkRefusal>;
}

/// Why a call refused for a changed grant was refused.
pub const GRANT_CHANGED: &str = "the grant changed after the folder was walked";
/// Why a kept record says it was refused: it could not be written when the
/// call was decided, and is written late, at its own time.
const NOT_RECORDED: &str = "refused: not recorded when decided";

/// The most decision records kept while the store cannot take them. Past
/// it the oldest is dropped, and the refusal still says it was not recorded.
pub const MAX_PENDING_DIRECTORY_RECORDS: usize = 256;

/// What [`DirectoryAccess::decide_and_audit`] decided. While it is held,
/// no share or revoke can land, so the caller runs the effect before
/// dropping it.
pub struct Decided<'a> {
    _guard: RwLockReadGuard<'a, ()>,
    pub allowed: bool,
    pub recorded: bool,
    /// The grant changed since the call's walk.
    pub changed: bool,
    pub policy_ids: Vec<String>,
    pub constraint: Option<DirectoryConstraint>,
}

impl Decided<'_> {
    /// Why the call was refused, for the agent.
    pub fn refusal(&self) -> Option<String> {
        if self.allowed {
            return None;
        }
        if self.changed {
            return Some("grant_changed".to_owned());
        }
        if !self.recorded {
            return Some(
                "not_recorded: the decision could not be recorded, so nothing ran".to_owned(),
            );
        }
        let rules = if self.policy_ids.is_empty() {
            "no rule allows it".to_owned()
        } else {
            self.policy_ids.join(", ")
        };
        Some(format!("the folder grant does not allow this ({rules})"))
    }
}

/// The one owner of directory decisions on this computer.
pub struct DirectoryAccess {
    store: Arc<dyn DirectoryGrantStore>,
    policy: Arc<dyn DirectoryPolicyEvaluator>,
    guard: RwLock<()>,
    changes: Mutex<()>,
    pending: Mutex<VecDeque<DirectoryDecisionRecord>>,
}

impl DirectoryAccess {
    pub fn new(
        store: Arc<dyn DirectoryGrantStore>,
        policy: Arc<dyn DirectoryPolicyEvaluator>,
    ) -> Self {
        Self {
            store,
            policy,
            guard: RwLock::new(()),
            changes: Mutex::new(()),
            pending: Mutex::new(VecDeque::new()),
        }
    }

    /// Whether `subject` holds or held a directory grant. A store that
    /// cannot answer is treated as constrained.
    pub fn constrained(&self, subject: &DirectorySubject) -> bool {
        !matches!(self.constraint(subject), Ok(None))
    }

    /// `subject`'s grant as the store holds it now. A decision reads it
    /// again under its guard; this one only says where to look.
    pub fn constraint(
        &self,
        subject: &DirectorySubject,
    ) -> Result<Option<DirectoryConstraint>, DirectoryStoreError> {
        self.store.constraint(subject)
    }

    /// Decide `operation` for `subject` and record it before answering.
    /// `walked` is the live grant revision a folder walk used (`None`
    /// inside: there was no live grant), when the call walked one: a grant
    /// changed since may name another folder, so the call is refused
    /// without asking Cedar.
    pub fn decide_and_audit(
        &self,
        subject: &DirectorySubject,
        operation: &DirectoryOperation,
        target: &str,
        call: &DirectoryCall,
        walked: Option<Option<i64>>,
    ) -> Decided<'_> {
        let guard = self
            .guard
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (constraint, answer) = match self.store.constraint(subject) {
            Ok(constraint) => {
                let answer = self
                    .policy
                    .evaluate(subject.kind(), constraint.as_ref(), operation);
                (constraint, answer)
            }
            Err(_) => (None, Err(DirectoryPolicyError::Unavailable)),
        };
        let live = match &constraint {
            Some(DirectoryConstraint::Live { revision, .. }) => Some(*revision),
            _ => None,
        };
        let changed = walked.is_some_and(|walked| walked != live);
        let (allowed, policy_ids, reason) = match answer {
            _ if changed => (false, Vec::new(), Some(GRANT_CHANGED.to_owned())),
            Ok(DirectoryPolicyAnswer::Permit { policy_ids }) => (true, ids(policy_ids), None),
            Ok(DirectoryPolicyAnswer::Deny(DirectoryDenialReason::DefaultDeny)) => {
                (false, Vec::new(), None)
            }
            Ok(DirectoryPolicyAnswer::Deny(DirectoryDenialReason::MatchedForbids {
                policy_ids,
            })) => (false, ids(policy_ids), None),
            Err(error) => (false, Vec::new(), Some(format!("policy {error:?}"))),
        };
        let recorded = self.record(DirectoryDecisionRecord {
            subject: subject.clone(),
            revision: constraint.as_ref().map(DirectoryConstraint::revision),
            operation: operation.name(),
            target: target.to_owned(),
            allowed,
            policy_ids: policy_ids.clone(),
            reason,
            approval: operation.approval().cloned(),
            call: call.clone(),
        });
        Decided {
            _guard: guard,
            allowed: allowed && recorded,
            recorded,
            changed,
            policy_ids,
            constraint,
        }
    }

    /// Record a call the harness ran without asking: it ran outside this
    /// gate, so it is recorded as not allowed, with that reason.
    pub fn record_unasked(&self, subject: &DirectorySubject, tool: &str, call: &DirectoryCall) {
        let why = "ran without asking, outside Nessa's gate";
        self.record_refused(subject, DirectoryOperation::Tool.name(), tool, why, call);
    }

    pub fn record_unanswered(
        &self,
        subject: &DirectorySubject,
        named: &str,
        why: &str,
        call: &DirectoryCall,
    ) {
        self.record_refused(subject, "manage", named, why, call);
    }

    fn record_refused(
        &self,
        subject: &DirectorySubject,
        operation: &'static str,
        target: &str,
        why: &str,
        call: &DirectoryCall,
    ) {
        let revision = self
            .store
            .constraint(subject)
            .ok()
            .flatten()
            .map(|constraint| constraint.revision());
        self.record(DirectoryDecisionRecord {
            subject: subject.clone(),
            revision,
            operation,
            target: target.to_owned(),
            allowed: false,
            policy_ids: Vec::new(),
            reason: Some(why.to_owned()),
            approval: None,
            call: call.clone(),
        });
    }

    /// Write what was kept, oldest first, then `record`. `false` keeps it.
    fn record(&self, record: DirectoryDecisionRecord) -> bool {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while let Some(kept) = pending.front() {
            if self.store.record(kept).is_err() {
                break;
            }
            pending.pop_front();
        }
        if pending.is_empty() && self.store.record(&record).is_ok() {
            return true;
        }
        if pending.len() == MAX_PENDING_DIRECTORY_RECORDS {
            pending.pop_front();
        }
        // Refused because it could not be recorded: kept as what happened.
        pending.push_back(DirectoryDecisionRecord {
            allowed: false,
            reason: Some(match record.reason {
                Some(reason) => format!("{NOT_RECORDED}; {reason}"),
                None => NOT_RECORDED.to_owned(),
            }),
            ..record
        });
        false
    }

    pub fn one_change_at_a_time(&self) -> MutexGuard<'_, ()> {
        self.changes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn share(
        &self,
        subject: &DirectorySubject,
        resource: &DirectoryResource,
        grant: &DirectoryGrant,
        change: &DirectoryChange,
    ) -> Result<i64, DirectoryStoreError> {
        let _guard = self
            .guard
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.store.share(subject, resource, grant, change)
    }

    pub fn revoke(
        &self,
        subject: &DirectorySubject,
        change: &DirectoryChange,
    ) -> Result<Option<i64>, DirectoryStoreError> {
        let _guard = self
            .guard
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.store.revoke(subject, change)
    }

    pub fn list(
        &self,
    ) -> Result<Vec<(DirectorySubject, DirectoryConstraint)>, DirectoryStoreError> {
        self.store.list()
    }
}

fn ids(policy_ids: Box<[Box<str>]>) -> Vec<String> {
    policy_ids
        .into_vec()
        .into_iter()
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod command_capacity_tests {
    use super::*;

    #[test]
    fn command_facts_discard_spare_input_allocations() {
        let mut program = String::with_capacity(16_384);
        program.push_str("fixture");
        let mut argv = Vec::with_capacity(256);
        let mut argument = String::with_capacity(16_384);
        argument.push_str("ordinary");
        argv.push(argument);

        let command = DirectoryCommand::new(program, argv).unwrap();
        assert_eq!(command.program.into_string().capacity(), 7);
        let mut argv = command.argv.into_vec();
        assert_eq!(argv.capacity(), 1);
        assert_eq!(argv.pop().unwrap().into_string().capacity(), 8);
    }
}
