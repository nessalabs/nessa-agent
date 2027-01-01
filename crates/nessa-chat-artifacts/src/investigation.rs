use nessa_artifacts::domain::investigation::{
    causes_itself, FoundWords, Standing, StandingFacts, StandingRefusal,
};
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
}

impl Evidence {
    pub(crate) fn is_waiting(&self) -> bool {
        self.path.is_some() && self.looked_up.is_none()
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
                    let looked_up = path.as_ref().and_then(|path| {
                        let same = (given.kind, given.text.clone(), path.clone());
                        known.get(&same)?.looked_up.clone()
                    });
                    Evidence {
                        kind: given.kind,
                        text: given.text,
                        path,
                        url: given.url,
                        shows: given.shows,
                        looked_up,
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
        if new_answer || !answers {
            self.tried = None;
            self.second_look = None;
        }
        if !answers {
            self.answer = None;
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
        self.tried = given.tried.or(self.tried);
        self.second_look = given.second_look.or(self.second_look);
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

    fn holds(&self) -> Result<(), Broken> {
        words(&self.question, MAX_LINE, "question")?;
        maybe(&self.now, MAX_LINE, "now")?;
        maybe(&self.answer, MAX_LINE, "answer")?;
        maybe(&self.summary, MAX_TEXT, "summary")?;
        maybe(&self.since, MAX_LABEL, "since")?;
        self.history_holds()?;
        self.claims_hold()?;
        few(&self.ruled_out, MAX_ITEMS, "ruledOut")?;
        for (item, ruled) in self.ruled_out.iter().enumerate() {
            words(&ruled.say, MAX_LINE, format!("ruledOut.{item}.say"))?;
            words(&ruled.why, MAX_TEXT, format!("ruledOut.{item}.why"))?;
            few(
                &ruled.evidence,
                MAX_EVIDENCE,
                format!("ruledOut.{item}.evidence"),
            )?;
        }
        few(&self.ideas, MAX_ITEMS, "ideas")?;
        for (item, idea) in self.ideas.iter().enumerate() {
            words(&idea.say, MAX_LINE, format!("ideas.{item}.say"))?;
            maybe(
                &idea.would_settle,
                MAX_TEXT,
                format!("ideas.{item}.wouldSettle"),
            )?;
            few(
                &idea.evidence,
                MAX_EVIDENCE,
                format!("ideas.{item}.evidence"),
            )?;
        }
        for (at, evidence) in self.evidence() {
            evidence_holds(evidence, &at)?;
        }
        few(&self.not_seen, MAX_ITEMS, "notSeen")?;
        for (item, unseen) in self.not_seen.iter().enumerate() {
            words(&unseen.what, MAX_LINE, format!("notSeen.{item}.what"))?;
            maybe(&unseen.matters, MAX_TEXT, format!("notSeen.{item}.matters"))?;
        }
        few(&self.loose_ends, MAX_ITEMS, "looseEnds")?;
        for (item, end) in self.loose_ends.iter().enumerate() {
            words(end, MAX_TEXT, format!("looseEnds.{item}"))?;
        }
        if let Some(next) = &self.next {
            words(&next.step, MAX_TEXT, "next.do")?;
        }
        if let Some(tried) = &self.tried {
            words(&tried.say, MAX_TEXT, "tried.say")?;
        }
        if let Some(second) = &self.second_look {
            few(&second.corrections, MAX_ITEMS, "secondLook.corrections")?;
            for (item, fix) in second.corrections.iter().enumerate() {
                let at = format!("secondLook.corrections.{item}");
                words(&fix.before, MAX_TEXT, format!("{at}.before"))?;
                words(&fix.why, MAX_TEXT, format!("{at}.why"))?;
                if let Some(claim) = &fix.claim {
                    if !self.claims.iter().any(|known| &known.id == claim) {
                        return Err(broken("unknown_claim", format!("{at}.claim")));
                    }
                }
            }
        }
        few(&self.improve, MAX_ITEMS, "improve")?;
        for (item, better) in self.improve.iter().enumerate() {
            words(&better.say, MAX_TEXT, format!("improve.{item}.say"))?;
        }
        let facts = StandingFacts {
            has_answer: self.answer.is_some(),
            has_claim: !self.claims.is_empty(),
            tried: self.tried.as_ref().map(|tried| tried.held),
        };
        self.state
            .standing()
            .admits(facts)
            .map_err(|refusal| match refusal {
                StandingRefusal::AnswerNeeded => broken("answer_needed", "answer"),
                StandingRefusal::AnswerTooSoon => broken("answer_too_soon", "answer"),
                StandingRefusal::ClaimNeeded => broken("claim_needed", "claims"),
                StandingRefusal::TriedAndDidNotHold => broken("tried_and_did_not_hold", "state"),
            })
    }

    fn history_holds(&self) -> Result<(), Broken> {
        let Some(history) = &self.history else {
            return Ok(());
        };
        words(&history.title, MAX_LABEL, "history.title")?;
        some(&history.rows, MAX_ROWS, "history.rows")?;
        for (item, row) in history.rows.iter().enumerate() {
            let at = format!("history.rows.{item}");
            words(&row.name, MAX_LABEL, format!("{at}.name"))?;
            some(&row.cells, MAX_CELLS, format!("{at}.cells"))?;
            for (cell_at, cell) in row.cells.iter().enumerate() {
                words(
                    &cell.label,
                    MAX_LABEL,
                    format!("{at}.cells.{cell_at}.label"),
                )?;
                link(&cell.url, format!("{at}.cells.{cell_at}.url"))?;
            }
        }
        Ok(())
    }

    fn claims_hold(&self) -> Result<(), Broken> {
        few(&self.claims, MAX_CLAIMS, "claims")?;
        let places: HashMap<&str, usize> = self
            .claims
            .iter()
            .enumerate()
            .map(|(at, claim)| (claim.id.as_str(), at))
            .collect();
        let mut causes = Vec::with_capacity(self.claims.len());
        for claim in &self.claims {
            let at = format!("claims.{}", claim.id);
            words(&claim.id, MAX_CLAIM_ID, "claims.id")?;
            words(&claim.say, MAX_LINE, format!("{at}.say"))?;
            maybe(&claim.tie_note, MAX_TEXT, format!("{at}.tieNote"))?;
            few(&claim.because_of, MAX_CLAIMS, format!("{at}.becauseOf"))?;
            if claim.evidence.is_empty() {
                return Err(broken("evidence_needed", format!("{at}.evidence")));
            }
            few(&claim.evidence, MAX_EVIDENCE, format!("{at}.evidence"))?;
            let mut because = Vec::with_capacity(claim.because_of.len());
            for cause in &claim.because_of {
                let place = places
                    .get(cause.as_str())
                    .ok_or_else(|| broken("unknown_claim", format!("{at}.becauseOf.{cause}")))?;
                because.push(*place);
            }
            causes.push(because);
        }
        match causes_itself(&causes) {
            Some(claim) => Err(broken(
                "claim_causes_itself",
                format!("claims.{}.becauseOf", self.claims[claim].id),
            )),
            None => Ok(()),
        }
    }
}

fn evidence_holds(evidence: &Evidence, at: &str) -> Result<(), Broken> {
    let most = match evidence.kind {
        EvidenceKind::Quote | EvidenceKind::Absent => MAX_QUOTE,
        EvidenceKind::Said => MAX_TEXT,
    };
    words(&evidence.text, most, format!("{at}.text"))?;
    maybe(&evidence.shows, MAX_TEXT, format!("{at}.shows"))?;
    maybe(&evidence.path, MAX_PATH, format!("{at}.path"))?;
    link(&evidence.url, format!("{at}.url"))?;
    match (evidence.kind, evidence.path.is_some()) {
        (EvidenceKind::Absent, false) => Err(broken("path_needed", format!("{at}.path"))),
        (EvidenceKind::Said, true) => Err(broken("path_only_for_quotes", format!("{at}.path"))),
        _ => Ok(()),
    }
}

fn words(text: &str, most: usize, at: impl Into<String>) -> Result<(), Broken> {
    if text.trim().is_empty() {
        return Err(broken("empty_text", at));
    }
    if text.chars().any(char::is_control) {
        return Err(broken("one_line_only", at));
    }
    if text.chars().count() > most {
        return Err(broken("text_too_long", at));
    }
    Ok(())
}

fn maybe(text: &Option<String>, most: usize, at: impl Into<String>) -> Result<(), Broken> {
    text.as_ref().map_or(Ok(()), |text| words(text, most, at))
}

fn few<T>(list: &[T], most: usize, at: impl Into<String>) -> Result<(), Broken> {
    if list.len() > most {
        return Err(broken("too_many", at));
    }
    Ok(())
}

fn some<T>(list: &[T], most: usize, at: impl Into<String>) -> Result<(), Broken> {
    if list.is_empty() {
        return Err(broken("empty_list", at));
    }
    few(list, most, at)
}

fn link(url: &Option<String>, at: impl Into<String>) -> Result<(), Broken> {
    let Some(url) = url else {
        return Ok(());
    };
    let at = at.into();
    words(url, MAX_URL, at.clone())?;
    let lower = url.to_ascii_lowercase();
    let web = ["https://", "http://"]
        .iter()
        .any(|scheme| lower.starts_with(scheme) && lower.len() > scheme.len());
    if !web || url.chars().any(char::is_whitespace) {
        return Err(broken("web_links_only", at));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/investigation/record.rs"]
mod tests;
