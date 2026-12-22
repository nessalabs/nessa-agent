#![allow(clippy::disallowed_types)]

use super::app_script::{read_answer, Ending, Given, MOVING_COMMAND};
use super::live_http::MOST_CONTENT_BYTES;
use crate::application::{AppChange, AppMoving, Bytes, MovingProblem};
use async_trait::async_trait;
use nessa_timer::clock;
use std::io;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::task::spawn_blocking;

const ROOM_FOR_THE_LOCK: usize = 1 << 10;
const MOST_ANSWER_BYTES: usize = MOST_CONTENT_BYTES - ROOM_FOR_THE_LOCK;

#[derive(Clone, Copy, Debug)]
pub struct MovingLimits {
    pub given_bytes: usize,
    pub memory_bytes: usize,
    pub answer_bytes: usize,
    pub time: Duration,
}

impl Default for MovingLimits {
    fn default() -> Self {
        Self {
            given_bytes: 128 << 20,
            memory_bytes: 1 << 30,
            answer_bytes: MOST_ANSWER_BYTES,
            time: Duration::from_secs(120),
        }
    }
}

struct Engine(Child);

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub struct ProcessAppMoving {
    program: PathBuf,
    limits: MovingLimits,
    one_at_a_time: Semaphore,
}

impl ProcessAppMoving {
    pub fn new(program: PathBuf, limits: MovingLimits) -> Self {
        Self {
            program,
            limits,
            one_at_a_time: Semaphore::new(1),
        }
    }

    async fn answer(&self, given: Given) -> io::Result<(Ending, Bytes)> {
        let started = Command::new(&self.program)
            .arg(MOVING_COMMAND)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut engine = Engine(started?);
        let pipes = engine.0.stdin.take().zip(engine.0.stdout.take());
        let (mut stdin, mut stdout) = pipes.ok_or(io::ErrorKind::BrokenPipe)?;
        let most = self.limits.answer_bytes;
        let talk = spawn_blocking(move || {
            given.write(&mut stdin)?;
            read_answer(&mut stdout, most)
        });
        let answer = clock::timeout(self.limits.time, talk).await;
        answer.map_err(|_| io::ErrorKind::TimedOut)??
    }
}

#[async_trait]
impl AppMoving for ProcessAppMoving {
    fn most_given_bytes(&self) -> usize {
        self.limits.given_bytes
    }

    async fn moved(
        &self,
        saved: Option<Bytes>,
        changes: Vec<AppChange>,
        keeps_comments: bool,
    ) -> Result<Bytes, MovingProblem> {
        let turn = self.one_at_a_time.acquire().await;
        let _turn = turn.map_err(|_| MovingProblem::NotMoved)?;
        let given = Given {
            memory_bytes: self.limits.memory_bytes,
            saved,
            changes,
            keeps_comments,
        };
        match self.answer(given).await {
            Ok((Ending::Moved, moved)) => Ok(moved),
            Ok((Ending::SavedCopyUnreadable, _)) => Err(MovingProblem::SavedCopyUnreadable),
            Ok((ending, _)) => {
                tracing::warn!(?ending, "an app's content was not moved");
                Err(MovingProblem::NotMoved)
            }
            Err(problem) => {
                tracing::warn!(%problem, "an app's content was not moved");
                Err(MovingProblem::NotMoved)
            }
        }
    }
}
