use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_databases_talk::{
    Answer, Question, Refusal, MAX_ANSWER_BYTES, MAX_QUESTION_BYTES, MOST_FOR_THE_PROGRAM,
    PROGRAM_WORD, QUESTION_VARIABLE,
};
use shepherd::{
    BackgroundTask, BackgroundTaskCause, BackgroundTaskOptions, EnvPolicy, GracePeriod,
    OutputStream, ProcessSpec, ProcessSupervisor, SupervisorBuilder, SystemClock, TerminateOptions,
};

use crate::reading::{NoAnswer, Reader, Stop};

pub struct ProgramReader {
    supervisor: ProcessSupervisor,
    program: PathBuf,
    arguments: Vec<OsString>,
    most: Duration,
}

impl ProgramReader {
    pub fn new(program: PathBuf, arguments: Vec<OsString>) -> Self {
        Self {
            supervisor: SupervisorBuilder::new().build(),
            program,
            arguments,
            most: MOST_FOR_THE_PROGRAM,
        }
    }

    pub fn of_this_program() -> std::io::Result<Self> {
        Ok(Self::new(
            std::env::current_exe()?,
            vec![PROGRAM_WORD.into()],
        ))
    }

    #[must_use]
    pub fn within(self, most: Duration) -> Self {
        Self { most, ..self }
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
impl Reader for ProgramReader {
    async fn read(&self, question: &Question, mut stop: Stop) -> Result<Answer, NoAnswer> {
        if *stop.borrow() {
            return Err(NoAnswer::Stopped);
        }
        let question = serde_json::to_string(question).map_err(|_| NoAnswer::Broken)?;
        if question.len() > MAX_QUESTION_BYTES {
            let refusal = Refusal::NotUnderstood;
            return Ok(Answer::Refused { refusal });
        }
        let environment = vec![(QUESTION_VARIABLE.into(), question.into())];
        let spec = ProcessSpec::new(&self.program)
            .args(&self.arguments)
            .cwd("/")
            .env(EnvPolicy::Clear(environment));
        let options = BackgroundTaskOptions {
            timeout: self.most,
            output_bytes: NonZeroUsize::new(MAX_ANSWER_BYTES).expect("an answer has a size"),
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
