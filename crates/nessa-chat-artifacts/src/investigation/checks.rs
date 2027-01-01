use super::{
    broken, Broken, Evidence, EvidenceKind, Investigation, MAX_CELLS, MAX_CLAIMS, MAX_CLAIM_ID,
    MAX_EVIDENCE, MAX_ITEMS, MAX_LABEL, MAX_LINE, MAX_PATH, MAX_QUOTE, MAX_ROWS, MAX_TEXT, MAX_URL,
};
use nessa_artifacts::domain::investigation::{causes_itself, StandingFacts, StandingRefusal};
use std::collections::HashMap;

impl Investigation {
    pub(super) fn holds(&self) -> Result<(), Broken> {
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
                if because.contains(place) {
                    return Err(broken("claim_twice", format!("{at}.becauseOf.{cause}")));
                }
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
    words(
        &evidence.text.replace('\t', " "),
        most,
        format!("{at}.text"),
    )?;
    maybe(&evidence.shows, MAX_TEXT, format!("{at}.shows"))?;
    maybe(&evidence.path, MAX_PATH, format!("{at}.path"))?;
    link(&evidence.url, format!("{at}.url"))?;
    match (evidence.kind, evidence.path.is_some()) {
        (EvidenceKind::Absent, false) => Err(broken("path_needed", format!("{at}.path"))),
        (EvidenceKind::Said, true) => Err(broken("path_only_for_quotes", format!("{at}.path"))),
        _ => Ok(()),
    }
}

fn is_blank(char: char) -> bool {
    char.is_whitespace() || char == '\u{feff}'
}

fn words(text: &str, most: usize, at: impl Into<String>) -> Result<(), Broken> {
    if text.chars().all(is_blank) {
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
    if !web || url.chars().any(is_blank) {
        return Err(broken("web_links_only", at));
    }
    Ok(())
}
