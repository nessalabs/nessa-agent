//! One issue and every way it can change. Each change is a pure function from
//! the issue as read to the issue as it will be stored, with the events the
//! timeline records for it. The rules are the ones the statechart page
//! `docs/state/services/gateway/issue-lifecycle.md` states and its model
//! (`IssueLifecycle.tla`) checks; `transitions_follow_the_model` below replays
//! the model's rules against this code.
use super::{
    Actor, Description, ExternalIssue, IssueId, IssueNumber, Labels, Priority, ProjectId, Status,
    ThreadId, Title,
};

/// Whether a thread leads the issue or helps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Lead,
    Helper,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lead => "lead",
            Self::Helper => "helper",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "lead" => Some(Self::Lead),
            "helper" => Some(Self::Helper),
            _ => None,
        }
    }
}

/// An assignment's stable identity, given by the store when it opens. A
/// comment owed to the lead is owed to this assignment, not to whichever
/// thread leads later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AssignmentId(pub i64);

/// An open assignment: a thread on the issue, since when. `id` is `None`
/// until the store keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub id: Option<AssignmentId>,
    pub thread: ThreadId,
    pub role: Role,
    pub started_at: i64,
}

/// Why an assignment ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// The lead was handed to another thread.
    HandedOff,
    /// The person took the lead back or removed the helper.
    Removed,
    /// The issue was closed.
    Closed,
}

/// An assignment as the issue's history keeps it: open, or ended when and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignmentRecord {
    pub assignment: Assignment,
    pub ended: Option<(i64, EndReason)>,
}

impl EndReason {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "handedOff" => Some(Self::HandedOff),
            "removed" => Some(Self::Removed),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::HandedOff => "handedOff",
            Self::Removed => "removed",
            Self::Closed => "closed",
        }
    }
}

/// The values an issue opened with, kept in its `opened` entry so the
/// timeline replays from the start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedValues {
    pub title: Title,
    pub description: Description,
    pub status: Status,
    pub priority: Priority,
    pub labels: Labels,
    pub parent: Option<IssueId>,
    pub external: Vec<ExternalIssue>,
    pub lead: Option<ThreadId>,
}

/// What happened to an issue, as its timeline records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueEvent {
    Opened(Box<OpenedValues>),
    StatusChanged {
        from: Status,
        to: Status,
    },
    PriorityChanged {
        from: Priority,
        to: Priority,
    },
    TitleChanged {
        from: Title,
        to: Title,
    },
    DescriptionChanged {
        from: Description,
        to: Description,
    },
    LabelsChanged {
        from: Labels,
        to: Labels,
    },
    ParentChanged {
        from: Option<IssueId>,
        to: Option<IssueId>,
    },
    HandedTo {
        thread: ThreadId,
        from: Option<ThreadId>,
    },
    LeadRemoved {
        thread: ThreadId,
    },
    HelperAdded {
        thread: ThreadId,
    },
    HelperRemoved {
        thread: ThreadId,
    },
    Linked {
        external: ExternalIssue,
    },
    Unlinked {
        external: ExternalIssue,
    },
    /// On the parent: an issue opened under it, by a split or a create.
    SubIssueOpened {
        child: IssueId,
        number: IssueNumber,
    },
}

/// Why a change was refused. The issue is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueRefusal {
    /// The change was based on a version that is no longer current.
    Stale,
    /// The issue is closed, and only reopening applies.
    Closed,
    /// That status move is not one the issue allows from where it stands.
    StatusMove,
    /// The thread already holds that place on the issue.
    AlreadyThere,
    /// The thread holds no such place on the issue.
    NotThere,
    /// Nothing would change.
    Unchanged,
    /// The issue cannot be its own parent.
    OwnParent,
    /// An issue links at most [`Issue::MAX_EXTERNAL`] outside issues.
    TooManyLinks,
    /// An issue has at most [`Issue::MAX_HELPERS`] helpers.
    TooManyHelpers,
    /// A mirror's title and description are its tracker's.
    MirrorField,
}

/// What the store counts about an issue as it reads it. A change never
/// sets these; the store keeps them in the transaction that writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    /// Issues directly under this one.
    pub children: u64,
    /// Its timeline entries.
    pub entries: u64,
    /// When its newest entry was written.
    pub last_entry_at: i64,
}

