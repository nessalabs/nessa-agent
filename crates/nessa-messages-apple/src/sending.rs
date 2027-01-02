#![allow(clippy::disallowed_types)]

use std::{
    io::Read,
    path::PathBuf,
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use nessa_messages::{exactly_the_same, Library, NotSent, Outcome, Sender};
use nessa_timer::clock::os;

use super::OnThisMac;

pub const OSASCRIPT: &str = "/usr/bin/osascript";
pub const WAITS_FOR_A_YES: Duration = Duration::from_secs(40);
pub const WAITS_FOR_MESSAGES: Duration = Duration::from_secs(15);

const MOST_TOLD: u64 = 2000;
const MOST_CHATS: usize = 100_000;
const BETWEEN_LOOKS: Duration = Duration::from_millis(5);

const WELL: i64 = 0;
const NOT_ALLOWED: i64 = -1743;
const SURELY_NOT_SENT: [i64; 3] = [-600, -1728, -10814];

const MAY_IT: &str = r#"try
tell application "Messages" to count windows
return "0"
on error errorText number errorNumber
return (errorNumber as text) & linefeed & errorText
end try"#;
const TO_A_TALK: &str = r#"on run {theTalk, theText}
try
tell application "Messages" to send theText to chat id theTalk
return "0"
on error errorText number errorNumber
return (errorNumber as text) & linefeed & errorText
end try
end run"#;
const TO_AN_ADDRESS: &str = r#"on run {theAddress, theText}
try
tell application "Messages"
set theAccount to first account whose service type is iMessage and enabled is true
send theText to participant theAddress of theAccount
end tell
return "0"
on error errorText number errorNumber
return (errorNumber as text) & linefeed & errorText
end try
end run"#;

pub struct ThroughMessages {
    program: PathBuf,
    library: OnThisMac,
    yes_within: Duration,
}

enum Ran {
    Well,
    Refused { number: i64, why: String },
    Broken(String),
    TooLong,
}

impl ThroughMessages {
    pub fn new(program: PathBuf, library: OnThisMac, yes_within: Duration) -> Self {
        Self {
            program,
            library,
            yes_within,
        }
    }

    fn run(&self, script: &str, given: &[&str], within: Duration) -> Ran {
        let started = Command::new(&self.program)
            .args(["-e", script])
            .args(given)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        match started {
            Ok(child) => ran(child, within),
            Err(error) => Ran::Broken(error.to_string()),
        }
    }

    fn talk_with(&self, to: &str) -> Option<String> {
        let (chats, _) = self.library.chats(None, false, MOST_CHATS).ok()?;
        chats
            .into_iter()
            .find(|chat| match chat.people.as_slice() {
                [(address, _)] => !chat.group && exactly_the_same(address, to),
                _ => false,
            })
            .map(|chat| chat.id)
    }
}

fn plainly(to: &str) -> String {
    if to.contains('@') {
        return to.to_owned();
    }
    let digits = to.chars().filter(char::is_ascii_digit);
    to.chars()
        .filter(|each| *each == '+')
        .take(1)
        .chain(digits)
        .collect()
}

pub fn finished<T: Send + 'static>(
    mut child: Child,
    talk: impl FnOnce() -> T + Send + 'static,
    within: Duration,
) -> Option<(ExitStatus, T)> {
    let until = os::now() + within;
    let (told, heard) = mpsc::channel();
    thread::spawn(move || told.send(talk()));
    let talked = heard.recv_timeout(within);
    let ended = loop {
        match child.try_wait() {
            Ok(Some(ended)) => break Some(ended),
            Ok(None) if os::now() < until => os::sleep(BETWEEN_LOOKS),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    ended.zip(talked.ok())
}

fn ran(mut child: Child, within: Duration) -> Ran {
    let (answer, trouble) = (child.stdout.take(), child.stderr.take());
    let talk = move || (words(answer), words(trouble));
    match finished(child, talk, within) {
        None => Ran::TooLong,
        Some((ended, (answer, _))) if ended.success() => answered(&answer),
        Some((_, (_, trouble))) => Ran::Broken(trouble),
    }
}

fn words(from: Option<impl Read>) -> String {
    let mut words = Vec::new();
    if let Some(from) = from {
        let _ = from.take(MOST_TOLD).read_to_end(&mut words);
    }
    String::from_utf8_lossy(&words).trim().to_owned()
}

fn answered(answer: &str) -> Ran {
    let (number, why) = answer.split_once('\n').unwrap_or((answer, ""));
    match number.trim().parse() {
        Ok(WELL) => Ran::Well,
        Ok(number) => Ran::Refused {
            number,
            why: why.to_owned(),
        },
        Err(_) => Ran::Broken(answer.to_owned()),
    }
}

fn refused(number: i64, why: String) -> Outcome {
    Outcome::NotSent(if number == NOT_ALLOWED {
        NotSent::NotAllowed
    } else {
        NotSent::Failed(why)
    })
}

impl Sender for ThroughMessages {
    fn send(&self, to: &str, text: &str) -> Outcome {
        let failed = |why: String| Outcome::NotSent(NotSent::Failed(why));
        if to.starts_with('-') {
            return failed("that is no number or address".to_owned());
        }
        match self.run(MAY_IT, &[], self.yes_within) {
            Ran::Well => {}
            Ran::TooLong => return Outcome::NotSent(NotSent::WaitsForTheirYes),
            Ran::Refused { number, why } => return refused(number, why),
            Ran::Broken(why) => return failed(why),
        }
        let plain = plainly(to);
        let talk = self.talk_with(to);
        let (script, whom) = match &talk {
            Some(talk) => (TO_A_TALK, talk.as_str()),
            None => (TO_AN_ADDRESS, plain.as_str()),
        };
        match self.run(script, &[whom, text], WAITS_FOR_MESSAGES) {
            Ran::Well => Outcome::Sent,
            Ran::Refused { number, why }
                if number == NOT_ALLOWED || SURELY_NOT_SENT.contains(&number) =>
            {
                refused(number, why)
            }
            Ran::Refused { .. } | Ran::Broken(_) | Ran::TooLong => Outcome::Unknown,
        }
    }
}
