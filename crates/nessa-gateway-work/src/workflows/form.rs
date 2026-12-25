use nessa_contract_work::shapes::{
    WorkflowForm as Form, WorkflowInvalidDetails, WorkflowLink, WorkflowPlace,
    WorkflowProblem as Problem, WorkflowStarts, WorkflowStep, WorkflowStepKind as Kind,
    WorkflowWay,
};
use nessa_session_view::domain::ConversationId;
use nessa_workflows::{
    application::{
        DoesForm, LinkForm, NoTime, NotAWorkflow, PlaceForm, StartsForm, StepForm, WayForm,
        WorkflowForm,
    },
    domain::workflow::{Malformed, StepId, Workflow},
};

fn invalid(problem: Problem, step_id: Option<String>) -> WorkflowInvalidDetails {
    WorkflowInvalidDetails { problem, step_id }
}

pub(super) fn no_time(why: NoTime) -> WorkflowInvalidDetails {
    let problem = match why {
        NoTime::NotATime => Problem::NotATime,
        NoTime::TooOften => Problem::TooOften,
    };
    invalid(problem, None)
}

pub(super) fn starts_read(starts: WorkflowStarts) -> Result<StartsForm, WorkflowInvalidDetails> {
    match (starts.at_ms, starts.cron, starts.time_zone) {
        (Some(at), None, None) => Ok(StartsForm::At(at)),
        (None, Some(cron), Some(zone)) => Ok(StartsForm::Every { cron, zone }),
        _ => Err(no_time(NoTime::NotATime)),
    }
}

pub(super) fn starts(form: StartsForm) -> WorkflowStarts {
    let (at_ms, cron, time_zone) = match form {
        StartsForm::At(at) => (Some(at), None, None),
        StartsForm::Every { cron, zone } => (None, Some(cron), Some(zone)),
    };
    WorkflowStarts {
        at_ms,
        cron,
        time_zone,
    }
}

fn does(step: &mut WorkflowStep) -> Option<DoesForm> {
    let session = step.session_id.take();
    let is_a_session = |id: &String| ConversationId::new(id).is_ok();
    if !session.as_ref().is_none_or(is_a_session) {
        return None;
    }
    let names_a_session = session.is_some();
    let (text, code) = (step.text.take(), step.code.take());
    let words = || text.clone().unwrap_or_default();
    let script = || code.clone().unwrap_or_default();
    let (does, takes_text, takes_code) = match step.kind {
        Kind::Start => (DoesForm::Start, false, false),
        Kind::Stop => (DoesForm::Stop, false, false),
        Kind::Script => (DoesForm::Script { code: script() }, false, true),
        Kind::Agent => {
            let asked = words();
            (DoesForm::Agent { asked, session }, true, false)
        }
        Kind::Ask => (DoesForm::Ask { question: words() }, true, false),
        Kind::If => {
            let (words, code) = (words(), script());
            (DoesForm::If { words, code }, true, true)
        }
    };
    let belongs = (takes_text || text.is_none())
        && (takes_code || code.is_none())
        && (!names_a_session || step.kind == Kind::Agent);
    belongs.then_some(does)
}

fn place(place: &WorkflowPlace) -> Option<PlaceForm> {
    let (x, y) = (i16::try_from(place.x).ok()?, i16::try_from(place.y).ok()?);
    Some(PlaceForm { x, y })
}

pub(super) fn read(form: Form) -> Result<Workflow, WorkflowInvalidDetails> {
    let steps = form.steps.into_iter().map(|mut step| {
        let odd = || invalid(Problem::StepParts, Some(step.step_id.clone()));
        let place = step.place.as_ref().map(|at| place(at).ok_or_else(odd));
        let place = place.transpose()?;
        let does = does(&mut step);
        let does = does.ok_or_else(|| invalid(Problem::StepParts, Some(step.step_id.clone())))?;
        Ok(StepForm {
            place,
            id: step.step_id,
            name: step.name,
            does,
        })
    });
    let links = form.links.into_iter().map(|link| LinkForm {
        from: link.from,
        to: link.to,
        when: link.when.map(|way| match way {
            WorkflowWay::Yes => WayForm::Yes,
            WorkflowWay::No => WayForm::No,
        }),
    });
    let form = WorkflowForm {
        name: form.name,
        starts: form.starts.map(starts_read).transpose()?,
        steps: steps.collect::<Result<_, _>>()?,
        links: links.collect(),
    };
    Workflow::try_from(form).map_err(why)
}

pub(super) fn why(refused: NotAWorkflow) -> WorkflowInvalidDetails {
    let at = |step: StepId| Some(step.as_str().to_owned());
    let (problem, step) = match refused {
        NotAWorkflow::TooLarge => (Problem::TooLarge, None),
        NotAWorkflow::BadStepId(id) => (Problem::StepId, Some(id.chars().take(128).collect())),
        NotAWorkflow::Malformed(malformed) => match malformed {
            Malformed::NameLength => (Problem::NameLength, None),
            Malformed::TooManySteps => (Problem::TooManySteps, None),
            Malformed::TooManyLinks => (Problem::TooManyLinks, None),
            Malformed::NotOneStart => (Problem::NotOneStart, None),
            Malformed::StepNameLength(step) => (Problem::StepNameLength, at(step)),
            Malformed::WordsTooLong(step) => (Problem::WordsTooLong, at(step)),
            Malformed::ScriptTooLong(step) => (Problem::ScriptTooLong, at(step)),
            Malformed::RepeatedStep(step) => (Problem::RepeatedStep, at(step)),
            Malformed::LinkToNowhere(step) => (Problem::LinkToNowhere, at(step)),
            Malformed::RepeatedLink { from, .. } => (Problem::RepeatedLink, at(from)),
            Malformed::WrongWay(step) => (Problem::WrongWay, at(step)),
            Malformed::LeadsToTheStart(step) => (Problem::LeadsToStart, at(step)),
            Malformed::GoesOnAfterTheStop(step) => (Problem::GoesOnAfterStop, at(step)),
            Malformed::StartsTooLong => (Problem::NotATime, None),
            Malformed::Circle(step) => (Problem::Circle, at(step)),
        },
    };
    invalid(problem, step)
}

pub(super) fn shown(workflow: &Workflow) -> Form {
    let form = WorkflowForm::from(workflow);
    let steps = form.steps.into_iter().map(|step| {
        let mut session_id = None;
        let (kind, text, code) = match step.does {
            DoesForm::Start => (Kind::Start, None, None),
            DoesForm::Stop => (Kind::Stop, None, None),
            DoesForm::Script { code } => (Kind::Script, None, Some(code)),
            DoesForm::Agent { asked, session } => {
                session_id = session;
                (Kind::Agent, Some(asked), None)
            }
            DoesForm::Ask { question } => (Kind::Ask, Some(question), None),
            DoesForm::If { words, code } => (Kind::If, Some(words), Some(code)),
        };
        WorkflowStep {
            step_id: step.id,
            name: step.name,
            kind,
            text,
            code,
            session_id,
            place: step.place.map(|at| WorkflowPlace {
                x: at.x.into(),
                y: at.y.into(),
            }),
        }
    });
    let links = form.links.into_iter().map(|link| WorkflowLink {
        from: link.from,
        to: link.to,
        when: link.when.map(|way| match way {
            WayForm::Yes => WorkflowWay::Yes,
            WayForm::No => WorkflowWay::No,
        }),
    });
    Form {
        name: form.name,
        starts: form.starts.map(starts),
        steps: steps.collect(),
        links: links.collect(),
    }
}
