#![allow(clippy::disallowed_types)]

use std::{
    io::{self, Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::Duration,
};

use async_trait::async_trait;
use nessa_telemetry::blocking;
use nessa_timer::clock;
use serde_json::{value::to_raw_value, Value};
use tokio::sync::Semaphore;

use super::program::{Answer, Question, SCRIPT_COMMAND};
use nessa_workflows::application::{ScriptWork, Scripts, StepProblem, MAX_GAVE_BYTES};

const AT_ONCE: usize = 4;
const ASK_AGAIN: Duration = Duration::from_millis(500);
const ROOM_FOR_THE_ANSWER: u64 = 4 * MAX_GAVE_BYTES as u64;

#[derive(Clone, Copy, Debug)]
pub struct ScriptLimits {
    pub time: Duration,
    pub memory_bytes: usize,
}

impl Default for ScriptLimits {
    fn default() -> Self {
        Self {
            time: Duration::from_secs(10),
            memory_bytes: 64 << 20,
        }
    }
}

struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _already_ended = self.0.kill();
        let _nobody_reads = self.0.wait();
    }
}

pub struct ProcessScripts {
    program: PathBuf,
    limits: ScriptLimits,
    at_once: Semaphore,
}

impl ProcessScripts {
    pub fn new(program: PathBuf, limits: ScriptLimits) -> Self {
        Self {
            program,
            limits,
            at_once: Semaphore::new(AT_ONCE),
        }
    }

    async fn answer(&self, work: &ScriptWork) -> io::Result<Answer> {
        let question = Question {
            code: work.code.clone(),
            given: to_raw_value(&work.given)?,
            memory_bytes: self.limits.memory_bytes,
            gave_bytes: MAX_GAVE_BYTES,
        };
        let mut question = serde_json::to_vec(&question)?;
        question.push(b'\n');
        let started = Command::new(&self.program)
            .arg(SCRIPT_COMMAND)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut program = Program(started?);
        let pipes = program.0.stdin.take().zip(program.0.stdout.take());
        let (mut stdin, stdout) = pipes.ok_or(io::ErrorKind::BrokenPipe)?;
        let talk = blocking(move || {
            stdin.write_all(&question)?;
            stdin.flush()?;
            let mut answer = Vec::new();
            stdout.take(ROOM_FOR_THE_ANSWER).read_to_end(&mut answer)?;
            Ok::<_, io::Error>(answer)
        });
        let answer = clock::timeout(self.limits.time, talk).await;
        let answer = answer.map_err(|_| io::ErrorKind::TimedOut)???;
        if answer.is_empty() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        Ok(serde_json::from_slice(&answer)?)
    }
}

#[async_trait]
impl Scripts for ProcessScripts {
    async fn run(&self, work: ScriptWork) -> Result<Value, StepProblem> {
        let turn = self.at_once.acquire().await;
        let _turn = turn.map_err(|_| StepProblem::ScriptsUnavailable)?;
        let mut answer = self.answer(&work).await;
        if matches!(&answer, Err(problem) if problem.kind() == io::ErrorKind::BrokenPipe) {
            clock::sleep(ASK_AGAIN).await;
            answer = self.answer(&work).await;
        }
        match answer {
            Ok(Answer::Gave(gave)) => {
                serde_json::from_str(gave.get()).map_err(|_| StepProblem::NotJson)
            }
            Ok(Answer::Threw(why)) => Err(StepProblem::ScriptThrew(why)),
            Ok(Answer::NotJson) => Err(StepProblem::NotJson),
            Ok(Answer::GaveTooMuch) => Err(StepProblem::GaveTooMuch),
            Ok(Answer::TooBig) => Err(StepProblem::ScriptTooBig),
            Err(problem) if problem.kind() == io::ErrorKind::TimedOut => {
                Err(StepProblem::ScriptTooSlow)
            }
            Err(problem) => {
                tracing::warn!(%problem, "a workflow's script was not run");
                Err(StepProblem::ScriptsUnavailable)
            }
        }
    }
}
