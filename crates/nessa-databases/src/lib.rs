#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod infrastructure;
mod part;
mod program;
mod talk;

pub use program::{run, MOST_FOR_THE_PROGRAM};
pub use talk::{
    Answer, Asked, Column, Database, Engine, Field, Filter, Order, PointsTo, Question, Refusal,
    Rows, Sort, Table, Test, MAX_ANSWER_BYTES, MAX_MESSAGE_CHARS,
};

use infrastructure::folder::{find, open, Source};
use infrastructure::{file, server};
use std::path::Path;
use std::time::Duration;

pub const QUESTION_VARIABLE: &str = "NESSA_DATABASE_QUESTION";
pub const MOST_FOR_A_READ: Duration = Duration::from_secs(10);

pub fn answer(question: &Question) -> Answer {
    answer_within(question, MOST_FOR_A_READ)
}

pub fn answer_within(question: &Question, most: Duration) -> Answer {
    let answered = match question {
        Question::Find { folder } => Ok(Answer::Found {
            databases: find(Path::new(folder)),
        }),
        Question::Tables { folder, database } => match opened(folder, database) {
            Ok(Source::Postgres(address)) => server::tables(&address, most),
            Ok(Source::Sqlite(path)) => file::tables(&path, most),
            Err(refusal) => Err(refusal),
        },
        Question::Rows {
            folder,
            database,
            asked,
            from,
        } => match opened(folder, database) {
            Ok(Source::Postgres(address)) => server::rows(&address, asked, *from, most),
            Ok(Source::Sqlite(path)) => file::rows(&path, asked, *from, most),
            Err(refusal) => Err(refusal),
        },
    };
    answered.unwrap_or_else(|refusal| Answer::Refused { refusal })
}

fn opened(folder: &str, database: &Database) -> Result<Source, Refusal> {
    let (now, source) = open(Path::new(folder), &database.source).ok_or(Refusal::Gone)?;
    if !now.is_here {
        return Err(Refusal::Elsewhere);
    }
    if now != *database {
        return Err(Refusal::AnotherNow);
    }
    Ok(source)
}
