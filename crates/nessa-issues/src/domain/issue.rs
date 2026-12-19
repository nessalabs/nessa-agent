use super::{
    Actor, Description, ExternalIssue, IssueId, IssueNumber, Labels, Priority, ProjectId, Status,
    ThreadId, Title,
};
use nessa_issues_core::lifecycle::{
    can_add_link, next_version, IssueRosterCore, RosterTransition,
};
pub use nessa_issues_core::lifecycle::{
    AgentMove, AssignmentId, EndReason, IssueRefusal, PersonMove, Role, Tally,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub id: Option<AssignmentId>,
    pub thread: ThreadId,
    pub role: Role,
    pub started_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignmentRecord {
    pub assignment: Assignment,
    pub ended: Option<(i64, EndReason)>,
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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IssueEdit {
    pub title: Option<Title>,
    pub description: Option<Description>,
    pub priority: Option<Priority>,
    pub labels: Option<Labels>,
    pub parent: Option<Option<IssueId>>,
}

impl Issue {
    pub const MAX_EXTERNAL: usize = nessa_issues_core::lifecycle::MAX_EXTERNAL;
    pub const MAX_HELPERS: usize = nessa_issues_core::lifecycle::MAX_HELPERS;
    pub const MAX_DEPTH: u32 = nessa_issues_core::lifecycle::MAX_DEPTH;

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

    fn roster(&self) -> IssueRosterCore<ThreadId> {
        IssueRosterCore::from_parts(
            self.status,
            self.version,
            u64::try_from(self.updated_at).unwrap_or(0),
            self.lead.as_ref().map(|lead| lead.thread.clone()),
            self.helpers.iter().map(|helper| helper.thread.clone()),
        )
    }

    fn next(&self, base: u64, now: i64) -> Result<Issue, IssueRefusal> {
        let next_ver = next_version(self.version, base)?;
        let mut issue = self.clone();
        issue.version = next_ver;
        issue.updated_at = now;
        Ok(issue)
    }

    fn apply_roster_transition(
        &self,
        tr: RosterTransition<ThreadId>,
        now: i64,
        mut events: Vec<IssueEvent>,
    ) -> Change {
        let mut issue = self.clone();
        issue.status = tr.next.status;
        issue.version = tr.next.version;
        issue.updated_at = now;

        let mut ended = Vec::with_capacity(tr.ended_count());
        for (thread, role, reason) in tr.ended_all() {
            let original = match role {
                Role::Lead => issue.lead.take().filter(|a| &a.thread == thread),
                Role::Helper => issue
                    .helpers
                    .iter()
                    .position(|a| &a.thread == thread)
                    .map(|pos| issue.helpers.remove(pos)),
            };
            if let Some(assignment) = original {
                ended.push((assignment, reason));
            }
        }

        if let Some(new_lead) = tr.next.lead.as_ref() {
            if issue.lead.as_ref().map(|a| &a.thread) != Some(new_lead) {
                issue.lead = Some(Assignment {
                    id: None,
                    thread: new_lead.clone(),
                    role: Role::Lead,
                    started_at: now,
                });
            }
        } else {
            issue.lead = None;
        }

        for helper_thread in tr.next.helpers() {
            if !issue.helpers.iter().any(|a| &a.thread == helper_thread) {
                issue.helpers.push(Assignment {
                    id: None,
                    thread: helper_thread.clone(),
                    role: Role::Helper,
                    started_at: now,
                });
            }
        }

        if let Some((from, to)) = tr.status_changed {
            events.push(IssueEvent::StatusChanged { from, to });
        }

        Change {
            issue,
            events,
            ended,
        }
    }

    pub fn edit(&self, base: u64, edit: IssueEdit, now: i64) -> Result<Change, IssueRefusal> {
        let mut issue = self.next(base, now)?;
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
        Ok(Change {
            issue: self.next(base, self.updated_at)?,
            events: Vec::new(),
            ended: Vec::new(),
        })
    }

    pub fn hand_to(&self, base: u64, thread: ThreadId, now: i64) -> Result<Change, IssueRefusal> {
        let tr = self
            .roster()
            .hand_to(base, thread.clone(), u64::try_from(now).unwrap_or(0))?;
        let events = vec![IssueEvent::HandedTo {
            thread,
            from: self.lead.as_ref().map(|lead| lead.thread.clone()),
        }];
        Ok(self.apply_roster_transition(tr, now, events))
    }

    pub fn add_helper(
        &self,
        base: u64,
        thread: ThreadId,
        now: i64,
    ) -> Result<Change, IssueRefusal> {
        let tr =
            self.roster()
                .add_helper(base, thread.clone(), u64::try_from(now).unwrap_or(0))?;
        let events = vec![IssueEvent::HelperAdded { thread }];
        Ok(self.apply_roster_transition(tr, now, events))
    }

    pub fn remove_helper(
        &self,
        base: u64,
        thread: &ThreadId,
        now: i64,
    ) -> Result<Change, IssueRefusal> {
        let tr = self
            .roster()
            .remove_helper(base, thread, u64::try_from(now).unwrap_or(0))?;
        let events = vec![IssueEvent::HelperRemoved {
            thread: thread.clone(),
        }];
        Ok(self.apply_roster_transition(tr, now, events))
    }

    pub fn remove_lead(&self, base: u64, now: i64) -> Result<Change, IssueRefusal> {
        let tr = self
            .roster()
            .remove_lead(base, u64::try_from(now).unwrap_or(0))?;
        let thread = tr
            .ended_lead
            .as_ref()
            .map(|(t, _)| t.clone())
            .ok_or(IssueRefusal::NotThere)?;
        let events = vec![IssueEvent::LeadRemoved { thread }];
        Ok(self.apply_roster_transition(tr, now, events))
    }

    pub fn person_move(&self, base: u64, to: PersonMove, now: i64) -> Result<Change, IssueRefusal> {
        let tr = self
            .roster()
            .person_move(base, to, u64::try_from(now).unwrap_or(0))?;
        Ok(self.apply_roster_transition(tr, now, Vec::new()))
    }

    pub fn agent_move(&self, base: u64, to: AgentMove, now: i64) -> Result<Change, IssueRefusal> {
        let tr = self
            .roster()
            .agent_move(base, to, u64::try_from(now).unwrap_or(0))?;
        Ok(self.apply_roster_transition(tr, now, Vec::new()))
    }

    pub fn link(
        &self,
        base: u64,
        external: ExternalIssue,
        now: i64,
    ) -> Result<Change, IssueRefusal> {
        let mut issue = self.next(base, now)?;
        can_add_link(&self.external, &external)?;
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
        let mut issue = self.next(base, now)?;
        let position = self
            .external
            .iter()
            .position(|linked| linked == external)
            .ok_or(IssueRefusal::NotThere)?;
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
