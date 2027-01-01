mod checks;

use nessa_artifacts::domain::investigation::{FoundWords, Standing};
use serde::{de::Error as DeError, Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub const INVESTIGATION_FORMAT: &str = "nessa.investigation/1";
pub const MAX_INVESTIGATION_BYTES: usize = 512 * 1024;
pub const MAX_LINE: usize = 240;
pub const MAX_TEXT: usize = 600;
pub const MAX_QUOTE: usize = 1_000;
pub const MAX_LABEL: usize = 120;
pub const MAX_CLAIM_ID: usize = 40;
pub const MAX_PATH: usize = 4_096;
pub const MAX_URL: usize = 2_000;
pub const MAX_CLAIMS: usize = 24;
pub const MAX_EVIDENCE: usize = 8;
pub const MAX_ITEMS: usize = 12;
pub const MAX_ROWS: usize = 12;
pub const MAX_CELLS: usize = 60;

fn supplied<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    pub code: &'static str,
    pub at: String,
}

fn broken(code: &'static str, at: impl Into<String>) -> Broken {
    Broken {
        code,
        at: at.into(),
    }
}

macro_rules! words_of {
    ($name:ident { $($variant:ident = $word:literal),* $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant,)*
        }

        impl $name {
            pub const ALL: &'static [&'static str] = &[$($word),*];
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(match self {
                    $(Self::$variant => $word,)*
                })
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                match String::deserialize(deserializer)?.as_str() {
                    $($word => Ok(Self::$variant),)*
                    other => Err(DeError::unknown_variant(other, Self::ALL)),
                }
            }
        }
    };
}

words_of!(State {
    Looking = "looking",
    Found = "found",
    Likely = "likely",
    Several = "several",
    NotFound = "not_found",
});
words_of!(EvidenceKind {
    Quote = "quote",
    Absent = "absent",
    Said = "said",
});
words_of!(Tie {
    Tested = "tested",
    Read = "read",
    Guess = "guess",
});
words_of!(Touches {
    Nothing = "nothing",
    Tests = "tests",
    App = "app",
    Production = "production",
});
words_of!(Unseen {
    NoAccess = "no_access",
    NotKept = "not_kept",
    NotLookedAt = "not_looked_at",
});
words_of!(Helps {
    Everywhere = "everywhere",
    ThisProblem = "this_problem",
});
words_of!(Went {
    Ok = "ok",
    Bad = "bad",
    None = "none",
});

