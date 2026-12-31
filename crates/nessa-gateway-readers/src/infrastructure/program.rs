use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde::{de::DeserializeOwned, Serialize};
use shepherd::{
    BackgroundTask, BackgroundTaskCause, BackgroundTaskOptions, EnvPolicy, GracePeriod,
    OutputStream, ProcessSpec, ProcessSupervisor, SupervisorBuilder, SystemClock, TerminateOptions,
};

use crate::{NoAnswer, Reader, Stop};

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub question_variable: &'static str,
    pub question_bytes: usize,
    pub answer_bytes: usize,
    pub most: Duration,
}

pub struct ProgramReader {
    supervisor: ProcessSupervisor,
    program: PathBuf,
    arguments: Vec<OsString>,
    limits: Limits,
}

impl ProgramReader {
    pub fn new(program: PathBuf, arguments: Vec<OsString>, limits: Limits) -> Self {
        Self {
            supervisor: SupervisorBuilder::new().build(),
            program,
            arguments,
            limits,
        }
    }

    pub fn of_this_program(word: &str, limits: Limits) -> std::io::Result<Self> {
        let program = std::env::current_exe()?;
        Ok(Self::new(program, vec![word.into()], limits))
    }
}

async fn told(stop: &mut Stop) {
    if stop.wait_for(|stop| *stop).await.is_err() {
        std::future::pending::<()>().await;
    }
}

struct EndsWithItsQuestion(BackgroundTask);

impl Drop for EndsWithItsQuestion {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

#[async_trait]
impl<Question, Answer> Reader<Question, Answer> for ProgramReader
where
    Question: Serialize + Sync,
    Answer: DeserializeOwned,
{
    async fn read(&self, question: &Question, mut stop: Stop) -> Result<Answer, NoAnswer> {
        if *stop.borrow() {
            return Err(NoAnswer::Stopped);
        }
        let question = serde_json::to_string(question).map_err(|_| NoAnswer::Broken)?;
        if question.len() > self.limits.question_bytes {
            return Err(NoAnswer::TooLongAQuestion);
        }
        let environment = vec![(self.limits.question_variable.into(), question.into())];
        let spec = ProcessSpec::new(&self.program)
            .args(&self.arguments)
            .cwd("/")
            .env(EnvPolicy::Clear(environment));
        let options = BackgroundTaskOptions {
            timeout: self.limits.most,
            output_bytes: NonZeroUsize::new(self.limits.answer_bytes).ok_or(NoAnswer::Broken)?,
            termination: TerminateOptions {
                grace: GracePeriod::new(Duration::ZERO),
                force_timeout: Some(Duration::from_secs(1)),
            },
        };
        let clock = Arc::new(SystemClock);
        let task = BackgroundTask::start(self.supervisor.clone(), spec, options, clock)
            .map_err(|_| NoAnswer::Broken)?;
        let task = EndsWithItsQuestion(task);
        let ended = tokio::select! {
            ended = task.0.wait() => ended,
            () = told(&mut stop) => {
                task.0.cancel();
                task.0.wait().await;
                return Err(NoAnswer::Stopped);
            }
        };
        match ended.cause {
            BackgroundTaskCause::Exited => {}
            BackgroundTaskCause::TimedOut => return Err(NoAnswer::Late),
            _ => return Err(NoAnswer::Broken),
        }
        let is_whole = ended.output.omitted_bytes == 0 && ended.output.stdout_closed;
        let went_well = ended.exit.as_ref().is_some_and(|exit| exit.code == Some(0));
        if !is_whole || !went_well {
            return Err(NoAnswer::Broken);
        }
        let printed: Vec<u8> = ended
            .output
            .tail
            .iter()
            .filter(|chunk| matches!(chunk.stream, OutputStream::Stdout))
            .flat_map(|chunk| chunk.bytes.iter().copied())
            .collect();
        serde_json::from_slice(&printed).map_err(|_| NoAnswer::Broken)
    }
}
