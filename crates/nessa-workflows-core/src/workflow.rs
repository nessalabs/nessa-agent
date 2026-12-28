use std::collections::{HashMap, VecDeque};

use crate::route::Way;

pub const MAX_STEPS: usize = 64;
pub const MAX_LINKS: usize = 192;
pub const MAX_NAME_CHARS: usize = 80;
pub const MAX_ID_BYTES: usize = 40;
pub const MAX_WORDS_BYTES: usize = 4 * 1024;
pub const MAX_SCRIPT_BYTES: usize = 16 * 1024;
pub const MAX_CRON_BYTES: usize = 128;
pub const MAX_ZONE_BYTES: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StepId(String);

impl StepId {
    pub const PATTERN: &str = "^[A-Za-z_][A-Za-z0-9_]{0,39}$";

    pub fn new(id: impl Into<String>) -> Option<Self> {
        let id = id.into();
        let plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
        let begins = id.as_bytes().first().is_some_and(|b| !b.is_ascii_digit());
        (begins && id.len() <= MAX_ID_BYTES && id.bytes().all(plain)).then_some(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    Start,
    Script {
        code: String,
    },
    Agent {
        asked: String,
        session: Option<String>,
    },
    If {
        words: String,
        code: String,
    },
    Ask {
        question: String,
    },
    Stop,
}

impl Does {
    pub fn chooses(&self) -> bool {
        matches!(self, Self::If { .. } | Self::Ask { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Starts {
    At(u64),
    Every { cron: String, zone: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub x: i16,
    pub y: i16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub id: StepId,
    pub name: String,
    pub does: Does,
    pub place: Option<Place>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Link {
    pub from: StepId,
    pub to: StepId,
    pub way: Way,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Malformed {
    NameLength,
    StartsTooLong,
    TooManySteps,
    TooManyLinks,
    StepNameLength(StepId),
    WordsTooLong(StepId),
    ScriptTooLong(StepId),
    RepeatedStep(StepId),
    NotOneStart,
    LinkToNowhere(StepId),
    RepeatedLink { from: StepId, to: StepId },
    WrongWay(StepId),
    LeadsToTheStart(StepId),
    GoesOnAfterTheStop(StepId),
    Circle(StepId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workflow {
    name: String,
    steps: Vec<Step>,
    links: Vec<Link>,
    starts: Option<Starts>,
}

impl Workflow {
    pub fn new(name: String, steps: Vec<Step>, links: Vec<Link>) -> Result<Self, Malformed> {
        if name.trim().is_empty() || name.chars().count() > MAX_NAME_CHARS {
            return Err(Malformed::NameLength);
        }
        if steps.len() > MAX_STEPS {
            return Err(Malformed::TooManySteps);
        }
        if links.len() > MAX_LINKS {
            return Err(Malformed::TooManyLinks);
        }
        let mut at = HashMap::with_capacity(steps.len());
        for (index, step) in steps.iter().enumerate() {
            fits(step)?;
            if at.insert(&step.id, index).is_some() {
                return Err(Malformed::RepeatedStep(step.id.clone()));
            }
        }
        let starts = steps.iter().filter(|step| step.does == Does::Start);
        if starts.count() != 1 {
            return Err(Malformed::NotOneStart);
        }
        let mut after = vec![Vec::new(); steps.len()];
        let mut before = vec![0_usize; steps.len()];
        let mut seen = std::collections::HashSet::with_capacity(links.len());
        for link in &links {
            let find = |id: &StepId| {
                let found = at.get(id).copied();
                found.ok_or_else(|| Malformed::LinkToNowhere(id.clone()))
            };
            let (from, to) = (find(&link.from)?, find(&link.to)?);
            let source = &steps[from].does;
            if *source == Does::Stop {
                return Err(Malformed::GoesOnAfterTheStop(link.from.clone()));
            }
            if source.chooses() == (link.way == Way::Next) {
                return Err(Malformed::WrongWay(link.from.clone()));
            }
            if steps[to].does == Does::Start {
                return Err(Malformed::LeadsToTheStart(link.from.clone()));
            }
            if !seen.insert(link) {
                return Err(Malformed::RepeatedLink {
                    from: link.from.clone(),
                    to: link.to.clone(),
                });
            }
            after[from].push(to);
            before[to] += 1;
        }
        if let Some(index) = in_a_circle(&after, before) {
            return Err(Malformed::Circle(steps[index].id.clone()));
        }
        Ok(Self {
            name,
            steps,
            links,
            starts: None,
        })
    }

    pub fn starting(self, starts: Option<Starts>) -> Result<Self, Malformed> {
        if let Some(Starts::Every { cron, zone }) = &starts {
            if cron.len() > MAX_CRON_BYTES || zone.len() > MAX_ZONE_BYTES {
                return Err(Malformed::StartsTooLong);
            }
        }
        Ok(Self { starts, ..self })
    }

    pub fn starts(&self) -> Option<&Starts> {
        self.starts.as_ref()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn sessions(&self) -> impl Iterator<Item = &str> {
        self.steps.iter().filter_map(|step| match &step.does {
            Does::Agent { session, .. } => session.as_deref(),
            _ => None,
        })
    }

    pub fn asks_in(&self, session: &str) -> bool {
        self.sessions().any(|asked| asked == session)
    }

    pub fn links(&self) -> &[Link] {
        &self.links
    }

    pub fn step(&self, id: &StepId) -> Option<&Step> {
        self.steps.iter().find(|step| step.id == *id)
    }

    pub fn links_to<'a>(&'a self, id: &'a StepId) -> impl Iterator<Item = &'a Link> {
        self.links.iter().filter(move |link| link.to == *id)
    }

    pub fn links_from<'a>(&'a self, id: &'a StepId) -> impl Iterator<Item = &'a Link> {
        self.links.iter().filter(move |link| link.from == *id)
    }
}

fn fits(step: &Step) -> Result<(), Malformed> {
    if step.name.chars().count() > MAX_NAME_CHARS {
        return Err(Malformed::StepNameLength(step.id.clone()));
    }
    let (words, code) = match &step.does {
        Does::Start | Does::Stop => ("", ""),
        Does::Script { code } => ("", code.as_str()),
        Does::Agent { asked, .. } => (asked.as_str(), ""),
        Does::If { words, code } => (words.as_str(), code.as_str()),
        Does::Ask { question } => (question.as_str(), ""),
    };
    if words.len() > MAX_WORDS_BYTES {
        return Err(Malformed::WordsTooLong(step.id.clone()));
    }
    if code.len() > MAX_SCRIPT_BYTES {
        return Err(Malformed::ScriptTooLong(step.id.clone()));
    }
    Ok(())
}

fn in_a_circle(after: &[Vec<usize>], mut before: Vec<usize>) -> Option<usize> {
    let mut free: VecDeque<usize> = (0..before.len()).filter(|&at| before[at] == 0).collect();
    while let Some(at) = free.pop_front() {
        for &next in &after[at] {
            before[next] -= 1;
            if before[next] == 0 {
                free.push_back(next);
            }
        }
    }
    before.iter().position(|&left| left > 0)
}
