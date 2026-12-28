use super::*;
use nessa_catalog::domain::BandAdapter;

fn version(text: &str) -> CliVersion {
    CliVersion::parse(text).unwrap()
}

fn band(min: &str, max: &str, enforce: bool, blocked: &[&str]) -> Band {
    Band {
        adapter: BandAdapter::Direct,
        min_cli_version: version(min),
        max_tested_cli_version: version(max),
        enforce_max_tested: enforce,
        blocked_cli_versions: blocked.iter().map(|text| version(text)).collect(),
    }
}

fn identity(inode: u64) -> FileIdentity {
    FileIdentity {
        device: 1,
        inode,
        length: 10,
        modified_nanoseconds: 5,
    }
}

fn verified(rank: CandidateRank, path: &str, text: &str) -> ProbedCandidate {
    ProbedCandidate {
        rank,
        path: PathBuf::from(path),
        probed: Probed::Verified {
            executable: PathBuf::from(path),
            identity: identity(path.len() as u64),
            version: version(text),
        },
    }
}

fn absent(rank: CandidateRank, path: &str) -> ProbedCandidate {
    ProbedCandidate {
        rank,
        path: PathBuf::from(path),
        probed: Probed::Absent,
    }
}

fn invalid(rank: CandidateRank, path: &str, reason: InvalidReason) -> ProbedCandidate {
    ProbedCandidate {
        rank,
        path: PathBuf::from(path),
        probed: Probed::Invalid(reason),
    }
}

fn standard() -> Band {
    band("1.0.0", "2.0.0", false, &["1.5.0"])
}

#[test]
fn spec_hostrt_016_process_path_rank() {
    let candidates = [
        absent(CandidateRank::LoginPath, "/login/claude"),
        verified(CandidateRank::ProcessPath, "/process/claude", "1.2.0"),
        verified(CandidateRank::Fallback, "/fallback/claude", "1.3.0"),
    ];
    let decision = decide(&candidates, false, CaptureView::Ready, Some(&standard()));
    assert_eq!(decision.state, RuntimeState::Ready);
    assert_eq!(decision.chosen, Some(1));
    let candidates = [
        verified(CandidateRank::LoginPath, "/login/claude", "1.1.0"),
        verified(CandidateRank::ProcessPath, "/process/claude", "1.2.0"),
    ];
    assert_eq!(
        decide(&candidates, false, CaptureView::Ready, Some(&standard())).chosen,
        Some(0)
    );
}

#[test]
fn spec_hostrt_001_capture_running() {
    let none = [absent(CandidateRank::Fallback, "/fallback/claude")];
    assert_eq!(
        decide(&none, false, CaptureView::InFlight, Some(&standard())).state,
        RuntimeState::Resolving
    );
    assert_eq!(
        decide(&none, false, CaptureView::Ready, Some(&standard())).state,
        RuntimeState::Missing
    );
    assert_eq!(
        decide(&none, false, CaptureView::Failed, Some(&standard())).state,
        RuntimeState::Unresolved
    );
}

#[test]
fn spec_hostrt_018_provisional_ready() {
    let candidates = [verified(
        CandidateRank::Fallback,
        "/fallback/claude",
        "1.2.0",
    )];
    let decision = decide(&candidates, false, CaptureView::InFlight, Some(&standard()));
    assert_eq!(decision.state, RuntimeState::Ready);
    assert!(decision.provisional);
    assert!(!decision.admits());
    let below = [verified(
        CandidateRank::Fallback,
        "/fallback/claude",
        "0.9.0",
    )];
    assert_eq!(
        decide(&below, false, CaptureView::InFlight, Some(&standard())).state,
        RuntimeState::Resolving
    );
}

