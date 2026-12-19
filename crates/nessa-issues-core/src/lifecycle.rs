//! Pure issue lifecycle, lead/helper exclusion, closed-has-nobody, and link-budget decisions.

use crate::values::Status;

pub const MAX_EXTERNAL: usize = 16;
pub const MAX_HELPERS: usize = 16;
pub const MAX_DEPTH: u32 = crate::tree::MAX_DEPTH;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum EndReason {
    HandedOff,
    Removed,
    Closed,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum AgentMove {
    Submit,
    Rework,
    Finish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum PersonMove {
    Close,
    Cancel,
    Reopen,
    Park,
    Unpark,
}

/// Checks optimistic concurrency version and returns the next strictly-greater version.
/// Refuses writes if `base != current` or if `current == u64::MAX` (preventing overflow).
pub fn next_version(current: u64, base: u64) -> Result<u64, IssueRefusal> {
    if base != current {
        return Err(IssueRefusal::Stale);
    }
    current.checked_add(1).ok_or(IssueRefusal::Stale)
}

/// Pure status transition for a person move.
pub fn person_move_target(status: Status, to: PersonMove) -> Result<Status, IssueRefusal> {
    match (to, status) {
        (PersonMove::Close, s) if !s.is_closed() => Ok(Status::Done),
        (PersonMove::Cancel, s) if !s.is_closed() => Ok(Status::Canceled),
        (PersonMove::Reopen, s) if s.is_closed() => Ok(Status::Todo),
        (PersonMove::Park, Status::Todo) => Ok(Status::Backlog),
        (PersonMove::Unpark, Status::Backlog) => Ok(Status::Todo),
        _ => Err(IssueRefusal::StatusMove),
    }
}

/// Pure status transition for an agent move (requires open status).
pub fn agent_move_target(status: Status, to: AgentMove) -> Result<Status, IssueRefusal> {
    if status.is_closed() {
        return Err(IssueRefusal::Closed);
    }
    match (to, status) {
        (AgentMove::Submit, Status::Working) => Ok(Status::Review),
        (AgentMove::Rework, Status::Review) => Ok(Status::Working),
        (AgentMove::Finish, Status::Review | Status::Working) => Ok(Status::Done),
        _ => Err(IssueRefusal::StatusMove),
    }
}

/// Pure sequence of person moves to align a local mirrored issue's status with its provider.
pub fn provider_moves(local: Status, provider: Status) -> Vec<PersonMove> {
    match (local.is_closed(), provider) {
        (false, Status::Done) => vec![PersonMove::Close],
        (false, Status::Canceled) => vec![PersonMove::Cancel],
        (true, Status::Done) if local == Status::Canceled => {
            vec![PersonMove::Reopen, PersonMove::Close]
        }
        (true, Status::Canceled) if local == Status::Done => {
            vec![PersonMove::Reopen, PersonMove::Cancel]
        }
        (true, Status::Backlog) => vec![PersonMove::Reopen, PersonMove::Park],
        (true, status) if !status.is_closed() => vec![PersonMove::Reopen],
        (false, Status::Backlog) if local == Status::Todo => vec![PersonMove::Park],
        (false, Status::Todo | Status::Working | Status::Review) if local == Status::Backlog => {
            vec![PersonMove::Unpark]
        }
        _ => Vec::new(),
    }
}

/// Initial local status when opening an issue mirrored from a provider.
pub fn provider_opening_status(provider: Status) -> Status {
    match provider {
        Status::Working | Status::Review => Status::Todo,
        status => status,
    }
}

/// Pure external-link budget and uniqueness check.
pub fn can_add_link<E: PartialEq>(existing: &[E], candidate: &E) -> Result<(), IssueRefusal> {
    if existing.iter().any(|item| item == candidate) {
        return Err(IssueRefusal::AlreadyThere);
    }
    if existing.len() >= MAX_EXTERNAL {
        return Err(IssueRefusal::TooManyLinks);
    }
    Ok(())
}

/// Generic-core issue roster and lifecycle state machine with stack-allocated helper storage.
///
/// Parameterized by thread ID `T` and helper capacity `CAP` (default `MAX_HELPERS`) so callers
/// use concrete `ThreadId` while Kani proofs verify exhaustively with zero heap allocations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueRosterCore<T, const CAP: usize = MAX_HELPERS> {
    pub status: Status,
    pub version: u64,
    pub updated_at: u64,
    pub lead: Option<T>,
    helpers: [Option<T>; CAP],
    helper_len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterTransition<T, const CAP: usize = MAX_HELPERS> {
    pub next: IssueRosterCore<T, CAP>,
    pub status_changed: Option<(Status, Status)>,
    pub ended_lead: Option<(T, EndReason)>,
    ended_helpers: [Option<(T, EndReason)>; CAP],
    ended_helper_len: usize,
}

impl<T, const CAP: usize> RosterTransition<T, CAP> {
    pub fn ended_helpers(&self) -> impl Iterator<Item = &(T, EndReason)> {
        self.ended_helpers[..self.ended_helper_len]
            .iter()
            .filter_map(Option::as_ref)
    }

    pub fn ended_count(&self) -> usize {
        usize::from(self.ended_lead.is_some()) + self.ended_helper_len
    }

    pub fn ended_all(&self) -> impl Iterator<Item = (&T, Role, EndReason)> {
        self.ended_lead
            .iter()
            .map(|(t, r)| (t, Role::Lead, *r))
            .chain(self.ended_helpers().map(|(t, r)| (t, Role::Helper, *r)))
    }
}

impl<T: Clone + PartialEq, const CAP: usize> IssueRosterCore<T, CAP> {
    pub fn new(status: Status, version: u64, updated_at: u64, lead: Option<T>) -> Self {
        Self {
            status,
            version,
            updated_at,
            lead,
            helpers: [const { None }; CAP],
            helper_len: 0,
        }
    }

    pub fn from_parts(
        status: Status,
        version: u64,
        updated_at: u64,
        lead: Option<T>,
        helpers_iter: impl IntoIterator<Item = T>,
    ) -> Self {
        let mut roster = Self::new(status, version, updated_at, lead);
        for helper in helpers_iter {
            if roster.helper_len < CAP {
                roster.helpers[roster.helper_len] = Some(helper);
                roster.helper_len += 1;
            }
        }
        roster
    }

    pub fn helper_len(&self) -> usize {
        self.helper_len
    }

    pub fn helpers(&self) -> impl Iterator<Item = &T> {
        self.helpers[..self.helper_len]
            .iter()
            .filter_map(Option::as_ref)
    }

    pub fn has_helper(&self, thread: &T) -> bool {
        let mut i = 0;
        while i < self.helper_len {
            if self.helpers[i].as_ref() == Some(thread) {
                return true;
            }
            i += 1;
        }
        false
    }

    fn helper_position(&self, thread: &T) -> Option<usize> {
        let mut i = 0;
        while i < self.helper_len {
            if self.helpers[i].as_ref() == Some(thread) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    fn remove_helper_at(&mut self, pos: usize) -> Option<T> {
        if pos >= self.helper_len {
            return None;
        }
        let removed = self.helpers[pos].take();
        let mut i = pos;
        while i + 1 < self.helper_len {
            self.helpers[i] = self.helpers[i + 1].take();
            i += 1;
        }
        self.helper_len -= 1;
        removed
    }

    /// Core invariants:
    /// 1. A closed issue has no lead and no helpers.
    /// 2. Helpers never exceed `CAP` (and `MAX_HELPERS`).
    /// 3. Lead is never also a helper (`lead != helper`).
    /// 4. Helpers are pairwise distinct and tightly packed in `0..helper_len`.
    pub fn invariants_hold(&self) -> bool {
        if self.helper_len > CAP || self.helper_len > MAX_HELPERS {
            return false;
        }
        if self.status.is_closed() && (self.lead.is_some() || self.helper_len > 0) {
            return false;
        }
        let mut i = 0;
        while i < self.helper_len {
            let Some(a) = &self.helpers[i] else {
                return false;
            };
            if self.lead.as_ref() == Some(a) {
                return false;
            }
            let mut j = i + 1;
            while j < self.helper_len {
                if self.helpers[j].as_ref() == Some(a) {
                    return false;
                }
                j += 1;
            }
            i += 1;
        }
        true
    }

    pub fn role_of(&self, thread: &T) -> Option<Role> {
        if self.lead.as_ref() == Some(thread) {
            return Some(Role::Lead);
        }
        if self.has_helper(thread) {
            return Some(Role::Helper);
        }
        None
    }

    fn checked_next(&self, base: u64, now: u64) -> Result<Self, IssueRefusal> {
        let next_ver = next_version(self.version, base)?;
        let mut next = self.clone();
        next.version = next_ver;
        next.updated_at = now;
        Ok(next)
    }

    fn open_next(&self, base: u64, now: u64) -> Result<Self, IssueRefusal> {
        let next = self.checked_next(base, now)?;
        if self.status.is_closed() {
            return Err(IssueRefusal::Closed);
        }
        Ok(next)
    }

    pub fn hand_to(
        &self,
        base: u64,
        thread: T,
        now: u64,
    ) -> Result<RosterTransition<T, CAP>, IssueRefusal> {
        let mut next = self.open_next(base, now)?;
        if self.lead.as_ref() == Some(&thread) {
            return Err(IssueRefusal::AlreadyThere);
        }
        let ended_lead = next.lead.take().map(|old| (old, EndReason::HandedOff));
        let mut ended_helpers = [const { None }; CAP];
        let mut ended_helper_len = 0;
        if let Some(pos) = next.helper_position(&thread) {
            if let Some(promoted) = next.remove_helper_at(pos) {
                ended_helpers[0] = Some((promoted, EndReason::HandedOff));
                ended_helper_len = 1;
            }
        }
        next.lead = Some(thread);
        let status_changed = if matches!(self.status, Status::Todo | Status::Backlog) {
            next.status = Status::Working;
            Some((self.status, Status::Working))
        } else {
            None
        };
        Ok(RosterTransition {
            next,
            status_changed,
            ended_lead,
            ended_helpers,
            ended_helper_len,
        })
    }

    pub fn add_helper(
        &self,
        base: u64,
        thread: T,
        now: u64,
    ) -> Result<RosterTransition<T, CAP>, IssueRefusal> {
        let mut next = self.open_next(base, now)?;
        if self.role_of(&thread).is_some() {
            return Err(IssueRefusal::AlreadyThere);
        }
        if self.helper_len >= CAP || self.helper_len >= MAX_HELPERS {
            return Err(IssueRefusal::TooManyHelpers);
        }
        next.helpers[next.helper_len] = Some(thread);
        next.helper_len += 1;
        Ok(RosterTransition {
            next,
            status_changed: None,
            ended_lead: None,
            ended_helpers: [const { None }; CAP],
            ended_helper_len: 0,
        })
    }

    pub fn remove_helper(
        &self,
        base: u64,
        thread: &T,
        now: u64,
    ) -> Result<RosterTransition<T, CAP>, IssueRefusal> {
        let mut next = self.checked_next(base, now)?;
        let pos = self.helper_position(thread).ok_or(IssueRefusal::NotThere)?;
        let removed = next.remove_helper_at(pos).ok_or(IssueRefusal::NotThere)?;
        let mut ended_helpers = [const { None }; CAP];
        ended_helpers[0] = Some((removed, EndReason::Removed));
        Ok(RosterTransition {
            next,
            status_changed: None,
            ended_lead: None,
            ended_helpers,
            ended_helper_len: 1,
        })
    }

    pub fn remove_lead(
        &self,
        base: u64,
        now: u64,
    ) -> Result<RosterTransition<T, CAP>, IssueRefusal> {
        let mut next = self.open_next(base, now)?;
        let old_lead = next.lead.take().ok_or(IssueRefusal::NotThere)?;
        let status_changed = if matches!(self.status, Status::Working | Status::Review) {
            next.status = Status::Todo;
            Some((self.status, Status::Todo))
        } else {
            None
        };
        Ok(RosterTransition {
            next,
            status_changed,
            ended_lead: Some((old_lead, EndReason::Removed)),
            ended_helpers: [const { None }; CAP],
            ended_helper_len: 0,
        })
    }

    pub fn person_move(
        &self,
        base: u64,
        to: PersonMove,
        now: u64,
    ) -> Result<RosterTransition<T, CAP>, IssueRefusal> {
        let next = self.checked_next(base, now)?;
        let target = person_move_target(self.status, to)?;
        Ok(self.apply_status_move(next, target))
    }

    pub fn agent_move(
        &self,
        base: u64,
        to: AgentMove,
        now: u64,
    ) -> Result<RosterTransition<T, CAP>, IssueRefusal> {
        let next = self.open_next(base, now)?;
        let target = agent_move_target(self.status, to)?;
        Ok(self.apply_status_move(next, target))
    }

    fn apply_status_move(&self, mut next: Self, target: Status) -> RosterTransition<T, CAP> {
        next.status = target;
        let mut ended_lead = None;
        let mut ended_helpers = [const { None }; CAP];
        let mut ended_helper_len = 0;
        if target.is_closed() {
            ended_lead = next.lead.take().map(|lead| (lead, EndReason::Closed));
            let mut i = 0;
            while i < next.helper_len {
                if let Some(helper) = next.helpers[i].take() {
                    ended_helpers[ended_helper_len] = Some((helper, EndReason::Closed));
                    ended_helper_len += 1;
                }
                i += 1;
            }
            next.helper_len = 0;
        }
        RosterTransition {
            next,
            status_changed: Some((self.status, target)),
            ended_lead,
            ended_helpers,
            ended_helper_len,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_roster() -> IssueRosterCore<u8> {
        IssueRosterCore::new(Status::Todo, 0, 0, None)
    }

    #[test]
    fn version_at_u64_max_refuses_writes_without_overflow() {
        let mut r = open_roster();
        r.version = u64::MAX;
        assert_eq!(r.hand_to(u64::MAX, 1, 10), Err(IssueRefusal::Stale));
        assert_eq!(r.add_helper(u64::MAX, 1, 10), Err(IssueRefusal::Stale));
        assert_eq!(
            r.person_move(u64::MAX, PersonMove::Close, 10),
            Err(IssueRefusal::Stale)
        );
    }

    #[test]
    fn promoting_helper_to_lead_maintains_exclusion() {
        let r = open_roster().hand_to(0, 1, 1).unwrap().next;
        let r = r.add_helper(1, 2, 2).unwrap().next;
        let tr = r.hand_to(2, 2, 3).unwrap();
        assert!(tr.next.invariants_hold());
        assert_eq!(tr.next.lead, Some(2));
        assert_eq!(tr.next.helper_len(), 0);
        assert_eq!(tr.ended_count(), 2);
    }

    #[test]
    fn closing_clears_lead_and_helpers() {
        let r = open_roster().hand_to(0, 1, 1).unwrap().next;
        let r = r.add_helper(1, 2, 2).unwrap().next;
        let tr = r.person_move(2, PersonMove::Close, 3).unwrap();
        assert!(tr.next.invariants_hold());
        assert_eq!(tr.next.status, Status::Done);
        assert_eq!(tr.next.lead, None);
        assert_eq!(tr.next.helper_len(), 0);
        assert_eq!(tr.ended_count(), 2);
    }
}
