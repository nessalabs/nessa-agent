use crate::{cut, may_start, Asked, Event, Run, StartAnswer, State};

fn any_state() -> State {
    let left_over = kani::any();
    match kani::any::<u8>() % 8 {
        0 => State::Starting,
        1 => State::Running,
        2 => State::Answering,
        3 => State::Stopping,
        4 => State::StillRunning,
        5 => State::Stopped { left_over },
        6 => State::Ended { left_over },
        _ => State::Failed,
    }
}

fn any_event() -> Event {
    match kani::any::<u8>() % 6 {
        0 => Event::Started,
        1 => Event::CouldNotStart,
        2 => Event::PortAnswers(kani::any()),
        3 => Event::StopAsked,
        4 => Event::DidNotEnd,
        _ => Event::Gone {
            left_over: kani::any(),
        },
    }
}

#[kani::proof]
fn proof_services_009_a_step_follows_the_chart() {
    let run = Run::saved(kani::any(), any_state());
    let (number, event) = (kani::any(), any_event());
    match run.after(number, event) {
        Some(next) => {
            assert!(number == run.number() && next.number() == number);
            assert!(!run.state().is_over() && next.state() != run.state());
            if run.state().stop_wanted() {
                assert!(
                    next.state().stop_wanted() || matches!(next.state(), State::Stopped { .. })
                );
            }
            if matches!(next.state(), State::Stopped { .. }) {
                assert!(run.state().stop_wanted());
            }
            kani::cover!(next.state().is_over());
            kani::cover!(next.state().stop_wanted());
            kani::cover!(next.state() == State::Answering);
        }
        None => {
            kani::cover!(number != run.number());
            kani::cover!(number == run.number() && run.state().is_over());
            kani::cover!(number == run.number() && !run.state().is_over());
        }
    }
}

#[kani::proof]
fn proof_services_009_only_what_is_over_starts_again() {
    let run = Run::saved(kani::any(), any_state());
    match run.again() {
        Some(next) => {
            assert!(run.state().is_over() && next.number() > run.number());
            assert!(next.state() == State::Starting);
            kani::cover!(true);
        }
        None => {
            assert!(!run.state().is_over() || run.number() == u32::MAX);
            kani::cover!(run.state().is_over());
            kani::cover!(!run.state().is_over());
        }
    }
}

#[kani::proof]
fn proof_services_009_a_returning_gateway_keeps_the_wish_to_stop() {
    let run = Run::saved(kani::any(), any_state());
    let still_runs = kani::any();
    let back = run.taken_back(still_runs);
    assert!(back.number() == run.number());
    if run.state().is_over() {
        assert!(back == run);
        kani::cover!(true);
    } else {
        assert!(back.state().is_over() != still_runs);
        assert!(!still_runs || back.state().stop_wanted() == run.state().stop_wanted());
        kani::cover!(still_runs && back.state().stop_wanted());
        kani::cover!(!still_runs);
    }
}

#[kani::proof]
fn proof_services_009_what_another_gateway_saved_is_never_undone() {
    let known = Run::saved(kani::any(), any_state());
    let saved = Run::saved(kani::any(), any_state());
    let next = known.overtaken_by(saved);
    assert!(next.number() == saved.number());
    if saved.number() != known.number() || saved.state().is_over() {
        assert!(next == saved);
        kani::cover!(saved.number() != known.number());
        kani::cover!(saved.number() == known.number());
    } else {
        assert!(next.state().is_over() == known.state().is_over());
        assert!(
            !saved.state().stop_wanted() || next.state().stop_wanted() || next.state().is_over()
        );
        kani::cover!(next == known && next != saved);
        kani::cover!(next == saved && next != known);
    }
}

#[kani::proof]
fn proof_services_009_a_start_is_for_what_does_not_run() {
    let now = kani::any::<bool>().then(any_state);
    let asked = Asked {
        now,
        same_command: kani::any(),
        others_running: kani::any(),
        chat_is_going: kani::any(),
    };
    let most = kani::any();
    let answer = may_start(asked, most);
    if answer == StartAnswer::Start {
        assert!(!asked.chat_is_going && asked.others_running < most);
        assert!(now.map_or(true, State::is_over));
    }
    if answer == StartAnswer::RunsAlready {
        assert!(asked.same_command && now.is_some_and(|state| !state.is_over()));
    }
    kani::cover!(answer == StartAnswer::Start);
    kani::cover!(answer == StartAnswer::RunsAlready);
    kani::cover!(answer == StartAnswer::AnotherCommandRuns);
    kani::cover!(answer == StartAnswer::IsStopping);
    kani::cover!(answer == StartAnswer::TooMany);
    kani::cover!(answer == StartAnswer::ChatIsGoing);
}

#[kani::proof]
fn proof_services_009_a_cut_keeps_the_newer_part() {
    let (length, limit): (u64, u64) = (kani::any(), kani::any());
    match cut(length, limit) {
        Some(skipped) => {
            assert!(length > limit && skipped <= length);
            assert!(length - skipped == limit / 2);
            kani::cover!(skipped > 0);
        }
        None => {
            assert!(length <= limit);
            kani::cover!(true);
        }
    }
}