#[test]
fn spec_hostrt_015_below_minimum_or_blocked() {
    let cases = [
        ("0.9.0", RuntimeState::Outdated),
        ("1.5.0", RuntimeState::Blocked),
        ("1.0.0", RuntimeState::Ready),
        ("2.0.0", RuntimeState::Ready),
    ];
    for (text, expected) in cases {
        let candidates = [verified(CandidateRank::LoginPath, "/login/claude", text)];
        let decision = decide(&candidates, false, CaptureView::Ready, Some(&standard()));
        assert_eq!(decision.state, expected, "{text}");
    }
}

#[test]
fn spec_hostrt_021_above_enforced_max_refused() {
    let candidates = [verified(CandidateRank::LoginPath, "/login/claude", "3.0.0")];
    assert_eq!(
        decide(
            &candidates,
            false,
            CaptureView::Ready,
            Some(&band("1.0.0", "2.0.0", true, &[]))
        )
        .state,
        RuntimeState::Blocked
    );
    assert!(decide(&candidates, false, CaptureView::Ready, Some(&standard())).admits());
    assert_eq!(Fit::of(&standard(), &version("3.0.0")), Fit::AboveTested);
}

#[test]
fn spec_hostrt_004_shadowed_by_newer() {
    let shadowed = [
        verified(CandidateRank::LoginPath, "/login/claude", "0.9.0"),
        verified(CandidateRank::Fallback, "/fallback/claude", "1.2.0"),
    ];
    let decision = decide(&shadowed, false, CaptureView::Ready, Some(&standard()));
    assert_eq!(decision.state, RuntimeState::Shadowed);
    assert_eq!((decision.chosen, decision.newer), (Some(0), Some(1)));
    assert!(!decision.admits());
    for later in [
        verified(CandidateRank::Fallback, "/fallback/claude", "0.8.0"),
        verified(CandidateRank::Fallback, "/fallback/claude", "1.5.0"),
        invalid(
            CandidateRank::Fallback,
            "/fallback/claude",
            InvalidReason::UnsafeFolder,
        ),
        absent(CandidateRank::Fallback, "/fallback/claude"),
    ] {
        let candidates = [
            verified(CandidateRank::LoginPath, "/login/claude", "0.9.0"),
            later,
        ];
        assert_eq!(
            decide(&candidates, false, CaptureView::Ready, Some(&standard())).state,
            RuntimeState::Outdated
        );
    }
}

#[test]
fn spec_hostrt_012_pin_is_the_only_candidate() {
    let candidates = [
        absent(CandidateRank::Pin, "/pinned/claude"),
        verified(CandidateRank::LoginPath, "/login/claude", "1.2.0"),
    ];
    let decision = decide(&candidates, true, CaptureView::Ready, Some(&standard()));
    assert_eq!(decision.state, RuntimeState::Invalid);
    assert_eq!(decision.invalid_reason, Some(InvalidReason::PinnedMissing));
    let pinned = [
        verified(CandidateRank::Pin, "/pinned/claude", "1.1.0"),
        verified(CandidateRank::LoginPath, "/login/claude", "1.9.0"),
    ];
    let decision = decide(&pinned, true, CaptureView::Ready, Some(&standard()));
    assert_eq!(
        (decision.state, decision.chosen),
        (RuntimeState::Ready, Some(0))
    );
    let old_pin = [
        verified(CandidateRank::Pin, "/pinned/claude", "0.1.0"),
        verified(CandidateRank::LoginPath, "/login/claude", "1.9.0"),
    ];
    assert_eq!(
        decide(&old_pin, true, CaptureView::Ready, Some(&standard())).state,
        RuntimeState::Outdated
    );
}

#[test]
fn spec_hostrt_012_unsafe_candidate_skipped() {
    let candidates = [
        invalid(
            CandidateRank::LoginPath,
            "/login/claude",
            InvalidReason::UnsafeFolder,
        ),
        verified(CandidateRank::Fallback, "/fallback/claude", "1.2.0"),
    ];
    let decision = decide(&candidates, false, CaptureView::Ready, Some(&standard()));
    assert_eq!(
        (decision.state, decision.chosen),
        (RuntimeState::Ready, Some(1))
    );
    let only = [invalid(
        CandidateRank::LoginPath,
        "/login/claude",
        InvalidReason::UnsupportedShim,
    )];
    let decision = decide(&only, false, CaptureView::Ready, Some(&standard()));
    assert_eq!(decision.state, RuntimeState::Invalid);
    assert_eq!(
        decision.invalid_reason,
        Some(InvalidReason::UnsupportedShim)
    );
}

