use crate::{answer, Answer, Question, Refusal, QUESTION_VARIABLE};
use nessa_timer::clock::os;
use std::io::{self, Write};
use std::process::exit;
use std::thread;
use std::time::Duration;

pub const MOST_FOR_THE_PROGRAM: Duration = Duration::from_secs(15);

pub fn run() -> io::Result<()> {
    thread::spawn(|| {
        os::sleep(MOST_FOR_THE_PROGRAM);
        exit(1);
    });
    let asked = std::env::var(QUESTION_VARIABLE).ok();
    let question = asked.and_then(|text| serde_json::from_str::<Question>(&text).ok());
    let answer = question.as_ref().map_or(
        Answer::Refused {
            refusal: Refusal::NotUnderstood,
        },
        answer,
    );
    let told = serde_json::to_vec(&answer)?;
    let mut out = io::stdout().lock();
    out.write_all(&told)?;
    out.flush()
}
