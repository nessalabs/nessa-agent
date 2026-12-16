use super::GithubIssueRef;

pub const MAX_PULLS: usize = 10;
pub const MAX_CHECKS: usize = 50;
pub const MAX_LINKED_ISSUES: usize = super::Issue::MAX_EXTERNAL;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullState {
    Open,
    Draft,
    Merged,
    Closed,
}

impl PullState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Draft => "draft",
            Self::Merged => "merged",
            Self::Closed => "closed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Passed,
    Failed,
    Running,
    Queued,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub state: CheckState,
    pub seconds: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewState {
    None,
    Unknown,
    Commented,
    Approved,
    ChangesRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CheckSummary {
    pub any: bool,
    pub failed: bool,
    pub active: bool,
}

impl CheckSummary {
    pub fn of(states: impl IntoIterator<Item = CheckState>, whole: bool) -> Self {
        let mut summary = Self {
            active: !whole,
            ..Self::default()
        };
        for state in states {
            summary.any = true;
            match state {
                CheckState::Failed => summary.failed = true,
                CheckState::Running | CheckState::Queued => summary.active = true,
                CheckState::Passed | CheckState::Skipped => {}
            }
        }
        summary
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Roll {
    Merged,
    Failed,
    Passed,
    Running,
    NoChecks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequest {
    pub reference: GithubIssueRef,
    pub title: String,
    pub state: PullState,
    pub commits: u32,
    pub base: String,
    pub merged_by: Option<String>,
    pub conflicts: Option<bool>,
    pub reviewers: Vec<String>,
    pub review: ReviewState,
    pub checks: Vec<Check>,
    pub checks_truncated: bool,
    pub summary: CheckSummary,
}

impl PullRequest {
    pub fn roll(&self) -> Roll {
        if self.state == PullState::Merged {
            return Roll::Merged;
        }
        if self.summary.failed {
            Roll::Failed
        } else if self.summary.active {
            Roll::Running
        } else if self.summary.any {
            Roll::Passed
        } else {
            Roll::NoChecks
        }
    }

    pub fn checking(&self) -> bool {
        self.state != PullState::Merged && self.summary.active
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedIssue {
    pub reference: GithubIssueRef,
    pub title: String,
    pub closed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinkedWork {
    pub pulls: Vec<PullRequest>,
    pub issues: Vec<LinkedIssue>,
    pub truncated: bool,
}

impl LinkedWork {
    pub fn running(&self) -> bool {
        self.pulls.iter().any(PullRequest::checking)
    }
}

pub fn review_of<'a>(
    reviews: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> (Vec<String>, ReviewState) {
    let mut reviewers: Vec<String> = Vec::new();
    let mut latest: Vec<&str> = Vec::new();
    for (login, state) in reviews {
        if !matches!(
            state,
            "APPROVED" | "CHANGES_REQUESTED" | "COMMENTED" | "DISMISSED"
        ) {
            continue;
        }
        match reviewers.iter().position(|known| known == login) {
            Some(at) if state != "COMMENTED" => latest[at] = state,
            Some(_) => {}
            None => {
                reviewers.push(login.to_owned());
                latest.push(state);
            }
        }
    }
    let who = |decided: &str| -> Vec<String> {
        reviewers
            .iter()
            .zip(&latest)
            .filter(|(_, state)| **state == decided)
            .map(|(login, _)| login.clone())
            .collect()
    };
    for (decided, state) in [
        ("CHANGES_REQUESTED", ReviewState::ChangesRequested),
        ("APPROVED", ReviewState::Approved),
        ("COMMENTED", ReviewState::Commented),
    ] {
        let named = who(decided);
        if !named.is_empty() {
            return (named, state);
        }
    }
    (Vec::new(), ReviewState::None)
}

pub fn check_state(status: &str, conclusion: Option<&str>) -> CheckState {
    match (status, conclusion) {
        ("completed", Some("success" | "neutral")) => CheckState::Passed,
        ("completed", Some("skipped")) => CheckState::Skipped,
        ("completed", _) => CheckState::Failed,
        ("in_progress", _) => CheckState::Running,
        _ => CheckState::Queued,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pull(state: PullState, checks: &[CheckState]) -> PullRequest {
        PullRequest {
            reference: GithubIssueRef::parse("nessalabs/nessa-agent#1").unwrap(),
            title: "t".into(),
            state,
            commits: 1,
            base: "main".into(),
            merged_by: None,
            conflicts: None,
            reviewers: Vec::new(),
            review: ReviewState::None,
            checks: checks
                .iter()
                .map(|state| Check {
                    name: "c".into(),
                    state: *state,
                    seconds: None,
                })
                .collect(),
            checks_truncated: false,
            summary: CheckSummary::of(checks.iter().copied(), true),
        }
    }

    #[test]
    fn the_summary_comes_from_every_run_and_an_incomplete_list_never_passes() {
        use CheckState::*;
        let roll = |states: &[CheckState], whole| PullRequest {
            summary: CheckSummary::of(states.iter().copied(), whole),
            ..pull(PullState::Open, &[])
        };
        assert_eq!(roll(&[], true).roll(), Roll::NoChecks);
        assert_eq!(roll(&[Passed, Skipped], true).roll(), Roll::Passed);
        assert_eq!(roll(&[Passed, Queued], true).roll(), Roll::Running);
        assert_eq!(roll(&[Passed], false).roll(), Roll::Running);
        assert!(roll(&[Passed], false).checking());
        let failed = roll(&[Running, Failed], true);
        assert_eq!(failed.roll(), Roll::Failed);
        assert!(failed.checking());
        assert!(!roll(&[Failed], true).checking());
        let shown = PullRequest {
            summary: CheckSummary::of([Failed], true),
            ..pull(PullState::Open, &[Passed])
        };
        assert_eq!(shown.roll(), Roll::Failed);
    }

    #[test]
    fn the_roll_is_merged_then_failed_then_passed_then_running() {
        use CheckState::*;
        assert_eq!(pull(PullState::Merged, &[Failed]).roll(), Roll::Merged);
        assert_eq!(
            pull(PullState::Open, &[Running, Failed]).roll(),
            Roll::Failed
        );
        assert_eq!(
            pull(PullState::Open, &[Passed, Skipped]).roll(),
            Roll::Passed
        );
        assert_eq!(
            pull(PullState::Open, &[Passed, Queued]).roll(),
            Roll::Running
        );
        assert_eq!(pull(PullState::Draft, &[]).roll(), Roll::NoChecks);
        let work = LinkedWork {
            pulls: vec![pull(PullState::Open, &[Running])],
            ..LinkedWork::default()
        };
        assert!(work.running());
        let failed_but_running = LinkedWork {
            pulls: vec![pull(PullState::Open, &[Failed, Queued])],
            ..LinkedWork::default()
        };
        assert_eq!(failed_but_running.pulls[0].roll(), Roll::Failed);
        assert!(failed_but_running.running());
        let merged = LinkedWork {
            pulls: vec![pull(PullState::Merged, &[Running])],
            ..LinkedWork::default()
        };
        assert!(!merged.running());
    }

    #[test]
    fn a_later_review_replaces_a_reviewers_earlier_one_but_a_comment_does_not() {
        let (who, state) = review_of([
            ("codex", "CHANGES_REQUESTED"),
            ("codex", "COMMENTED"),
            ("ana", "PENDING"),
        ]);
        assert_eq!(who, vec!["codex".to_owned()]);
        assert_eq!(state, ReviewState::ChangesRequested);
        let (_, state) = review_of([("codex", "CHANGES_REQUESTED"), ("codex", "APPROVED")]);
        assert_eq!(state, ReviewState::Approved);
        let (_, state) = review_of([("codex", "COMMENTED")]);
        assert_eq!(state, ReviewState::Commented);
        let (who, state) = review_of([("alice", "COMMENTED"), ("bob", "CHANGES_REQUESTED")]);
        assert_eq!(
            (who, state),
            (vec!["bob".to_owned()], ReviewState::ChangesRequested)
        );
        let (who, state) = review_of([("alice", "DISMISSED"), ("bob", "APPROVED")]);
        assert_eq!(
            (who, state),
            (vec!["bob".to_owned()], ReviewState::Approved)
        );
        assert_eq!(review_of([("alice", "DISMISSED")]).1, ReviewState::None);
        assert_eq!(review_of([]).1, ReviewState::None);
    }

    #[test]
    fn a_check_run_reads_as_its_status_and_conclusion() {
        assert_eq!(
            check_state("completed", Some("success")),
            CheckState::Passed
        );
        assert_eq!(
            check_state("completed", Some("neutral")),
            CheckState::Passed
        );
        assert_eq!(
            check_state("completed", Some("skipped")),
            CheckState::Skipped
        );
        assert_eq!(
            check_state("completed", Some("timed_out")),
            CheckState::Failed
        );
        assert_eq!(check_state("completed", None), CheckState::Failed);
        assert_eq!(check_state("in_progress", None), CheckState::Running);
        assert_eq!(check_state("queued", None), CheckState::Queued);
        assert_eq!(check_state("waiting", None), CheckState::Queued);
    }
}
