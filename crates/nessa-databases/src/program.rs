use crate::{answer, Answer, Refusal, MOST_FOR_THE_PROGRAM, QUESTION_VARIABLE};
use nessa_folder_reader::answers_once;
use std::process::ExitCode;

pub fn read_database() -> ExitCode {
    answers_once(QUESTION_VARIABLE, MOST_FOR_THE_PROGRAM, |question| {
        question.as_ref().map_or(
            Answer::Refused {
                refusal: Refusal::NotUnderstood,
            },
            answer,
        )
    })
}
