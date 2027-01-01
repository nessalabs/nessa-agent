use std::sync::Arc;

use nessa_found_servers_talk::{
    MAX_ANSWER_BYTES, MAX_QUESTION_BYTES, MOST_FOR_THE_PROGRAM, PROGRAM_WORD, QUESTION_VARIABLE,
};
use nessa_gateway_readers::infrastructure::{Limits, ProgramReader};

use crate::FoundServers;

pub const LIMITS: Limits = Limits {
    question_variable: QUESTION_VARIABLE,
    question_bytes: MAX_QUESTION_BYTES,
    answer_bytes: MAX_ANSWER_BYTES,
    most: MOST_FOR_THE_PROGRAM,
};

pub fn by_this_program() -> Option<Arc<FoundServers>> {
    if !cfg!(any(target_os = "linux", target_os = "macos")) {
        return None;
    }
    let looker = ProgramReader::of_this_program(PROGRAM_WORD, LIMITS)
        .inspect_err(|why| tracing::error!(%why, "servers can't be looked for this run"))
        .ok()?;
    Some(FoundServers::new(Arc::new(looker), std::process::id()))
}
