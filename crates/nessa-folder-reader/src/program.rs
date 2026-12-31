use nessa_timer::clock::os;
use serde::{de::DeserializeOwned, Serialize};
use std::io::{self, Write};
use std::process::{exit, ExitCode};
use std::thread;
use std::time::Duration;

pub fn answers_once<Question: DeserializeOwned, Answer: Serialize>(
    variable: &str,
    most: Duration,
    answer: impl FnOnce(Option<Question>) -> Answer,
) -> ExitCode {
    thread::spawn(move || {
        os::sleep(most);
        exit(1);
    });
    let asked = std::env::var(variable).ok();
    let question = asked.and_then(|text| serde_json::from_str(&text).ok());
    match told(&answer(question)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn told(answer: &impl Serialize) -> io::Result<()> {
    let told = serde_json::to_vec(answer)?;
    let mut out = io::stdout().lock();
    out.write_all(&told)?;
    out.flush()
}
