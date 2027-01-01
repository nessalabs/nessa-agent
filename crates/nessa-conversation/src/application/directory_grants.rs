use crate::domain::{
    compact_argv, valid_directory_program, DirectoryConstraint, DirectoryGrant, DirectoryResource,
    DirectorySubject, DirectorySubjectKind, MAX_DIRECTORY_ARGV_ITEMS, MAX_DIRECTORY_PATH_BYTES,
};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, RwLock, RwLockReadGuard};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DirectoryPolicyAnswer {
    Permit { policy_ids: Box<[Box<str>]> },
    Deny(DirectoryDenialReason),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DirectoryDenialReason {
    DefaultDeny,
    MatchedForbids { policy_ids: Box<[Box<str>]> },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectoryPolicyError {
    InvalidFacts,
    Unavailable,
}

pub trait DirectoryPolicyEvaluator: Send + Sync {
    fn evaluate(
        &self,
        subject: DirectorySubjectKind,
        constraint: Option<&DirectoryConstraint>,
        operation: &DirectoryOperation,
    ) -> Result<DirectoryPolicyAnswer, DirectoryPolicyError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryApproval {
    pub review: String,
    pub answer: &'static str,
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryAnswerer {
    pub principal: String,
    pub owner: bool,
}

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
    Tool,
    Manage {
        action: &'static str,
        paired: bool,
        owns_target: bool,
        target_active: bool,
    },
}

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

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DirectoryCall {
    pub conversation: String,
    pub call: String,
    pub initiator: String,
    pub surface: String,
}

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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryChange {
    pub initiator: String,
    pub surface: String,
    pub request: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectoryStoreError {
    Unavailable,
    Conflict,
}

pub trait DirectoryGrantStore: Send + Sync {
    fn constraint(
        &self,
        subject: &DirectorySubject,
    ) -> Result<Option<DirectoryConstraint>, DirectoryStoreError>;
    fn share(
        &self,
        subject: &DirectorySubject,
        resource: &DirectoryResource,
        grant: &DirectoryGrant,
        change: &DirectoryChange,
    ) -> Result<i64, DirectoryStoreError>;
    fn revoke(
        &self,
        subject: &DirectorySubject,
        change: &DirectoryChange,
    ) -> Result<Option<i64>, DirectoryStoreError>;
    fn record(&self, record: &DirectoryDecisionRecord) -> Result<(), DirectoryStoreError>;
    fn list(&self) -> Result<Vec<(DirectorySubject, DirectoryConstraint)>, DirectoryStoreError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryEntry {
    pub name: String,
    pub directory: bool,
    pub file: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WalkRefusal {
    Leaves,
    Missing,
    Exists,
    Changed,
    NotFolder,
    Special,
    TooLarge,
    Io,
    Unsupported,
}

pub trait DirectoryFiles: Send + Sync {
    fn folder(&self, path: &str) -> Result<String, WalkRefusal>;
    fn place(&self, path: &str) -> Option<String>;
    fn walk(&self, root: &str, path: &str) -> Result<Box<dyn WalkedPath>, WalkRefusal>;
}

pub trait WalkedPath: Send {
    fn list(&self, max: usize) -> Result<Vec<DirectoryEntry>, WalkRefusal>;
    fn read(&self, max: u64) -> Result<Vec<u8>, WalkRefusal>;
    fn write(&self, bytes: &[u8]) -> Result<(), WalkRefusal>;
    fn create(&self, bytes: &[u8]) -> Result<(), WalkRefusal>;
    fn replace(&self, was: &[u8], bytes: &[u8]) -> Result<(), WalkRefusal>;
}

pub const GRANT_CHANGED: &str = "the grant changed after the folder was walked";
const NOT_RECORDED: &str = "refused: not recorded when decided";

pub const MAX_PENDING_DIRECTORY_RECORDS: usize = 256;

pub struct Decided<'a> {
    _guard: RwLockReadGuard<'a, ()>,
    pub allowed: bool,
    pub recorded: bool,
    pub changed: bool,
    pub policy_ids: Vec<String>,
    pub constraint: Option<DirectoryConstraint>,
}

impl Decided<'_> {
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

    pub fn constrained(&self, subject: &DirectorySubject) -> bool {
        !matches!(self.constraint(subject), Ok(None))
    }

    pub fn constraint(
        &self,
        subject: &DirectorySubject,
    ) -> Result<Option<DirectoryConstraint>, DirectoryStoreError> {
        self.store.constraint(subject)
    }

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

    pub fn folders_lent(&self) -> Result<Vec<PathBuf>, DirectoryStoreError> {
        let lent = self.list()?.into_iter();
        let lent = lent.filter_map(|(_, held)| match held {
            DirectoryConstraint::Live { resource, .. } => Some(resource.canonical_path().into()),
            DirectoryConstraint::Revoked { .. } => None,
        });
        Ok(lent.collect())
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
