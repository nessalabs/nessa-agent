use std::collections::HashSet;

use crate::{
    route::Way,
    workflow::{Does, StepId, Workflow, MAX_STEPS},
};

pub const MAX_GAPS: usize = 256;
const _: () = assert!(MAX_GAPS == 4 * MAX_STEPS);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    NothingAfterTheStart,
    NothingLeadsHere,
    NoScript,
    NoWords,
    YesLeadsNowhere,
    NoLeadsNowhere,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gap {
    pub step: StepId,
    pub missing: Missing,
}

pub fn gaps(workflow: &Workflow) -> Vec<Gap> {
    let reached = reached(workflow);
    let mut found = Vec::new();
    for step in workflow.steps() {
        let mut missing = |missing| {
            found.push(Gap {
                step: step.id.clone(),
                missing,
            })
        };
        let leads = |way| workflow.links_from(&step.id).any(|link| link.way == way);
        if step.does == Does::Start {
            if !leads(Way::Next) {
                missing(Missing::NothingAfterTheStart);
            }
            continue;
        }
        if !reached.contains(&step.id) {
            missing(Missing::NothingLeadsHere);
        }
        match &step.does {
            Does::Script { code } | Does::If { code, .. } if code.trim().is_empty() => {
                missing(Missing::NoScript)
            }
            Does::Agent { asked: words, .. } | Does::Ask { question: words }
                if words.trim().is_empty() =>
            {
                missing(Missing::NoWords)
            }
            _ => {}
        }
        if step.does.chooses() {
            if !leads(Way::Yes) {
                missing(Missing::YesLeadsNowhere);
            }
            if !leads(Way::No) {
                missing(Missing::NoLeadsNowhere);
            }
        }
    }
    found
}

fn reached(workflow: &Workflow) -> HashSet<&StepId> {
    let mut reached: HashSet<&StepId> = HashSet::new();
    let starts = workflow.steps().iter().filter(|s| s.does == Does::Start);
    let mut open: Vec<&StepId> = starts.map(|step| &step.id).collect();
    while let Some(id) = open.pop() {
        if reached.insert(id) {
            open.extend(workflow.links_from(id).map(|link| &link.to));
        }
    }
    reached
}