#[test]
fn spec_hostrt_020_no_band_runs_nothing() {
    let candidates = [verified(CandidateRank::LoginPath, "/login/claude", "1.2.0")];
    assert_eq!(
        decide(&candidates, false, CaptureView::Ready, None).state,
        RuntimeState::Blocked
    );
}

#[test]
fn spec_hostrt_024_status_from_inputs() {
    let candidates = [
        verified(CandidateRank::LoginPath, "/login/claude", "0.9.0"),
        verified(CandidateRank::Fallback, "/fallback/claude", "1.2.0"),
    ];
    let band = standard();
    let decision = decide(&candidates, false, CaptureView::Ready, Some(&band));
    let status = status(StatusInputs {
        can_update: false,
        mark: UpdateMark::None,
        agent: AgentId::CLAUDE,
        generation: 7,
        candidates: &candidates,
        decision: &decision,
        rules: None,
        band: Some(&band),
        platform: Platform::Linux,
        pinned: false,
        notes: &[],
    });
    assert_eq!(status.state, RuntimeState::Shadowed);
    assert_eq!(status.path.as_deref(), Some("/login/claude"));
    assert_eq!(status.version.as_deref(), Some("0.9.0"));
    assert_eq!(status.required.as_deref(), Some("1.0.0"));
    assert_eq!(status.newer_path.as_deref(), Some("/fallback/claude"));
    assert_eq!(status.generation, 7);
}

#[test]
fn spec_runupd_025_trouble_is_told_apart_from_what_can_be_done_now() {
    use nessa_types::agents::runtimes::{RuntimeUpdateState, UpdateTrouble};
    let failed = UpdateMark::Trouble(UpdateTrouble::TimedOut);
    let (running, possible) = (
        Some(RuntimeUpdateState::Running),
        Some(RuntimeUpdateState::Possible),
    );
    for (mark, can, update, trouble) in [
        (UpdateMark::Running, false, running, None),
        (UpdateMark::Running, true, running, None),
        (failed, false, None, Some(UpdateTrouble::TimedOut)),
        (failed, true, possible, Some(UpdateTrouble::TimedOut)),
        (UpdateMark::None, false, None, None),
        (UpdateMark::None, true, possible, None),
    ] {
        assert_eq!((mark.shown(can), mark.trouble()), (update, trouble));
    }
}

#[test]
fn spec_runupd_023_only_a_program_nessa_would_start_or_one_too_old_or_blocked_updates() {
    let catalog = nessa_catalog::infrastructure::baseline().unwrap();
    let catalog = nessa_catalog::application::CatalogReader::current(&catalog);
    let rules = catalog.runtimes().agent(AgentId::CLAUDE).unwrap();
    let band = rules.bands.first().unwrap();
    let candidates = [verified(CandidateRank::LoginPath, "/login/claude", "0.9.0")];
    for (state, updates) in [
        (RuntimeState::Ready, true),
        (RuntimeState::Outdated, true),
        (RuntimeState::Blocked, true),
        (RuntimeState::Shadowed, false),
        (RuntimeState::Missing, false),
        (RuntimeState::Invalid, false),
        (RuntimeState::Unresolved, false),
        (RuntimeState::Resolving, false),
        (RuntimeState::Managed, false),
    ] {
        let decision = Decision {
            state,
            chosen: Some(0),
            ..decide(&candidates, false, CaptureView::Ready, Some(&standard()))
        };
        let plan = update_plan(&candidates, &decision, rules, band);
        assert_eq!(plan.is_some(), updates, "{state:?}");
    }
}
