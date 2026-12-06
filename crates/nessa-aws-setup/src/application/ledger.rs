use super::ports::{Answer, Evidence, SetupAudit, StackError, Stage, Subject, Write};
use crate::domain::{ExecuteAnswer, Run, Settled};
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct Audited {
    pub audit: Arc<dyn SetupAudit>,
    pub subject: Subject,
    pub by: String,
}

#[derive(Clone)]
struct Asked {
    run: Run,
    write: Write,
    by: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Asking(u64);

pub(super) struct Applying(Asked);

pub(super) struct Ledger {
    audit: Arc<dyn SetupAudit>,
    subject: Subject,
    by: String,
    made: u64,
    asking: BTreeMap<u64, Asked>,
    unsettled: Vec<Asked>,
    unrecorded: Option<String>,
}

impl Ledger {
    pub(super) fn new(audited: Audited) -> Self {
        Self {
            audit: audited.audit,
            subject: audited.subject,
            by: audited.by,
            made: 0,
            asking: BTreeMap::new(),
            unsettled: Vec::new(),
            unrecorded: None,
        }
    }

    pub(super) fn pressed_by(&mut self, by: &str) {
        by.clone_into(&mut self.by);
    }

    pub(super) fn unrecorded(&self) -> Option<&String> {
        self.unrecorded.as_ref()
    }

    fn keep(&mut self, asked: &Asked, by: &str, stage: Stage) -> bool {
        let kept = self.audit.record(&Evidence {
            subject: self.subject.clone(),
            run: asked.run.get(),
            by: by.to_owned(),
            write: asked.write.clone(),
            stage,
        });
        match kept {
            Ok(()) => true,
            Err(problem) => {
                self.unrecorded.get_or_insert(problem);
                false
            }
        }
    }

    pub(super) fn ask(&mut self, run: Run, write: Write) -> Option<Asking> {
        if self.unrecorded.is_some() {
            return None;
        }
        let asked = Asked {
            run,
            write,
            by: self.by.clone(),
        };
        if !self.keep(&asked, &asked.by, Stage::Asked) {
            return None;
        }
        self.made += 1;
        self.asking.insert(self.made, asked);
        Some(Asking(self.made))
    }

    pub(super) fn answered(
        &mut self,
        asking: Asking,
        answer: Result<Answer, StackError>,
    ) -> Option<Applying> {
        let asked = self.asking.remove(&asking.0)?;
        let applies = matches!(
            (&asked.write, &answer),
            (
                Write::Execute(_),
                Ok(Answer::Executed(
                    ExecuteAnswer::Started | ExecuteAnswer::AlreadyRan | ExecuteAnswer::Lost
                ))
            )
        );
        self.keep(&asked, &asked.by, Stage::Answered(answer));
        applies.then_some(Applying(asked))
    }

    pub(super) fn follow(&mut self, applying: Applying) {
        if !self
            .unsettled
            .iter()
            .any(|held| held.write == applying.0.write)
        {
            self.unsettled.push(applying.0);
        }
    }

    pub(super) fn unfollowed(&mut self, applying: &Applying) {
        self.keep(&applying.0, &applying.0.by, Stage::Unfollowed);
    }

    pub(super) fn settled(&mut self, settled: &Settled) {
        for asked in std::mem::take(&mut self.unsettled) {
            self.keep(&asked, &asked.by, Stage::Settled(settled.clone()));
        }
    }

    pub(super) fn rested(&mut self) {
        for asked in std::mem::take(&mut self.unsettled) {
            self.keep(&asked, &asked.by, Stage::Unfollowed);
        }
    }

