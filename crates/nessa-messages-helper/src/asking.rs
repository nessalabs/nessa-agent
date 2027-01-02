#![allow(clippy::disallowed_types)]

use std::{
    io::{self, Read, Write},
    path::PathBuf,
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio},
    time::Duration,
};

use nessa_messages::{
    Behind, Chat, Library, Message, Missing, NotSent, Outcome, Part, Person, Refused, Sender, Which,
};
use nessa_messages_apple::finished;

use super::{Answer, Ask, LONGEST_SENDING, MESSAGES, MOST_ANSWERED};

const MOST_TOLD: u64 = 2000;

pub struct ByTheApp {
    program: PathBuf,
    home: PathBuf,
    longest: Duration,
}

impl ByTheApp {
    pub fn new(program: PathBuf, home: PathBuf, longest: Duration) -> Self {
        Self {
            program,
            home,
            longest,
        }
    }

    fn start(&self) -> Result<Child, String> {
        Command::new(&self.program)
            .arg(MESSAGES)
            .env_clear()
            .env("HOME", &self.home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("{}: {error}", self.program.display()))
    }

    fn ask(&self, ask: &Ask) -> Result<Answer, String> {
        answered(self.start()?, ask, self.longest)
    }
}

fn answered(mut child: Child, ask: &Ask, longest: Duration) -> Result<Answer, String> {
    let asked = serde_json::to_vec(ask).map_err(|error| error.to_string())?;
    let pipes = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let (ended, talked) = finished(child, move || talk(pipes, &asked), longest)
        .ok_or_else(|| "Nessa took too long to read the messages".to_owned())?;
    let (answered, why) =
        talked.map_err(|error| format!("Nessa broke off while reading the messages: {error}"))?;
    if !ended.success() {
        return Err(format!("Nessa could not read the messages, {ended}: {why}"));
    }
    serde_json::from_slice(&answered).map_err(|error| error.to_string())
}

type Pipes = (Option<ChildStdin>, Option<ChildStdout>, Option<ChildStderr>);

fn talk((input, output, trouble): Pipes, asked: &[u8]) -> io::Result<(Vec<u8>, String)> {
    let written = input.map_or(Ok(()), |mut input| input.write_all(asked));
    let (mut answered, mut why) = (Vec::new(), Vec::new());
    if let Some(output) = output {
        output.take(MOST_ANSWERED).read_to_end(&mut answered)?;
    }
    if let Some(trouble) = trouble {
        trouble.take(MOST_TOLD).read_to_end(&mut why)?;
    }
    if why.is_empty() {
        written?;
    }
    let why = String::from_utf8_lossy(&why).trim().to_owned();
    Ok((answered, why))
}

fn odd<T>(answer: Result<Answer, String>) -> Result<T, Refused> {
    Err(Refused::Failed(match answer {
        Ok(_) => "Nessa answered something else about the messages".to_owned(),
        Err(why) => why,
    }))
}

impl Library for ByTheApp {
    fn missing(&self) -> Result<Option<Missing>, Refused> {
        match self.ask(&Ask::Missing) {
            Ok(Answer::Missing(missing)) => missing,
            other => odd(other),
        }
    }

    fn people(&self, words: &str, most: usize) -> Result<(Vec<Person>, bool), Refused> {
        let words = words.to_owned();
        match self.ask(&Ask::People { words, most }) {
            Ok(Answer::People(people)) => people,
            other => odd(other),
        }
    }

    fn behind(&self, address: &str) -> Result<Behind, Refused> {
        let address = address.to_owned();
        match self.ask(&Ask::Behind { address }) {
            Ok(Answer::Behind(behind)) => behind,
            other => odd(other),
        }
    }

    fn chats(
        &self,
        words: Option<&str>,
        unread: bool,
        most: usize,
    ) -> Result<(Vec<Chat>, bool), Refused> {
        let words = words.map(str::to_owned);
        match self.ask(&Ask::Chats {
            words,
            unread,
            most,
        }) {
            Ok(Answer::Chats(chats)) => chats,
            other => odd(other),
        }
    }

    fn messages(&self, which: &Which) -> Result<Part<Message>, Refused> {
        match self.ask(&Ask::Messages(which.clone())) {
            Ok(Answer::Messages(messages)) => messages,
            other => odd(other),
        }
    }
}

impl Sender for ByTheApp {
    fn send(&self, to: &str, text: &str) -> Outcome {
        let ask = Ask::Send {
            to: to.to_owned(),
            text: text.to_owned(),
        };
        let child = match self.start() {
            Ok(child) => child,
            Err(why) => return Outcome::NotSent(NotSent::Failed(why)),
        };
        match answered(child, &ask, LONGEST_SENDING) {
            Ok(Answer::Sent(outcome)) => outcome,
            _ => Outcome::Unknown,
        }
    }
}