/// An issue, as the store keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub id: IssueId,
    pub number: IssueNumber,
    pub project: ProjectId,
    pub title: Title,
    pub description: Description,
    pub status: Status,
    pub priority: Priority,
    pub labels: Labels,
    pub parent: Option<IssueId>,
    pub external: Vec<ExternalIssue>,
    /// The outside issue this one mirrors, from its mirror link, the one
    /// authority on it: its tracker owns its title and description, and
    /// this link in `external` is the one a person may not remove.
    pub mirror_of: Option<ExternalIssue>,
    pub created_by: Actor,
    pub created_at: i64,
    pub updated_at: i64,
    /// Moves on by one with every accepted change; a write names the version it read.
    pub version: u64,
    /// The number of its last reader-visible change, from its owner's one
    /// counter, given by the store in the transaction that writes; entries
    /// move it too. A change never sets it.
    pub change_seq: u64,
    /// On a mirror whose tracker text was longer than a description holds:
    /// that text's size. The description is its start.
    pub description_source_bytes: Option<u64>,
    pub lead: Option<Assignment>,
    pub helpers: Vec<Assignment>,
    pub tally: Tally,
}

/// An accepted change: the issue to store, its events, and the assignments it ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub issue: Issue,
    pub events: Vec<IssueEvent>,
    pub ended: Vec<(Assignment, EndReason)>,
}

/// The status moves a lead thread may ask for. A person closes, reopens and
/// parks; the lead submits, reworks and finishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentMove {
    Submit,
    Rework,
    Finish,
}

/// The status moves a person may make directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonMove {
    Close,
    Cancel,
    Reopen,
    Park,
    Unpark,
}

/// The fields a person may edit in one write. `None` leaves a field as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IssueEdit {
    pub title: Option<Title>,
    pub description: Option<Description>,
    pub priority: Option<Priority>,
    pub labels: Option<Labels>,
    pub parent: Option<Option<IssueId>>,
}

impl Issue {
    pub const MAX_EXTERNAL: usize = 16;
    pub const MAX_HELPERS: usize = 16;
    /// How many levels deep an issue may sit, counted from the top.
    pub const MAX_DEPTH: u32 = 8;

    /// The values it opened with, for its `opened` entry.
    pub fn opened(&self) -> OpenedValues {
        OpenedValues {
            title: self.title.clone(),
            description: self.description.clone(),
            status: self.status,
            priority: self.priority,
            labels: self.labels.clone(),
            parent: self.parent.clone(),
            external: self.external.clone(),
            lead: self.lead.as_ref().map(|lead| lead.thread.clone()),
        }
    }

    /// Whether its outside tracker owns its title and description.
    pub fn is_mirror(&self) -> bool {
        self.mirror_of.is_some()
    }

    /// Every thread on the issue, lead first.
    pub fn assigned(&self) -> impl Iterator<Item = &Assignment> {
        self.lead.iter().chain(self.helpers.iter())
    }

    /// The place `thread` holds on the issue, if any.
    pub fn role_of(&self, thread: &ThreadId) -> Option<Role> {
        self.assigned()
            .find(|assignment| &assignment.thread == thread)
            .map(|assignment| assignment.role)
    }

    fn checked(&self, base: u64) -> Result<(), IssueRefusal> {
        if base != self.version {
            return Err(IssueRefusal::Stale);
        }
        Ok(())
    }

    fn open(&self, base: u64) -> Result<(), IssueRefusal> {
        self.checked(base)?;
        if self.status.is_closed() {
            return Err(IssueRefusal::Closed);
        }
        Ok(())
    }

    fn next(&self, now: i64) -> Issue {
        let mut issue = self.clone();
        issue.version += 1;
        issue.updated_at = now;
        issue
    }

