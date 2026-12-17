use super::{
    Actor, Description, ExternalIssue, IssueId, IssueNumber, Labels, Priority, ProjectId, Status,
    ThreadId, Title,
};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AssignmentId(pub i64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub id: Option<AssignmentId>,
    pub thread: ThreadId,
    pub role: Role,
    pub started_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    HandedOff,
    Removed,
    Closed,
}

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
    SubIssueOpened {
        child: IssueId,
        number: IssueNumber,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueRefusal {
    Stale,
    Closed,
    StatusMove,
    AlreadyThere,
    NotThere,
    Unchanged,
    OwnParent,
    TooManyLinks,
    TooManyHelpers,
    MirrorField,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    pub children: u64,
    pub done_children: u64,
    pub entries: u64,
    pub last_entry_at: i64,
}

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
    pub mirror_of: Option<ExternalIssue>,
    pub created_by: Actor,
    pub created_at: i64,
    pub updated_at: i64,
    pub version: u64,
    pub change_seq: u64,
    pub description_source_bytes: Option<u64>,
    pub lead: Option<Assignment>,
    pub helpers: Vec<Assignment>,
    pub tally: Tally,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub issue: Issue,
    pub events: Vec<IssueEvent>,
    pub ended: Vec<(Assignment, EndReason)>,
}

impl Change {
    pub fn then(self, mut second: Change) -> Change {
        second.issue.version = self.issue.version;
        let mut events = self.events;
        events.append(&mut second.events);
        let mut ended = self.ended;
        ended.append(&mut second.ended);
        Change {
            issue: second.issue,
            events,
            ended,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentMove {
    Submit,
    Rework,
    Finish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonMove {
    Close,
    Cancel,
    Reopen,
    Park,
    Unpark,
}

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
    pub const MAX_DEPTH: u32 = 8;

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

    pub fn is_mirror(&self) -> bool {
        self.mirror_of.is_some()
    }

    pub fn assigned(&self) -> impl Iterator<Item = &Assignment> {
        self.lead.iter().chain(self.helpers.iter())
    }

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

    pub fn renewed(&self, base: u64) -> Result<Change, IssueRefusal> {
        self.checked(base)?;
        Ok(Change {
            issue: self.next(self.updated_at),
            events: Vec::new(),
            ended: Vec::new(),
        })
    }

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
