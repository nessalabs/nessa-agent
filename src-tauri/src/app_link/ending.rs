use std::fmt;
use std::time::Duration;

use nessa_timer::clock::Instant;
use tokio::sync::watch;

const PANICKED: i32 = 101;
const ASKED_TO_END: [i32; 5] = [1, 2, 3, 9, 15];
const PAUSES: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(5),
    Duration::from_secs(30),
];
const COUNTED_FOR: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Code(i32),
    Signal(i32),
    Unknown,
}

impl fmt::Display for How {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            How::Code(code) => write!(formatter, "code {code}"),
            How::Signal(signal) => write!(formatter, "signal {signal}"),
            How::Unknown => formatter.write_str("no reason given"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ending {
    how: How,
}

impl Ending {
    pub fn new(how: How) -> Self {
        Self { how }
    }

    pub fn how(self) -> How {
        self.how
    }

    pub fn crashed(self) -> bool {
        match self.how {
            How::Signal(signal) => !ASKED_TO_END.contains(&signal),
            How::Code(code) => code == PANICKED || code < 0,
            How::Unknown => false,
        }
    }
}

pub struct EndingTeller(watch::Sender<Option<Ending>>);

impl EndingTeller {
    pub fn ended(self, how: How) {
        self.0.send_replace(Some(Ending::new(how)));
    }
}

#[derive(Clone)]
pub struct LaunchedApp(watch::Receiver<Option<Ending>>);

impl LaunchedApp {
    pub fn followed() -> (EndingTeller, Self) {
        let (teller, ending) = watch::channel(None);
        (EndingTeller(teller), Self(ending))
    }

    pub fn not_followed() -> Self {
        Self::followed().1
    }

    pub fn is(&self, other: &Self) -> bool {
        self.0.same_channel(&other.0)
    }

    pub fn running(&self) -> bool {
        self.0.borrow().is_none() && self.0.has_changed().is_ok()
    }

    pub fn crashed(&self) -> bool {
        self.0.borrow().is_some_and(Ending::crashed)
    }

    pub async fn ending(&self) -> Option<Ending> {
        let mut ending = self.0.clone();
        let ended = ending.wait_for(Option::is_some).await.ok()?;
        *ended
    }
}

#[derive(Debug, Default)]
pub struct Restarts {
    recent: Vec<Instant>,
}

impl Restarts {
    pub fn next(&mut self, now: Instant) -> Option<Duration> {
        self.recent
            .retain(|restart| now.saturating_duration_since(*restart) < COUNTED_FOR);
        let pause = *PAUSES.get(self.recent.len())?;
        self.recent.push(now);
        Some(pause)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_panelapp_015_only_an_ending_nobody_asked_for_is_a_crash() {
        for how in [
            How::Signal(5),
            How::Signal(6),
            How::Signal(10),
            How::Signal(11),
            How::Code(101),
            How::Code(-1_073_741_819),
        ] {
            assert!(Ending::new(how).crashed(), "{how}");
        }
        for how in [
            How::Code(0),
            How::Code(1),
            How::Signal(1),
            How::Signal(2),
            How::Signal(3),
            How::Signal(9),
            How::Signal(15),
            How::Unknown,
        ] {
            assert!(!Ending::new(how).crashed(), "{how}");
        }
    }

    #[test]
    fn spec_panelapp_015_three_restarts_in_ten_minutes_and_then_it_waits() {
        let start = nessa_timer::clock::now();
        let mut restarts = Restarts::default();

        let pauses: Vec<_> = (0..4)
            .map(|second| restarts.next(start + Duration::from_secs(second)))
            .collect();

        assert_eq!(
            pauses,
            [Some(PAUSES[0]), Some(PAUSES[1]), Some(PAUSES[2]), None]
        );
        assert_eq!(restarts.next(start + COUNTED_FOR), Some(PAUSES[2]));
        assert_eq!(restarts.next(start + COUNTED_FOR * 3), Some(PAUSES[0]));
    }
}
