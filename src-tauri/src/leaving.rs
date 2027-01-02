use std::sync::mpsc;
use std::time::{Duration, Instant};

use nessa_timer::clock::os;

const SPARE: Duration = Duration::from_millis(500);

type Step = Box<dyn FnOnce(Instant) + Send>;

pub struct LastStep {
    name: &'static str,
    step: Step,
}

impl LastStep {
    pub fn new(name: &'static str, step: impl FnOnce(Instant) + Send + 'static) -> Self {
        Self {
            name,
            step: Box::new(step),
        }
    }
}

pub fn all_at_once(within: Duration, steps: Vec<LastStep>) -> Vec<&'static str> {
    let limit = os::now() + within;
    let until = limit - SPARE.min(within / 2);
    let (done, finished) = mpsc::channel();
    let mut left = Vec::new();
    for LastStep { name, step } in steps {
        let done = done.clone();
        let started = std::thread::Builder::new()
            .name(format!("nessa-leaving-{name}"))
            .spawn(move || {
                step(until);
                let _ = done.send(name);
            });
        match started {
            Ok(_) => left.push(name),
            Err(error) => {
                crate::host_log::warn(format!("quitting skipped {name}: {error}"));
            }
        }
    }
    drop(done);
    while !left.is_empty() {
        let wait = limit.saturating_duration_since(os::now());
        match finished.recv_timeout(wait) {
            Ok(name) => left.retain(|waiting| *waiting != name),
            Err(_) => break,
        }
    }
    if !left.is_empty() {
        crate::host_log::warn(format!("quitting did not wait for: {}", left.join(", ")));
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lasting(name: &'static str, lasts: Duration) -> LastStep {
        LastStep::new(name, move |_| os::sleep(lasts))
    }

    #[test]
    fn spec_hostquit_001_steps_run_beside_each_other() {
        let started = os::now();
        let left = all_at_once(
            Duration::from_secs(5),
            ["one", "two", "three"]
                .into_iter()
                .map(|name| lasting(name, Duration::from_millis(400)))
                .collect(),
        );
        assert!(left.is_empty(), "{left:?}");
        assert!(os::now() - started < Duration::from_millis(1100));
    }

    #[test]
    fn spec_hostquit_001_a_step_that_never_ends_or_breaks_does_not_hold_the_quit() {
        let started = os::now();
        let left = all_at_once(
            Duration::from_millis(200),
            vec![
                lasting("stuck", Duration::from_secs(60)),
                LastStep::new("broken", |_| panic!("a broken step")),
                LastStep::new("done", |until| assert!(until > os::now())),
            ],
        );
        assert_eq!(left, ["stuck", "broken"]);
        assert!(os::now() - started < Duration::from_secs(5));
    }
}