    pub(super) fn left(&mut self, by: &str) -> Result<(), String> {
        let open: Vec<Asked> = std::mem::take(&mut self.asking)
            .into_values()
            .chain(std::mem::take(&mut self.unsettled))
            .collect();
        let mut kept = true;
        for asked in open {
            kept &= self.keep(&asked, by, Stage::Left);
        }
        if kept {
            Ok(())
        } else {
            Err(self.unrecorded.clone().unwrap_or_default())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ChangeSetId, Offer};
    use std::sync::Mutex;

    #[derive(Default)]
    struct Kept(Mutex<Vec<Evidence>>);

    impl SetupAudit for Kept {
        fn record(&self, evidence: &Evidence) -> Result<(), String> {
            self.0.lock().expect("kept").push(evidence.clone());
            Ok(())
        }
    }

    #[derive(Clone)]
    struct Call {
        run: u64,
        write: Write,
        by: &'static str,
        taken: bool,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Move {
        Ask(usize),
        Answer(usize),
        Settle,
        Rest,
        Leave,
    }

    const LEAVER: &str = "leaver";

    fn set() -> ChangeSetId {
        ChangeSetId::new("set")
    }

    fn answer_to(call: &Call) -> Result<Answer, StackError> {
        Ok(match &call.write {
            Write::Execute(_) => Answer::Executed(ExecuteAnswer::Started),
            Write::Plan(_) => {
                Answer::Planned(Some(ChangeSetId::new(format!("planned-{}", call.run))))
            }
            Write::Discard(_) | Write::Protect | Write::Remove => Answer::Done,
        })
    }

    fn orders(calls: usize) -> Vec<Vec<Move>> {
        fn grow(
            phase: &mut Vec<u8>,
            left: &mut Vec<Move>,
            so_far: &mut Vec<Move>,
            all: &mut Vec<Vec<Move>>,
        ) {
            let mut grew = false;
            for call in 0..phase.len() {
                let next = match phase[call] {
                    0 => Move::Ask(call),
                    1 => Move::Answer(call),
                    _ => continue,
                };
                grew = true;
                phase[call] += 1;
                so_far.push(next);
                grow(phase, left, so_far, all);
                so_far.pop();
                phase[call] -= 1;
            }
            for at in 0..left.len() {
                grew = true;
                let next = left.remove(at);
                so_far.push(next);
                grow(phase, left, so_far, all);
                so_far.pop();
                left.insert(at, next);
            }
            if !grew {
                all.push(so_far.clone());
            }
        }
        let mut all = Vec::new();
        grow(
            &mut vec![0; calls],
            &mut vec![Move::Settle, Move::Rest, Move::Leave],
            &mut Vec::new(),
            &mut all,
        );
        all
    }

    fn play(calls: &[Call], order: &[Move]) -> (Vec<Evidence>, Vec<usize>) {
        let kept = Arc::new(Kept::default());
        let mut ledger = Ledger::new(Audited {
            audit: kept.clone(),
            subject: Subject {
                setup: 1,
                profile: "team".to_owned(),
                region: "eu-west-1".to_owned(),
            },
            by: "opener".to_owned(),
        });
        let mut handles = vec![None; calls.len()];
        let mut gone = false;
        let mut marks = Vec::new();
        for step in order {
            match *step {
                Move::Ask(call) if !gone => {
                    ledger.pressed_by(calls[call].by);
                    handles[call] =
                        ledger.ask(Run::numbered(calls[call].run), calls[call].write.clone());
                    ledger.pressed_by("someone after");
                    assert!(handles[call].is_some(), "an asking that is kept is made");
                }
                Move::Ask(_) => {}
                Move::Answer(call) => {
                    let applying = handles[call]
                        .and_then(|asking| ledger.answered(asking, answer_to(&calls[call])));
                    match applying {
                        Some(applying) if calls[call].taken => ledger.follow(applying),
                        Some(applying) => ledger.unfollowed(&applying),
                        None => {}
                    }
                }
                Move::Settle => ledger.settled(&Settled::Applied(Some(set()))),
                Move::Rest => ledger.rested(),
                Move::Leave => {
                    assert_eq!(ledger.left(LEAVER), Ok(()));
                    gone = true;
                }
            }
            marks.push(kept.0.lock().expect("kept").len());
        }
        let records = kept.0.lock().expect("kept").clone();
        (records, marks)
    }

    fn holds(calls: &[Call], order: &[Move]) {
        let (records, marks) = play(calls, order);
        let told = |problem: &str| format!("{problem} in {order:?}: {records:#?}");
        let mut asked = vec![0_u32; calls.len()];
        let mut answered = vec![0_u32; calls.len()];
        let mut dropped = vec![0_u32; calls.len()];
        let mut over = vec![false; calls.len()];
        let mut untaken = vec![false; calls.len()];
        let mut followed = false;
        let mut taken = 0;
        for (step, mark) in order.iter().zip(&marks) {
            for record in &records[taken..*mark] {
                let call = calls
                    .iter()
                    .position(|call| call.run == record.run && call.write == record.write)
                    .unwrap_or_else(|| panic!("{}", told("a record of no call")));
                assert!(!over[call], "{}", told("a record after the call was left"));
                let applies = matches!(calls[call].write, Write::Execute(_));
                match &record.stage {
                    Stage::Asked => {
                        assert_eq!(record.by, calls[call].by, "{}", told("asker"));
                        asked[call] += 1;
                    }
                    Stage::Answered(answer) => {
                        assert_eq!(record.by, calls[call].by, "{}", told("asker"));
                        assert_eq!(
                            answer,
                            &answer_to(&calls[call]),
                            "{}",
                            told("another call's answer")
                        );
                        answered[call] += 1;
                        followed |= applies && calls[call].taken;
                        untaken[call] = applies && !calls[call].taken;
                    }
                    Stage::Unfollowed if untaken[call] => {
                        assert_eq!(record.by, calls[call].by, "{}", told("asker"));
                        untaken[call] = false;
                    }
                    Stage::Settled(_) | Stage::Unfollowed => {
                        assert_eq!(record.by, calls[call].by, "{}", told("asker"));
                        assert!(
                            applies && followed && calls[call].taken,
                            "{}",
                            told("an ending of nothing")
                        );
                        followed = false;
                    }
                    Stage::Left => {
                        assert_eq!(record.by, LEAVER, "{}", told("leaver"));
                        if answered[call] == 0 {
                            dropped[call] += 1;
                        } else {
                            assert!(applies && followed, "{}", told("an ending of nothing"));
                            followed = false;
                        }
                        over[call] = true;
                    }
                }
            }
            taken = *mark;
            assert!(
                !untaken.contains(&true),
                "{}",
                told("an apply the flow did not take was left open")
            );
            if matches!(step, Move::Settle | Move::Rest | Move::Leave) {
                assert!(
                    !followed,
                    "{}",
                    told("an applied change left without an ending")
                );
            }
        }
        for call in 0..calls.len() {
            assert!(asked[call] <= 1, "{}", told("asked twice"));
            assert_eq!(
                answered[call] + dropped[call],
                asked[call],
                "{}",
                told("an asking without exactly one ending")
            );
        }
    }

    fn plan(run: u64, by: &'static str) -> Call {
        Call {
            run,
            write: Write::Plan(Offer::Create),
            by,
            taken: true,
        }
    }

    fn apply(run: u64, by: &'static str, taken: bool) -> Call {
        Call {
            run,
            write: Write::Execute(set()),
            by,
            taken,
        }
    }

    #[test]
    fn spec_awsdep_017_calls_that_overlap_in_any_order_each_keep_their_own_record() {
        let orders = orders(3);
        assert_eq!(orders.len(), 45_360);
        for taken in [true, false] {
            let calls = [plan(1, "ada"), plan(2, "bo"), apply(2, "bo", taken)];
            for order in &orders {
                holds(&calls, order);
            }
        }
    }

    #[test]
    fn spec_awsdep_017_an_apply_asked_twice_in_any_order_ends_once_each_time_it_is_followed() {
        let orders = orders(3);
        for (earlier, later) in [(true, true), (false, true), (true, false), (false, false)] {
            let calls = [
                apply(2, "bo", earlier),
                apply(3, "cy", later),
                plan(1, "ada"),
            ];
            for order in &orders {
                holds(&calls, order);
            }
        }
    }
}
