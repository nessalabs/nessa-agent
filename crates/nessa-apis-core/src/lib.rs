#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod file;
mod talk;
mod values;

pub use file::{requests, FileRequest, Name, RequestText};
pub use talk::{
    Answer, Found, Listed, Question, Refusal, MAX_ANSWER_BYTES, MAX_FILE_CHARS, MAX_METHOD_CHARS,
    MAX_QUESTION_BYTES, MAX_SHOWN_CHARS, MAX_TEXT_BYTES, MOST_FOR_THE_PROGRAM, MOST_REQUESTS,
    PROGRAM_WORD, QUESTION_VARIABLE,
};
pub use values::TooLarge;
