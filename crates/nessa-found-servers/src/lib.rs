#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod mine;
mod platform;

use nessa_folder_reader::answers_once;
use nessa_found_servers_talk::{Answer, Question, MOST_FOR_THE_PROGRAM, QUESTION_VARIABLE};
use std::path::Path;
use std::process::ExitCode;

pub fn answer(question: &Question) -> Answer {
    let seen = Path::new(&question.folder)
        .canonicalize()
        .ok()
        .and_then(|folder| platform::seen(&folder));
    seen.map_or(Answer::CouldNotLook, |seen| {
        mine::found(seen, question.nessa)
    })
}

pub fn find_servers() -> ExitCode {
    answers_once(QUESTION_VARIABLE, MOST_FOR_THE_PROGRAM, |question| {
        question.as_ref().map_or(Answer::CouldNotLook, answer)
    })
}
