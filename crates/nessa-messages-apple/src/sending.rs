#![allow(clippy::disallowed_types)]

use std::{
    io::Read,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use nessa_messages::{exactly_the_same, Library, NotSent, Outcome, Sender};

use super::OnThisMac;

pub const OSASCRIPT: &str = "/usr/bin/osascript";
pub const WAITS_FOR_A_YES: Duration = Duration::from_secs(40);
pub const WAITS_FOR_MESSAGES: Duration = Duration::from_secs(15);

const MOST_TOLD: u64 = 2000;
const MOST_CHATS: usize = 100_000;
const NOT_ALLOWED: &str = "(-1743)";
const SURELY_NOT_SENT: [&str; 3] = ["(-600)", "(-1728)", "(-10814)"];

const MAY_IT: &str = r#"tell application "Messages" to count windows"#;
const TO_A_TALK: &str = r#"on run {talk, words}
tell application "Messages" to send words to chat id talk
end run"#;
const TO_AN_ADDRESS: &str = r#"on run {who, words}
tell application "Messages"
set theirs to first account whose service type is iMessage and enabled is true
send words to participant who of theirs
end tell
end run"#;

pub struct ThroughMessages {
    program: PathBuf,
    library: OnThisMac,
    yes_within: Duration,
}

enum Ran {
    Well,
    Badly(String),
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
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn();
        match started {
            Ok(child) => ended(child, within),
            Err(error) => Ran::Badly(error.to_string()),
        }
    }

    fn talk_with(&self, to: &str) -> Option<String> {
        let (chats, _) = self.library.chats(false, MOST_CHATS).ok()?;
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

fn ended(mut child: Child, within: Duration) -> Ran {
    let (told, heard) = mpsc::channel();
    let trouble = child.stderr.take();
    thread::spawn(move || {
        let mut why = Vec::new();
        if let Some(trouble) = trouble {
            let _ = trouble.take(MOST_TOLD).read_to_end(&mut why);
        }
        told.send(String::from_utf8_lossy(&why).trim().to_owned())
    });
    let Ok(why) = heard.recv_timeout(within) else {
        let _ = child.kill();
        let _ = child.wait();
        return Ran::TooLong;
    };
    match child.wait() {
        Ok(ended) if ended.success() => Ran::Well,
        _ => Ran::Badly(why),
    }
}

impl Sender for ThroughMessages {
    fn send(&self, to: &str, text: &str) -> Outcome {
        let refused = |why: String| {
            Outcome::NotSent(if why.contains(NOT_ALLOWED) {
                NotSent::NotAllowed
            } else {
                NotSent::Failed(why)
            })
        };
        if to.starts_with('-') {
            return refused("that is no number or address".to_owned());
        }
        match self.run(MAY_IT, &[], self.yes_within) {
            Ran::Well => {}
            Ran::TooLong => return Outcome::NotSent(NotSent::WaitsForTheirYes),
            Ran::Badly(why) => return refused(why),
        }
        let plain = plainly(to);
        let talk = self.talk_with(to);
        let (script, whom) = match &talk {
            Some(talk) => (TO_A_TALK, talk.as_str()),
            None => (TO_AN_ADDRESS, plain.as_str()),
        };
        match self.run(script, &[whom, text], WAITS_FOR_MESSAGES) {
            Ran::Well => Outcome::Sent,
            Ran::Badly(why)
                if why.contains(NOT_ALLOWED)
                    || SURELY_NOT_SENT.iter().any(|code| why.contains(code)) =>
            {
                refused(why)
            }
            Ran::Badly(_) | Ran::TooLong => Outcome::Unknown,
        }
    }
}
