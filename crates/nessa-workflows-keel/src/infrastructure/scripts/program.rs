use std::{
    io::{self, BufRead, Read, Write},
    process, thread,
};

use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Function, Runtime, Value};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

pub const SCRIPT_COMMAND: &str = "run-workflow-script";

const HOST: &str = include_str!("host.js");
const STACK_BYTES: usize = 1 << 20;
const THREAD_BYTES: usize = 8 << 20;
const MOST_WHY_BYTES: usize = 1024;

#[derive(Serialize, Deserialize)]
pub struct Question {
    pub code: String,
    pub given: Box<RawValue>,
    pub memory_bytes: usize,
    pub gave_bytes: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Gave(Box<RawValue>),
    Threw(String),
    NotJson,
    GaveTooMuch,
    TooBig,
}

fn why(caught: &CaughtError<'_>) -> String {
    let mut why = match caught {
        CaughtError::Exception(exception) => exception.message().unwrap_or_default(),
        CaughtError::Value(value) => value
            .as_string()
            .and_then(|text| text.to_string().ok())
            .unwrap_or_else(|| "it threw something that isn't an error".into()),
        CaughtError::Error(error) => error.to_string(),
    };
    why.truncate(why.floor_char_boundary(MOST_WHY_BYTES));
    why
}

fn gave<'js>(ctx: &Ctx<'js>, question: &Question) -> rquickjs::Result<Option<String>> {
    let given = ctx.json_parse(question.given.get())?;
    ctx.eval::<Function<'js>, _>(HOST)?
        .call::<_, ()>((given.clone(),))?;
    let script: Value<'js> = ctx.eval(format!("(\n{}\n)", question.code))?;
    let gave: Value<'js> = match script.as_function() {
        Some(script) => script.call((given,))?,
        None => script,
    };
    if gave.is_undefined() {
        return Ok(Some("null".into()));
    }
    if gave.is_promise() {
        return Ok(None);
    }
    let sent = ctx.json_stringify(gave)?;
    sent.map(|sent| sent.to_string()).transpose()
}

fn answer(question: &Question) -> Answer {
    let made = Runtime::new().and_then(|runtime| {
        runtime.set_memory_limit(question.memory_bytes);
        runtime.set_max_stack_size(STACK_BYTES);
        Ok((Context::full(&runtime)?, runtime))
    });
    let Ok((context, _runtime)) = made else {
        return Answer::TooBig;
    };
    context.with(|ctx| match gave(&ctx, question).catch(&ctx) {
        Ok(Some(sent)) if sent.len() > question.gave_bytes => Answer::GaveTooMuch,
        Ok(Some(sent)) => RawValue::from_string(sent).map_or(Answer::NotJson, Answer::Gave),
        Ok(None) => Answer::NotJson,
        Err(caught) => match why(&caught) {
            why if why == "out of memory" => Answer::TooBig,
            why => Answer::Threw(why),
        },
    })
}

fn end_when_nobody_waits() {
    let _nobody_waits = io::stdin().lock().read(&mut [0]);
    process::exit(1);
}

fn answered() -> io::Result<()> {
    let mut asked = String::new();
    io::stdin().lock().read_line(&mut asked)?;
    let question: Question = serde_json::from_str(&asked)?;
    thread::spawn(end_when_nobody_waits);
    let answer = serde_json::to_vec(&answer(&question))?;
    let mut out = io::stdout().lock();
    out.write_all(&answer)?;
    out.flush()
}

pub fn run_workflow_script() -> process::ExitCode {
    let thread = thread::Builder::new().stack_size(THREAD_BYTES);
    match thread.spawn(answered).map(thread::JoinHandle::join) {
        Ok(Ok(Ok(()))) => process::ExitCode::SUCCESS,
        _ => process::ExitCode::FAILURE,
    }
}
