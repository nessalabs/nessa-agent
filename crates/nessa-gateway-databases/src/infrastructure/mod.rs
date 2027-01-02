mod files;

use std::{path::PathBuf, sync::Arc};

use nessa_auth_ports::application::ports::Clock;
use nessa_databases_talk::{
    MAX_ANSWER_BYTES, MAX_QUESTION_BYTES, MOST_FOR_THE_PROGRAM, PROGRAM_WORD, QUESTION_VARIABLE,
};
use nessa_gateway_readers::infrastructure::{Limits, ProgramReader};

use crate::copying::Copying;
use crate::reading::Reading;

pub use files::RecordFiles;

pub const LIMITS: Limits = Limits {
    question_variable: QUESTION_VARIABLE,
    question_bytes: MAX_QUESTION_BYTES,
    answer_bytes: MAX_ANSWER_BYTES,
    most: MOST_FOR_THE_PROGRAM,
};

pub fn copying_by_this_program() -> Option<Copying> {
    let reader = ProgramReader::of_this_program(PROGRAM_WORD, LIMITS)
        .inspect_err(|why| tracing::error!(%why, "databases can't be copied this run"))
        .ok()?;
    Some(Copying::new(Arc::new(reader)))
}

pub fn by_this_program(record: PathBuf, clock: Arc<dyn Clock>) -> Option<Arc<Reading>> {
    let reader = ProgramReader::of_this_program(PROGRAM_WORD, LIMITS)
        .inspect_err(|why| tracing::error!(%why, "databases can't be read this run"))
        .ok()?;
    let record = RecordFiles::new(record, clock);
    Some(Reading::new(Arc::new(reader), Arc::new(record)))
}
