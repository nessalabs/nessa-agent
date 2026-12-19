use super::GithubIssueRef;
pub use nessa_issues_core::linked_work::{
    check_state, review_of, Check, CheckState, CheckSummary, PullState, ReviewState, Roll,
    MAX_CHECKS, MAX_LINKED_ISSUES, MAX_PULLS,
};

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
        nessa_issues_core::linked_work::roll_of(self.state, self.summary)
    }

    pub fn checking(&self) -> bool {
        nessa_issues_core::linked_work::is_checking(self.state, self.summary)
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
