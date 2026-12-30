use nessa_services_core::{cut, may_start, Asked, Event, Run, StartAnswer, State};
use std::collections::BTreeSet;

const STATES: [State; 10] = [
    State::Starting,
    State::Running,
    State::Answering,
    State::Stopping,
    State::StillRunning,
    State::Stopped { left_over: false },
    State::Stopped { left_over: true },
    State::Ended { left_over: false },
    State::Ended { left_over: true },
    State::Failed,
];
const EVENTS: [Event; 8] = [
    Event::Started,
    Event::CouldNotStart,
    Event::PortAnswers(true),
    Event::PortAnswers(false),
    Event::StopAsked,
    Event::DidNotEnd,
    Event::Gone { left_over: false },
    Event::Gone { left_over: true },
];

fn name(state: State) -> &'static str {
    match state {
        State::Starting => "Starting",
        State::Running => "Running",
        State::Answering => "Answering",
        State::Stopping => "Stopping",
        State::StillRunning => "StillRunning",
        State::Stopped { .. } => "Stopped",
        State::Ended { .. } => "Ended",
        State::Failed => "Failed",
    }
}

#[test]
fn every_step_is_one_the_chart_in_the_plan_draws() {
    let plan = include_str!("../../../design/features/gateway/running-services.md");
    let chart = plan
        .split("```mermaid\nstateDiagram-v2\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("the plan draws its states");
    let drawn: BTreeSet<(String, String)> = chart
        .lines()
        .filter_map(|line| line.trim().split_once(" --> "))
        .map(|(from, to)| {
            let to = to.split(':').next().unwrap_or(to);
            (from.trim().to_owned(), to.trim().to_owned())
        })
        .filter(|(from, _)| from != "[*]")
        .collect();
    let mut taken = BTreeSet::new();
    for from in STATES {
        let run = Run::saved(3, from);
        for event in EVENTS {
            if let Some(next) = run.after(3, event) {
                taken.insert((name(from).to_owned(), name(next.state()).to_owned()));
            }
            assert_eq!(run.after(2, event), None, "an older run changed {from:?}");
        }
        if let Some(next) = run.again() {
            assert_eq!(next.number(), 4);
            taken.insert((name(from).to_owned(), name(next.state()).to_owned()));
        }
    }
    assert_eq!(taken, drawn);
}

#[test]
fn a_returning_gateway_never_starts_and_never_forgets() {
    for state in STATES {
        let run = Run::saved(1, state);
        let found = run.taken_back(true).state();
        let missing = run.taken_back(false).state();
        if state.is_over() {
            assert_eq!((found, missing), (state, state));
        } else {
            assert_eq!(found.stop_wanted(), state.stop_wanted());
            assert!(!found.is_over() && missing.is_over());
        }
    }
}

#[test]
fn what_another_gateway_saved_is_never_undone() {
    for known in STATES {
        for saved in STATES {
            let newer = Run::saved(1, known).overtaken_by(Run::saved(2, saved));
            assert_eq!(newer, Run::saved(2, saved));
            let same = Run::saved(1, known).overtaken_by(Run::saved(1, saved));
            let keeps = !saved.is_over() && (known.is_over() || !saved.stop_wanted());
            assert_eq!(same.state(), if keeps { known } else { saved });
        }
    }
}

#[test]
fn a_start_is_answered_by_what_runs() {
    let asked = |now, same_command| Asked {
        now,
        same_command,
        others_running: 7,
        chat_is_going: false,
    };
    assert_eq!(may_start(asked(None, false), 8), StartAnswer::Start);
    assert_eq!(may_start(asked(None, false), 7), StartAnswer::TooMany);
    assert_eq!(
        may_start(asked(Some(State::Running), true), 7),
        StartAnswer::RunsAlready
    );
    assert_eq!(
        may_start(asked(Some(State::Running), false), 8),
        StartAnswer::AnotherCommandRuns
    );
    assert_eq!(
        may_start(asked(Some(State::StillRunning), true), 8),
        StartAnswer::IsStopping
    );
    assert_eq!(
        may_start(
            Asked {
                chat_is_going: true,
                ..asked(None, true)
            },
            8
        ),
        StartAnswer::ChatIsGoing
    );
}

#[test]
fn a_cut_keeps_half_the_limit() {
    assert_eq!(cut(8, 8), None);
    assert_eq!(cut(9, 8), Some(5));
}
