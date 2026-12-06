use super::ports::{Answer, Evidence, SetupAudit, StackError, Stage, Subject, Write};
use crate::domain::{ExecuteAnswer, Run, Settled};
use std::sync::Arc;

pub struct Audited {
    pub audit: Arc<dyn SetupAudit>,
    pub subject: Subject,
    pub by: String,
}

struct Asked {
    run: Run,
    write: Write,
    by: String,
}

pub(super) struct Ledger {
    audit: Arc<dyn SetupAudit>,
    subject: Subject,
    by: String,
    in_flight: Option<Asked>,
    unsettled: Option<Asked>,
    unrecorded: Option<String>,
}

impl Ledger {
    pub(super) fn new(audited: Audited) -> Self {
        Self {
            audit: audited.audit,
            subject: audited.subject,
            by: audited.by,
            in_flight: None,
            unsettled: None,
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

    pub(super) fn ask(&mut self, run: Run, write: Write) -> bool {
        if self.unrecorded.is_some() {
            return false;
        }
        let asked = Asked {
            run,
            write,
            by: self.by.clone(),
        };
        let by = asked.by.clone();
        if !self.keep(&asked, &by, Stage::Asked) {
            return false;
        }
        self.in_flight = Some(asked);
        true
    }

    pub(super) fn answered(&mut self, answer: Result<Answer, StackError>) {
        let Some(asked) = self.in_flight.take() else {
            return;
        };
        let follows = matches!(
            (&asked.write, &answer),
            (
                Write::Execute(_),
                Ok(Answer::Executed(
                    ExecuteAnswer::Started | ExecuteAnswer::AlreadyRan | ExecuteAnswer::Lost
                ))
            )
        );
        let by = asked.by.clone();
        self.keep(&asked, &by, Stage::Answered(answer));
        if follows {
            self.unsettled = Some(asked);
        }
    }

    pub(super) fn settled(&mut self, settled: &Settled) {
        if let Some(asked) = self.unsettled.take() {
            let by = asked.by.clone();
            self.keep(&asked, &by, Stage::Settled(settled.clone()));
        }
    }

    pub(super) fn rested(&mut self) {
        if let Some(asked) = self.unsettled.take() {
            let by = asked.by.clone();
            self.keep(&asked, &by, Stage::Unfollowed);
        }
    }

    pub(super) fn left(&mut self, by: &str) -> Result<(), String> {
        let open = [self.in_flight.take(), self.unsettled.take()];
        let mut kept = true;
        for asked in open.into_iter().flatten() {
            kept &= self.keep(&asked, by, Stage::Left);
        }
        if kept {
            Ok(())
        } else {
            Err(self.unrecorded.clone().unwrap_or_default())
        }
    }
}
