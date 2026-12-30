#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod found;

use nessa_apis_core::{Answer, Question, Refusal, MOST_FOR_THE_PROGRAM, QUESTION_VARIABLE};
use nessa_folder_reader::answers_once;
use std::path::Path;
use std::process::ExitCode;

pub fn answer(question: &Question) -> Answer {
    match question {
        Question::List { folder } => Answer::Found {
            found: found::list(Path::new(folder)),
        },
        Question::Get { folder, id } => found::text(Path::new(folder), id).map_or_else(
            |refusal| Answer::Refused { refusal },
            |(text, mark)| Answer::Text { text, mark },
        ),
    }
}

pub fn read_apis() -> ExitCode {
    answers_once(QUESTION_VARIABLE, MOST_FOR_THE_PROGRAM, |question| {
        question.as_ref().map_or(
            Answer::Refused {
                refusal: Refusal::NotUnderstood,
            },
            answer,
        )
    })
}
