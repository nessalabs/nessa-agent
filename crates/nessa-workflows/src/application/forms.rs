use serde::{Deserialize, Serialize};

use crate::domain::{
    route::Way,
    workflow::{Does, Link, Malformed, Place, Step, StepId, Workflow},
};

pub const MAX_FORM_BYTES: usize = 40 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WayForm {
    Yes,
    No,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum DoesForm {
    Start,
    Script { code: String },
    Agent { asked: String },
    If { words: String, code: String },
    Ask { question: String },
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceForm {
    pub x: i16,
    pub y: i16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepForm {
    pub id: String,
    pub name: String,
    pub does: DoesForm,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<PlaceForm>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkForm {
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<WayForm>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowForm {
    pub name: String,
    pub steps: Vec<StepForm>,
    pub links: Vec<LinkForm>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotAWorkflow {
    BadStepId(String),
    TooLarge,
    Malformed(Malformed),
}

fn step_id(id: String) -> Result<StepId, NotAWorkflow> {
    StepId::new(id.clone()).ok_or(NotAWorkflow::BadStepId(id))
}

impl TryFrom<WorkflowForm> for Workflow {
    type Error = NotAWorkflow;

    fn try_from(form: WorkflowForm) -> Result<Self, NotAWorkflow> {
        let length = serde_json::to_vec(&form).map_or(usize::MAX, |sent| sent.len());
        if length > MAX_FORM_BYTES {
            return Err(NotAWorkflow::TooLarge);
        }
        let steps = form.steps.into_iter().map(|step| {
            Ok(Step {
                id: step_id(step.id)?,
                name: step.name,
                does: match step.does {
                    DoesForm::Start => Does::Start,
                    DoesForm::Script { code } => Does::Script { code },
                    DoesForm::Agent { asked } => Does::Agent { asked },
                    DoesForm::If { words, code } => Does::If { words, code },
                    DoesForm::Ask { question } => Does::Ask { question },
                    DoesForm::Stop => Does::Stop,
                },
                place: step.place.map(|PlaceForm { x, y }| Place { x, y }),
            })
        });
        let steps = steps.collect::<Result<Vec<_>, _>>()?;
        let links = form.links.into_iter().map(|link| {
            Ok(Link {
                from: step_id(link.from)?,
                to: step_id(link.to)?,
                way: match link.when {
                    None => Way::Next,
                    Some(WayForm::Yes) => Way::Yes,
                    Some(WayForm::No) => Way::No,
                },
            })
        });
        let links = links.collect::<Result<Vec<_>, _>>()?;
        Workflow::new(form.name, steps, links).map_err(NotAWorkflow::Malformed)
    }
}

impl From<&Workflow> for WorkflowForm {
    fn from(workflow: &Workflow) -> Self {
        let steps = workflow.steps().iter().map(|step| StepForm {
            id: step.id.as_str().into(),
            name: step.name.clone(),
            does: match step.does.clone() {
                Does::Start => DoesForm::Start,
                Does::Script { code } => DoesForm::Script { code },
                Does::Agent { asked } => DoesForm::Agent { asked },
                Does::If { words, code } => DoesForm::If { words, code },
                Does::Ask { question } => DoesForm::Ask { question },
                Does::Stop => DoesForm::Stop,
            },
            place: step.place.map(|Place { x, y }| PlaceForm { x, y }),
        });
        let links = workflow.links().iter().map(|link| LinkForm {
            from: link.from.as_str().into(),
            to: link.to.as_str().into(),
            when: match link.way {
                Way::Next => None,
                Way::Yes => Some(WayForm::Yes),
                Way::No => Some(WayForm::No),
            },
        });
        Self {
            name: workflow.name().into(),
            steps: steps.collect(),
            links: links.collect(),
        }
    }
}
