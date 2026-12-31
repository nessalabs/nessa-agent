#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod infrastructure;
mod part;
mod program;

pub use program::read_database;

use nessa_databases_talk::{
    Answer, Asked, Column, Database, Engine, Field, Found, PointsTo, Question, Refusal, Rows,
    Secret, TableName, Tables, MAX_ANSWER_BYTES, MOST_COLUMNS, MOST_DATABASES, MOST_FOR_A_READ,
    MOST_FOR_THE_PROGRAM, MOST_TABLES, QUESTION_VARIABLE,
};

use infrastructure::folder::{file_inside, find, open, Source};
use infrastructure::programs::ProgramsHere;
use infrastructure::{file, server, server_copy};
use nessa_databases_core::Address;
use std::path::Path;
use std::time::Duration;

pub fn answer(question: &Question) -> Answer {
    answer_within(question, MOST_FOR_A_READ)
}

pub fn answer_within(question: &Question, most: Duration) -> Answer {
    let answered = match question {
        Question::Find { folder } => Ok(Answer::Found {
            found: find(Path::new(folder)),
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
        Question::Copy { folder, source, to } => match open(Path::new(folder), source) {
            Some((_, Source::Sqlite(path))) => file::copy(&path, Path::new(to), most),
            Some((_, Source::Postgres(_))) => Err(Refusal::NotUnderstood),
            None => Err(Refusal::Gone),
        },
        Question::CopyServer {
            address,
            name,
            may_replace,
            most_ms,
        } => here(address).and_then(|address| {
            let most = Duration::from_millis(*most_ms);
            server_copy::copy(&ProgramsHere, &address, name, *may_replace, most)
        }),
        Question::DropServer {
            address,
            name,
            most_ms,
        } => here(address)
            .and_then(|address| server_copy::drop(&address, name, Duration::from_millis(*most_ms))),
        Question::PutBack {
            folder,
            source,
            from,
        } => match file_inside(Path::new(folder), source) {
            Some(file) => file::put_back(Path::new(from), &file, most),
            None => Err(Refusal::Gone),
        },
    };
    answered.unwrap_or_else(|refusal| Answer::Refused { refusal })
}

fn here(address: &Secret) -> Result<Address, Refusal> {
    let address = Address::read(&address.0).ok_or(Refusal::NotUnderstood)?;
    let is_here = address.place.is_here();
    is_here.then_some(address).ok_or(Refusal::Elsewhere)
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
