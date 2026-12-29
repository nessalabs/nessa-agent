#![allow(clippy::disallowed_types)]

use std::{
    ffi::OsString, future::Future, io, path::PathBuf, pin::Pin, process::Stdio, sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use nessa_timer::clock;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::Command,
};
use zeroize::Zeroizing;

use crate::domain::Kept;

pub struct Program {
    pub path: PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(OsString, OsString)>,
    pub input: Zeroizing<Vec<u8>>,
    pub time: Duration,
    pub keep: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ended {
    pub code: Option<i32>,
    pub stdout: Kept,
    pub stderr: Kept,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProgramError {
    NotStarted(String),
    TimedOut,
    Lost(String),
}

pub type ProgramEnv =
    Arc<dyn Fn() -> Pin<Box<dyn Future<Output = Vec<(OsString, OsString)>> + Send>> + Send + Sync>;

#[async_trait]
pub trait Programs: Send + Sync + 'static {
    async fn run(&self, program: Program) -> Result<Ended, ProgramError>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemPrograms;

async fn keep(mut from: impl AsyncRead + Unpin, most: usize) -> io::Result<Kept> {
    let mut kept = Kept::default();
    let mut part = vec![0; 16 * 1024];
    loop {
        let read = from.read(&mut part).await?;
        if read == 0 {
            return Ok(kept);
        }
        let room = most - kept.bytes.len();
        kept.bytes.extend_from_slice(&part[..read.min(room)]);
        kept.cut |= read > room;
    }
}

#[async_trait]
impl Programs for SystemPrograms {
    async fn run(&self, program: Program) -> Result<Ended, ProgramError> {
        let mut child = Command::new(&program.path)
            .args(&program.args)
            .env_clear()
            .envs(program.env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| {
                ProgramError::NotStarted(format!("{}: {error}", program.path.display()))
            })?;
        let (Some(mut stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(ProgramError::Lost("the program has no pipes".to_owned()));
        };
        let input = program.input;
        let write = async move {
            match stdin.write_all(&input).await {
                Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(error),
                _ => Ok(()),
            }
        };
        let whole = async {
            let ((), stdout, stderr) = tokio::try_join!(
                write,
                keep(stdout, program.keep),
                keep(stderr, program.keep)
            )?;
            let code = child.wait().await?.code();
            io::Result::Ok(Ended {
                code,
                stdout,
                stderr,
            })
        };
        match clock::timeout(program.time, whole).await {
            Ok(Ok(ended)) => Ok(ended),
            Ok(Err(error)) => Err(ProgramError::Lost(error.to_string())),
            Err(_) => Err(ProgramError::TimedOut),
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn shell(script: &str, input: &[u8], time: Duration) -> Program {
        Program {
            path: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            env: vec![("SEEN".into(), "yes".into())],
            input: Zeroizing::new(input.to_vec()),
            time,
            keep: 64 * 1024,
        }
    }

    const SOON: Duration = Duration::from_secs(20);

    #[tokio::test]
    async fn a_program_gets_its_input_and_only_its_environment() {
        let ended = SystemPrograms
            .run(shell(
                "cat; echo $SEEN$CARGO_PKG_NAME >&2; exit 3",
                b"in",
                SOON,
            ))
            .await
            .unwrap();
        assert_eq!(ended.code, Some(3));
        assert_eq!(ended.stdout.bytes, b"in");
        assert_eq!(ended.stderr.bytes, b"yes\n");
    }

    #[tokio::test]
    async fn output_past_the_bound_is_read_and_cut() {
        for (bytes, cut) in [
            (64 * 1024, false),
            (64 * 1024 + 1, true),
            (1024 * 1024, true),
        ] {
            let script = format!("head -c {bytes} /dev/zero");
            let ended = SystemPrograms.run(shell(&script, b"", SOON)).await.unwrap();
            assert_eq!(ended.code, Some(0));
            assert_eq!(ended.stdout.bytes.len(), 64 * 1024);
            assert_eq!(ended.stdout.cut, cut, "{bytes}");
        }
    }

    #[tokio::test]
    async fn unread_input_time_and_a_missing_program_are_told_apart() {
        let big = vec![0; 4 * 1024 * 1024];
        let ended = SystemPrograms.run(shell("exit 0", &big, SOON)).await;
        assert_eq!(ended.unwrap().code, Some(0));
        let slow = shell("exec sleep 30", b"", Duration::from_millis(100));
        assert_eq!(SystemPrograms.run(slow).await, Err(ProgramError::TimedOut));
        let mut missing = shell("", b"", SOON);
        missing.path = "/no/such/program".into();
        assert!(matches!(
            SystemPrograms.run(missing).await,
            Err(ProgramError::NotStarted(_))
        ));
    }
}
