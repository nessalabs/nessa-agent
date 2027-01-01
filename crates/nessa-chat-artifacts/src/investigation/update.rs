use super::{
    broken, Broken, Claim, Evidence, EvidenceKind, Given, GivenClaim, GivenEvidence, Idea,
    Investigation, Part, RuledOut, State, Tie,
};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

type Links = HashMap<String, (String, BTreeSet<(String, String)>)>;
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

impl Claim<Evidence> {
    fn new(
        given: GivenClaim,
        keep: impl Fn(Vec<GivenEvidence>) -> Vec<Evidence>,
    ) -> Result<Self, Broken> {
        let Some(say) = given.say else {
            return Err(broken("say_needed", format!("claims.{}.say", given.id)));
        };
        Ok(Self {
            id: given.id,
            say,
            because_of: given.because_of.unwrap_or_default(),
            tie: given.tie,
            tie_note: given.tie_note,
            evidence: given.evidence.map(keep).unwrap_or_default(),
        })
    }

    fn correct(&mut self, given: GivenClaim, keep: impl Fn(Vec<GivenEvidence>) -> Vec<Evidence>) {
        if let Some(say) = given.say {
            self.say = say;
        }
        if let Some(because_of) = given.because_of {
            self.because_of = because_of;
        }
        if given.tie.is_some() {
            self.tie = given.tie;
            self.tie_note = None;
        }
        self.tie_note = given.tie_note.or(self.tie_note.take());
        if let Some(evidence) = given.evidence {
            self.evidence = keep(evidence);
        }
    }
}

impl Investigation {
    fn said(&self) -> Vec<(String, String, BTreeSet<String>, Option<Tie>)> {
        self.claims
            .iter()
            .map(|claim| {
                (
                    claim.id.clone(),
                    claim.say.clone(),
                    claim.because_of.iter().cloned().collect(),
                    claim.tie,
                )
            })
            .collect()
    }

    fn links(&self) -> Links {
        let say: HashMap<&str, &str> = self
            .claims
            .iter()
            .map(|claim| (claim.id.as_str(), claim.say.as_str()))
            .collect();
        let of = |id: &String| {
            let say = say.get(id.as_str()).unwrap_or(&"");
            (id.clone(), say.to_string())
        };
        self.claims
            .iter()
            .filter(|claim| claim.tie.is_some() || claim.tie_note.is_some())
            .map(|claim| {
                let causes = claim.because_of.iter().map(of).collect();
                (claim.id.clone(), (claim.say.clone(), causes))
            })
            .collect()
    }

    fn links_are_known(&mut self, before: &Links, tied: &HashSet<String>) -> Result<(), Broken> {
        let now = self.links();
        let ids: HashSet<String> = self.claims.iter().map(|claim| claim.id.clone()).collect();
        for claim in &mut self.claims {
            let changed = before
                .get(&claim.id)
                .is_some_and(|link| Some(link) != now.get(&claim.id));
            let is_whole = claim.because_of.iter().all(|id| ids.contains(id));
            if !changed || !is_whole || tied.contains(&claim.id) {
                continue;
            }
            claim.tie = None;
            claim.tie_note = None;
            if !claim.because_of.is_empty() {
                return Err(broken("tie_needed", format!("claims.{}.tie", claim.id)));
            }
        }
        Ok(())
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
        for part in given.clear.unwrap_or_default() {
            match part {
                Part::Now => self.now = None,
                Part::Summary => self.summary = None,
                Part::Since => self.since = None,
                Part::History => self.history = None,
                Part::Next => self.next = None,
                Part::Tried => self.tried = None,
                Part::SecondLook => self.second_look = None,
            }
        }
        self.now = given.now.or(self.now);
        self.answer = given.answer.or(self.answer);
        self.summary = given.summary.or(self.summary);
        self.since = given.since.or(self.since);
        self.history = given.history.or(self.history);
        self.next = given.next.or(self.next);
        let said = self.said();
        let rested_on = self.rests_on();
        let mut links = self.links();
        for id in given.drop_claims.unwrap_or_default() {
            let before = self.claims.len();
            self.claims.retain(|claim| claim.id != id);
            links.remove(&id);
            if self.claims.len() == before {
                return Err(broken("unknown_claim", format!("dropClaims.{id}")));
            }
        }
        let mut told = HashSet::new();
        let mut tied = HashSet::new();
        for claim in given.claims.unwrap_or_default() {
            if !told.insert(claim.id.clone()) {
                return Err(broken("claim_twice", format!("claims.{}", claim.id)));
            }
            if claim.tie.is_some() {
                tied.insert(claim.id.clone());
            }
            match self.claims.iter_mut().find(|kept| kept.id == claim.id) {
                Some(kept) => kept.correct(claim, keep),
                None => self.claims.push(Claim::new(claim, keep)?),
            }
        }
        self.links_are_known(&links, &tied)?;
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