    /// The person edits fields. Closed issues may still be edited.
    pub fn edit(&self, base: u64, edit: IssueEdit, now: i64) -> Result<Change, IssueRefusal> {
        self.checked(base)?;
        let mut issue = self.next(now);
        let mut events = Vec::new();
        if let Some(title) = edit.title.filter(|title| title != &self.title) {
            events.push(IssueEvent::TitleChanged {
                from: self.title.clone(),
                to: title.clone(),
            });
            issue.title = title;
        }
        if let Some(description) = edit.description.filter(|d| d != &self.description) {
            events.push(IssueEvent::DescriptionChanged {
                from: self.description.clone(),
                to: description.clone(),
            });
            issue.description = description;
        }
        if let Some(priority) = edit.priority.filter(|p| p != &self.priority) {
            events.push(IssueEvent::PriorityChanged {
                from: self.priority,
                to: priority,
            });
            issue.priority = priority;
        }
        if let Some(labels) = edit.labels.filter(|l| l != &self.labels) {
            events.push(IssueEvent::LabelsChanged {
                from: self.labels.clone(),
                to: labels.clone(),
            });
            issue.labels = labels;
        }
        if let Some(parent) = edit.parent.filter(|p| p != &self.parent) {
            if parent.as_ref() == Some(&self.id) {
                return Err(IssueRefusal::OwnParent);
            }
            events.push(IssueEvent::ParentChanged {
                from: self.parent.clone(),
                to: parent.clone(),
            });
            issue.parent = parent;
        }
        if events.is_empty() {
            return Err(IssueRefusal::Unchanged);
        }
        Ok(Change {
            issue,
            events,
            ended: Vec::new(),
        })
    }

    /// The person hands the lead to a thread. The old lead's assignment ends;
    /// a helper handed the lead stops being a helper. From Todo or Backlog
    /// this starts the work.
    pub fn hand_to(&self, base: u64, thread: ThreadId, now: i64) -> Result<Change, IssueRefusal> {
        self.open(base)?;
        if self.lead.as_ref().is_some_and(|lead| lead.thread == thread) {
            return Err(IssueRefusal::AlreadyThere);
        }
        let mut issue = self.next(now);
        let mut ended = Vec::new();
        if let Some(old) = issue.lead.take() {
            ended.push((old, EndReason::HandedOff));
        }
        if let Some(position) = issue.helpers.iter().position(|h| h.thread == thread) {
            ended.push((issue.helpers.remove(position), EndReason::HandedOff));
        }
        let mut events = vec![IssueEvent::HandedTo {
            thread: thread.clone(),
            from: self.lead.as_ref().map(|lead| lead.thread.clone()),
        }];
        issue.lead = Some(Assignment {
            id: None,
            thread,
            role: Role::Lead,
            started_at: now,
        });
        if matches!(self.status, Status::Todo | Status::Backlog) {
            issue.status = Status::Working;
            events.push(IssueEvent::StatusChanged {
                from: self.status,
                to: Status::Working,
            });
        }
        Ok(Change {
            issue,
            events,
            ended,
        })
    }

    /// The person adds a helper. A helper is never the lead.
    pub fn add_helper(
        &self,
        base: u64,
        thread: ThreadId,
        now: i64,
    ) -> Result<Change, IssueRefusal> {
        self.open(base)?;
        if self.role_of(&thread).is_some() {
            return Err(IssueRefusal::AlreadyThere);
        }
        if self.helpers.len() >= Self::MAX_HELPERS {
            return Err(IssueRefusal::TooManyHelpers);
        }
        let mut issue = self.next(now);
        issue.helpers.push(Assignment {
            id: None,
            thread: thread.clone(),
            role: Role::Helper,
            started_at: now,
        });
        Ok(Change {
            issue,
            events: vec![IssueEvent::HelperAdded { thread }],
            ended: Vec::new(),
        })
    }

    /// The person removes a helper.
    pub fn remove_helper(
        &self,
        base: u64,
        thread: &ThreadId,
        now: i64,
    ) -> Result<Change, IssueRefusal> {
        self.checked(base)?;
        let position = self
            .helpers
            .iter()
            .position(|helper| &helper.thread == thread)
            .ok_or(IssueRefusal::NotThere)?;
        let mut issue = self.next(now);
        let helper = issue.helpers.remove(position);
        Ok(Change {
            issue,
            events: vec![IssueEvent::HelperRemoved {
                thread: thread.clone(),
            }],
            ended: vec![(helper, EndReason::Removed)],
        })
    }

