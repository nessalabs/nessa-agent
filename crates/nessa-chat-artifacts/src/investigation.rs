mod checks;
mod update;

use nessa_artifacts::domain::investigation::{FoundWords, Standing};
use serde::{de::Error as DeError, Deserialize, Deserializer, Serialize, Serializer};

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

words_of!(Part {
    Now = "now",
    Summary = "summary",
    Since = "since",
    History = "history",
    Next = "next",
    Tried = "tried",
    SecondLook = "secondLook",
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
    ($name:ident { $($kept:ident: $whole:ty,)* ; $($field:ident: $kind:ty),* $(,)? }) => {
        #[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct $name {
            $(pub $kept: $whole,)*
            $(
                #[serde(default, deserialize_with = "supplied")]
                pub $field: Option<$kind>,
            )*
        }
    };
}

given!(GivenClaim {
    id: String,
    ;
    say: String,
    because_of: Vec<String>,
    tie: Tie,
    tie_note: String,
    evidence: Vec<GivenEvidence>,
});

given!(Given {
    ;
    question: String,
    state: State,
    now: String,
    answer: String,
    summary: String,
    since: String,
    history: History,
    claims: Vec<GivenClaim>,
    drop_claims: Vec<String>,
    clear: Vec<Part>,
    ruled_out: Vec<RuledOut<GivenEvidence>>,
    ideas: Vec<Idea<GivenEvidence>>,
    not_seen: Vec<NotSeen>,
    loose_ends: Vec<String>,
    next: Next,
    tried: Tried,
    second_look: SecondLook,
    improve: Vec<Improvement>,
});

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
}

#[cfg(test)]
#[path = "../tests/investigation/record.rs"]
mod tests;
