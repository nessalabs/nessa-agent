use std::sync::Arc;

use nessa_apis_core::{
    MAX_ANSWER_BYTES, MAX_QUESTION_BYTES, MOST_FOR_THE_PROGRAM, PROGRAM_WORD, QUESTION_VARIABLE,
};
use nessa_gateway_readers::infrastructure::{Limits, ProgramReader};

use crate::Looking;

pub const LIMITS: Limits = Limits {
    question_variable: QUESTION_VARIABLE,
    question_bytes: MAX_QUESTION_BYTES,
    answer_bytes: MAX_ANSWER_BYTES,
    most: MOST_FOR_THE_PROGRAM,
};

pub fn by_this_program() -> Option<Arc<Looking>> {
    let reader = ProgramReader::of_this_program(PROGRAM_WORD, LIMITS)
        .inspect_err(|why| tracing::error!(%why, "requests of a project can't be read this run"))
        .ok()?;
    Some(Looking::new(Arc::new(reader)))
}