    /// The person takes the lead back: work in progress waits in Todo.
    pub fn remove_lead(&self, base: u64, now: i64) -> Result<Change, IssueRefusal> {
        self.open(base)?;
        let mut issue = self.next(now);
        let lead = issue.lead.take().ok_or(IssueRefusal::NotThere)?;
        let mut events = vec![IssueEvent::LeadRemoved {
            thread: lead.thread.clone(),
        }];
        if matches!(self.status, Status::Working | Status::Review) {
            issue.status = Status::Todo;
            events.push(IssueEvent::StatusChanged {
                from: self.status,
                to: Status::Todo,
            });
        }
        Ok(Change {
            issue,
            events,
            ended: vec![(lead, EndReason::Removed)],
        })
    }

    /// The person moves status directly. Closing ends every open assignment.
    pub fn person_move(&self, base: u64, to: PersonMove, now: i64) -> Result<Change, IssueRefusal> {
        self.checked(base)?;
        let target = match (to, self.status) {
            (PersonMove::Close, status) if !status.is_closed() => Status::Done,
            (PersonMove::Cancel, status) if !status.is_closed() => Status::Canceled,
            (PersonMove::Reopen, status) if status.is_closed() => Status::Todo,
            (PersonMove::Park, Status::Todo) => Status::Backlog,
            (PersonMove::Unpark, Status::Backlog) => Status::Todo,
            _ => return Err(IssueRefusal::StatusMove),
        };
        Ok(self.moved(target, now))
    }

    /// The lead moves status. Who may ask is a policy question
    /// ([`crate::application::IssuePolicyEvaluator`]); this decides only
    /// whether the move exists from where the issue stands.
    pub fn agent_move(&self, base: u64, to: AgentMove, now: i64) -> Result<Change, IssueRefusal> {
        self.open(base)?;
        let target = match (to, self.status) {
            (AgentMove::Submit, Status::Working) => Status::Review,
            (AgentMove::Rework, Status::Review) => Status::Working,
            (AgentMove::Finish, Status::Review | Status::Working) => Status::Done,
            _ => return Err(IssueRefusal::StatusMove),
        };
        Ok(self.moved(target, now))
    }

    fn moved(&self, target: Status, now: i64) -> Change {
        let mut issue = self.next(now);
        issue.status = target;
        let mut ended = Vec::new();
        if target.is_closed() {
            if let Some(lead) = issue.lead.take() {
                ended.push((lead, EndReason::Closed));
            }
            ended.extend(
                issue
                    .helpers
                    .drain(..)
                    .map(|helper| (helper, EndReason::Closed)),
            );
        }
        Change {
            issue,
            events: vec![IssueEvent::StatusChanged {
                from: self.status,
                to: target,
            }],
            ended,
        }
    }

    /// Link an outside issue.
    pub fn link(
        &self,
        base: u64,
        external: ExternalIssue,
        now: i64,
    ) -> Result<Change, IssueRefusal> {
        self.checked(base)?;
        if self.external.contains(&external) {
            return Err(IssueRefusal::AlreadyThere);
        }
        if self.external.len() >= Self::MAX_EXTERNAL {
            return Err(IssueRefusal::TooManyLinks);
        }
        let mut issue = self.next(now);
        issue.external.push(external.clone());
        Ok(Change {
            issue,
            events: vec![IssueEvent::Linked { external }],
            ended: Vec::new(),
        })
    }

    /// Unlink an outside issue.
    pub fn unlink(
        &self,
        base: u64,
        external: &ExternalIssue,
        now: i64,
    ) -> Result<Change, IssueRefusal> {
        self.checked(base)?;
        let position = self
            .external
            .iter()
            .position(|linked| linked == external)
            .ok_or(IssueRefusal::NotThere)?;
        let mut issue = self.next(now);
        issue.external.remove(position);
        Ok(Change {
            issue,
            events: vec![IssueEvent::Unlinked {
                external: external.clone(),
            }],
            ended: Vec::new(),
        })
    }
}

#[cfg(test)]
#[path = "../../tests/domain/issue.rs"]
mod tests;