impl State {
    fn standing(self) -> Standing {
        match self {
            Self::Looking => Standing::Looking,
            Self::Found => Standing::Found,
            Self::Likely => Standing::Likely,
            Self::Several => Standing::Several,
            Self::NotFound => Standing::NotFound,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GivenEvidence {
    pub kind: EvidenceKind,
    pub text: String,
    #[serde(default, deserialize_with = "supplied")]
    pub path: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    pub url: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    pub shows: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LookedUp {
    pub lines: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<Found>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Found {
    pub line: usize,
    pub times: usize,
    pub before: Vec<String>,
    pub hit: String,
    pub after: Vec<String>,
}

impl From<FoundWords> for Found {
    fn from(found: FoundWords) -> Self {
        Self {
            line: found.line,
            times: found.times,
            before: found.before,
            hit: found.hit,
            after: found.after,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Evidence {
    pub kind: EvidenceKind,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shows: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looked_up: Option<LookedUp>,
    #[serde(skip)]
    pub(crate) before: Option<LookedUp>,
}

impl Evidence {
    pub(crate) fn is_waiting(&self) -> bool {
        self.path.is_some() && self.looked_up.is_none()
    }

    pub(crate) fn settle(&mut self, looked_up: LookedUp) {
        self.looked_up = Some(looked_up);
        self.before = None;
    }

    pub(crate) fn keep_what_was_found(&mut self) -> bool {
        self.looked_up = self.before.take();
        self.looked_up.is_some()
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    rename_all = "camelCase",
    deny_unknown_fields,
    bound(deserialize = "E: Deserialize<'de>")
)]
pub struct Claim<E> {
    pub id: String,
    pub say: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub because_of: Vec<String>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub tie: Option<Tie>,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub tie_note: Option<String>,
    pub evidence: Vec<E>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    rename_all = "camelCase",
    deny_unknown_fields,
    bound(deserialize = "E: Deserialize<'de>")
)]
pub struct RuledOut<E> {
    pub say: String,
    pub why: String,
    #[serde(default = "Vec::new", skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<E>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    rename_all = "camelCase",
    deny_unknown_fields,
    bound(deserialize = "E: Deserialize<'de>")
)]
pub struct Idea<E> {
    pub say: String,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub would_settle: Option<String>,
    #[serde(default = "Vec::new", skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<E>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cell {
    pub went: Went,
    pub label: String,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub url: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Row {
    pub name: String,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct History {
    pub title: String,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotSeen {
    pub what: String,
    pub why: Unseen,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub matters: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Next {
    #[serde(rename = "do")]
    pub step: String,
    pub touches: Touches,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tried {
    pub say: String,
    pub held: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Correction {
    pub before: String,
    pub why: String,
    #[serde(
        default,
        deserialize_with = "supplied",
        skip_serializing_if = "Option::is_none"
    )]
    pub claim: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecondLook {
    pub corrections: Vec<Correction>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Improvement {
    pub say: String,
    pub helps: Helps,
}

macro_rules! given {
    ($($field:ident: $kind:ty),* $(,)?) => {
        #[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct Given {
            $(
                #[serde(default, deserialize_with = "supplied")]
                pub $field: Option<$kind>,
            )*
        }
    };
}

given! {
    question: String,
    state: State,
    now: String,
    answer: String,
    summary: String,
    since: String,
    history: History,
    claims: Vec<Claim<GivenEvidence>>,
    drop_claims: Vec<String>,
    ruled_out: Vec<RuledOut<GivenEvidence>>,
    ideas: Vec<Idea<GivenEvidence>>,
    not_seen: Vec<NotSeen>,
    loose_ends: Vec<String>,
    next: Next,
    tried: Tried,
    second_look: SecondLook,
    improve: Vec<Improvement>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Investigation {
    pub format: String,
    pub question: String,
    pub state: State,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<History>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<Claim<Evidence>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ruled_out: Vec<RuledOut<Evidence>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ideas: Vec<Idea<Evidence>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_seen: Vec<NotSeen>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loose_ends: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<Next>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tried: Option<Tried>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_look: Option<SecondLook>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub improve: Vec<Improvement>,
}

type Known = HashMap<(EvidenceKind, String, String), Evidence>;

fn inside(path: &str, folder: Option<&Path>) -> String {
    let path = Path::new(path.trim());
    let path = folder
        .and_then(|folder| path.strip_prefix(folder).ok())
        .unwrap_or(path);
    path.strip_prefix(".")
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

impl Investigation {
    pub fn asked(question: String) -> Self {
        Self {
            format: INVESTIGATION_FORMAT.to_owned(),
            question,
            state: State::Looking,
            now: None,
            answer: None,
            summary: None,
            since: None,
            history: None,
            claims: Vec::new(),
            ruled_out: Vec::new(),
            ideas: Vec::new(),
            not_seen: Vec::new(),
            loose_ends: Vec::new(),
            next: None,
            tried: None,
            second_look: None,
            improve: Vec::new(),
        }
    }

    pub fn read(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(bytes)
            .ok()
            .filter(|read| read.format == INVESTIGATION_FORMAT)
    }

    fn said(&self) -> Vec<(String, String, Vec<String>, Option<Tie>)> {
        self.claims
            .iter()
            .map(|claim| {
                (
                    claim.id.clone(),
                    claim.say.clone(),
                    claim.because_of.clone(),
                    claim.tie,
                )
            })
            .collect()
    }

    fn rests_on(&self) -> HashSet<(String, EvidenceKind, String, String)> {
        self.claims
            .iter()
            .flat_map(|claim| {
                claim.evidence.iter().filter_map(|one| {
                    let path = one.path.clone()?;
                    Some((claim.id.clone(), one.kind, one.text.clone(), path))
                })
            })
            .collect()
    }

    fn known(&self) -> Known {
        self.evidence()
            .filter_map(|(_, evidence)| {
                let path = evidence.path.clone()?;
                evidence.looked_up.as_ref()?;
                Some((
                    (evidence.kind, evidence.text.clone(), path),
                    evidence.clone(),
                ))
            })
            .collect()
    }

    pub fn evidence(&self) -> impl Iterator<Item = (String, &Evidence)> {
        let claims = self.claims.iter().flat_map(|claim| {
            let place = move |at| format!("claims.{}.evidence.{at}", claim.id);
            claim
                .evidence
                .iter()
                .enumerate()
                .map(move |(at, one)| (place(at), one))
        });
        let ruled_out = self.ruled_out.iter().enumerate().flat_map(|(item, ruled)| {
            let place = move |at| format!("ruledOut.{item}.evidence.{at}");
            ruled
                .evidence
                .iter()
                .enumerate()
                .map(move |(at, one)| (place(at), one))
        });
        let ideas = self.ideas.iter().enumerate().flat_map(|(item, idea)| {
            let place = move |at| format!("ideas.{item}.evidence.{at}");
            idea.evidence
                .iter()
                .enumerate()
                .map(move |(at, one)| (place(at), one))
        });
        claims.chain(ruled_out).chain(ideas)
    }

    pub(crate) fn evidence_mut(&mut self) -> impl Iterator<Item = &mut Evidence> {
        let claims = self.claims.iter_mut().flat_map(|claim| &mut claim.evidence);
        let ruled_out = self
            .ruled_out
            .iter_mut()
            .flat_map(|ruled| &mut ruled.evidence);
        let ideas = self.ideas.iter_mut().flat_map(|idea| &mut idea.evidence);
        claims.chain(ruled_out).chain(ideas)
    }

    pub fn with(mut self, given: Given, folder: Option<&Path>) -> Result<Self, Broken> {
        let known = self.known();
        let keep = |given: Vec<GivenEvidence>| -> Vec<Evidence> {
            given
                .into_iter()
                .map(|given| {
                    let path = given.path.map(|path| inside(&path, folder));
                    let before = path.as_ref().and_then(|path| {
                        let same = (given.kind, given.text.clone(), path.clone());
                        known.get(&same)?.looked_up.clone()
                    });
                    Evidence {
                        kind: given.kind,
                        text: given.text,
                        path,
                        url: given.url,
                        shows: given.shows,
                        looked_up: None,
                        before,
                    }
                })
                .collect()
        };
        let new_answer = given.answer.is_some() && given.answer != self.answer;
        if let Some(state) = given.state {
            self.state = state;
            if state != State::Looking {
                self.now = None;
            }
        }
        let answers = self.state.standing().answers();
        let answer_changed = new_answer || (!answers && self.answer.is_some());
        if answer_changed {
            self.answer = None;
            self.summary = None;
            self.next = None;
        }
        if given.now.is_some() && self.state != State::Looking {
            return Err(broken("now_only_while_looking", "now"));
        }
        if let Some(question) = given.question {
            self.question = question;
        }
        self.now = given.now.or(self.now);
        self.answer = given.answer.or(self.answer);
        self.summary = given.summary.or(self.summary);
        self.since = given.since.or(self.since);
        self.history = given.history.or(self.history);
        self.next = given.next.or(self.next);
        let said = self.said();
        let rested_on = self.rests_on();
        for id in given.drop_claims.unwrap_or_default() {
            let before = self.claims.len();
            self.claims.retain(|claim| claim.id != id);
            if self.claims.len() == before {
                return Err(broken("unknown_claim", format!("dropClaims.{id}")));
            }
        }
        let mut told = HashSet::new();
        for claim in given.claims.unwrap_or_default() {
            if !told.insert(claim.id.clone()) {
                return Err(broken("claim_twice", format!("claims.{}", claim.id)));
            }
            let claim = Claim {
                id: claim.id,
                say: claim.say,
                because_of: claim.because_of,
                tie: claim.tie,
                tie_note: claim.tie_note,
                evidence: keep(claim.evidence),
            };
            match self.claims.iter_mut().find(|kept| kept.id == claim.id) {
                Some(kept) => *kept = claim,
                None => self.claims.push(claim),
            }
        }
        let claims_changed = said != self.said() || !rested_on.is_subset(&self.rests_on());
        if answer_changed || claims_changed {
            self.tried = None;
            self.second_look = None;
        }
        self.tried = given.tried.or(self.tried);
        self.second_look = given.second_look.or(self.second_look);
        if let Some(ruled_out) = given.ruled_out {
            self.ruled_out = ruled_out
                .into_iter()
                .map(|ruled| RuledOut {
                    say: ruled.say,
                    why: ruled.why,
                    evidence: keep(ruled.evidence),
                })
                .collect();
        }
        if let Some(ideas) = given.ideas {
            self.ideas = ideas
                .into_iter()
                .map(|idea| Idea {
                    say: idea.say,
                    would_settle: idea.would_settle,
                    evidence: keep(idea.evidence),
                })
                .collect();
        }
        self.not_seen = given.not_seen.unwrap_or(self.not_seen);
        self.loose_ends = given.loose_ends.unwrap_or(self.loose_ends);
        self.improve = given.improve.unwrap_or(self.improve);
        self.holds()?;
        Ok(self)
    }
}

#[cfg(test)]
#[path = "../tests/investigation/record.rs"]
mod tests;
