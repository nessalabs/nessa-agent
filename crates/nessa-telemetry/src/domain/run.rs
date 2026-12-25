use std::{borrow::Cow, collections::VecDeque, fmt, time::Duration};

const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const LENGTH: usize = 12;

/// The header that carries a run's id to another service.
pub const RUN_HEADER: &str = "x-request-id";

/// How many of a run's latest steps are kept.
pub const MOST_STEPS: usize = 30;

/// Names one run, on this computer and in every service it reaches.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunId([u8; LENGTH]);

impl RunId {
    /// The id `random` makes.
    pub fn from_random(random: [u8; LENGTH]) -> Self {
        Self(random.map(|byte| LETTERS[usize::from(byte) % LETTERS.len()]))
    }

    /// The id `text` holds, when it is exactly one.
    pub fn read(text: &str) -> Option<Self> {
        let bytes: [u8; LENGTH] = text.as_bytes().try_into().ok()?;
        bytes
            .iter()
            .all(|byte| LETTERS.contains(byte))
            .then_some(Self(bytes))
    }

    /// The id as [`RUN_HEADER`] and the records carry it.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or_default()
    }

    /// The id as a person reads it, `XXXX-XXXX-XXXX`.
    pub fn code(&self) -> String {
        let id = self.as_str();
        format!("{}-{}-{}", &id[..4], &id[4..8], &id[8..])
    }
}

impl fmt::Display for RunId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl fmt::Debug for RunId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "RunId({self})")
    }
}

/// What a run was started by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StartedBy {
    /// Somebody asked and waits for the answer: the name of what they asked.
    Request(&'static str),
    /// Work nobody waits for: the name of the work.
    Work(&'static str),
}

impl StartedBy {
    /// The name of what was asked, or of the work.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Request(name) | Self::Work(name) => name,
        }
    }
}

/// One thing a run went through, and how long after its start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// What it went through.
    pub name: Cow<'static, str>,
    /// How long after the run began.
    pub after: Duration,
}

/// The latest [`MOST_STEPS`] steps of a run, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trail {
    steps: VecDeque<Step>,
    dropped: u64,
}

impl Trail {
    /// Add `step`, letting go of the oldest one when there is no room.
    pub fn push(&mut self, step: Step) {
        if self.steps.len() == MOST_STEPS {
            self.steps.pop_front();
            self.dropped += 1;
        }
        self.steps.push_back(step);
    }

    /// The steps kept, oldest first.
    pub fn steps(&self) -> impl Iterator<Item = &Step> {
        self.steps.iter()
    }

    /// How many older steps were let go of.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}

/// Where and how a run failed. Every word is the program's own.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Failure {
    part: &'static str,
    step: String,
    problem: Cow<'static, str>,
    status: Option<u16>,
}

impl Failure {
    /// `part` failed at `step` with `problem`.
    pub fn new(part: &'static str, step: &'static str, problem: &'static str) -> Self {
        Self {
            part,
            step: step.to_owned(),
            problem: problem.into(),
            status: None,
        }
    }

    /// The call `verb` to `path` of the service `part` failed with `problem`.
    /// An id in the path is told as `*` ([`route`]).
    pub fn of_call(part: &'static str, verb: &str, path: &[&str], problem: &'static str) -> Self {
        Self {
            part,
            step: route(verb, path),
            problem: problem.into(),
            status: None,
        }
    }

    /// The request `asked` was answered with the error `code`.
    pub fn of_request(asked: &str, code: &str) -> Self {
        Self {
            part: "gateway",
            step: only(asked, "."),
            problem: only(code, "").into(),
            status: None,
        }
    }

    /// The program said so at `line` of `source`, one of its modules or files.
    pub fn in_program(problem: &'static str, source: &str, line: u32) -> Self {
        Self {
            part: "program",
            step: format!("{}:{line}", only(source, ":/.-\\")),
            problem: problem.into(),
            status: None,
        }
    }

    /// The status the service answered with.
    pub fn status(mut self, status: u16) -> Self {
        self.status = Some(status);
        self
    }

    /// The part that failed, such as a service's name.
    pub fn part(&self) -> &str {
        self.part
    }
    /// What was being done.
    pub fn step(&self) -> &str {
        &self.step
    }
    /// How it failed.
    pub fn problem(&self) -> &str {
        &self.problem
    }
    /// The status the service answered with, if it answered.
    pub fn answered(&self) -> Option<u16> {
        self.status
    }
}

const MOST_NAME: usize = 200;

fn only(name: &str, and: &str) -> String {
    let whole = !name.is_empty()
        && name.len() <= MOST_NAME
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '_' || and.contains(letter));
    if whole { name } else { "unreadable" }.to_owned()
}

/// `verb` and `path` with everything that is not a plain lowercase word told
/// as `*`, so no id, code or name in a path is kept.
pub fn route(verb: &str, path: &[&str]) -> String {
    let words = path.iter().map(|part| {
        let word = !part.is_empty()
            && part.len() <= 16
            && part
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'-');
        if word {
            *part
        } else {
            "*"
        }
    });
    std::iter::once(verb)
        .chain(std::iter::once(" "))
        .chain(words.flat_map(|word| ["/", word]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_read_only_when_it_is_exactly_one() {
        let id = RunId::from_random([0, 1, 31, 32, 63, 64, 10, 20, 30, 40, 50, 255]);
        assert_eq!(RunId::read(id.as_str()), Some(id));
        assert_eq!(id.as_str(), "01Z0Z0AMY8JZ");
        assert_eq!(id.code(), "01Z0-Z0AM-Y8JZ");
        for other in [
            "",
            "01Z0Z0AMY8J",
            "01Z0Z0AMY8JZZ",
            "01z0z0amy8jz",
            "01Z0-Z0AM-Y8JZ",
            "01Z0Z0AMY8JU",
            "a private link",
        ] {
            assert_eq!(RunId::read(other), None, "{other}");
        }
    }

    #[test]
    fn a_trail_keeps_the_latest_steps_and_says_how_many_it_let_go_of() {
        let mut trail = Trail::default();
        for name in 0..MOST_STEPS + 3 {
            trail.push(Step {
                name: name.to_string().into(),
                after: Duration::ZERO,
            });
        }
        let kept: Vec<&str> = trail.steps().map(|step| step.name.as_ref()).collect();
        assert_eq!(kept.len(), MOST_STEPS);
        assert_eq!((kept[0], kept[MOST_STEPS - 1]), ("3", "32"));
        assert_eq!(trail.dropped(), 3);
    }

    #[test]
    fn spec_devrun_004_a_name_from_elsewhere_is_told_only_when_it_is_a_name() {
        let told = Failure::of_request("pages.publish", "temporarily_unavailable");
        assert_eq!(
            (told.step(), told.problem()),
            ("pages.publish", "temporarily_unavailable")
        );
        let private = Failure::of_request("open my doc", "https://nessa.page/#k");
        assert_eq!(
            (private.step(), private.problem()),
            ("unreadable", "unreadable")
        );
        let line = Failure::in_program("panicked", "crates/nessa-docs/src/lib.rs", 7);
        assert_eq!(line.step(), "crates/nessa-docs/src/lib.rs:7");
    }

    #[test]
    fn spec_devrun_004_a_route_keeps_the_words_of_a_path_and_nothing_else() {
        assert_eq!(
            route("POST", &["pages", "p_3kf9", "take-down"]),
            "POST /pages/*/take-down"
        );
        assert_eq!(
            route("GET", &["rooms", "9f86d081884c7d65", "", "Ab"]),
            "GET /rooms/*/*/*"
        );
    }
}
