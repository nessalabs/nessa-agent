#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as here;

#[cfg(any(target_os = "macos", test))]
mod lsof;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as here;

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod nowhere;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
use nowhere as here;

mod mine;

use nessa_folder_reader::answers_once;
use nessa_found_servers_talk::{Answer, Question, MOST_FOR_THE_PROGRAM, QUESTION_VARIABLE};
use std::path::Path;
use std::process::ExitCode;

pub fn answer(question: &Question) -> Answer {
    let seen = Path::new(&question.folder)
        .canonicalize()
        .ok()
        .and_then(|folder| here::seen(&folder));
    seen.map_or(Answer::CouldNotLook, |seen| {
        mine::found(seen, question.nessa)
    })
}

pub fn find_servers() -> ExitCode {
    answers_once(QUESTION_VARIABLE, MOST_FOR_THE_PROGRAM, |question| {
        question.as_ref().map_or(Answer::CouldNotLook, answer)
    })
}
