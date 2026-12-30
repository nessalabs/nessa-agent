mod files;
mod program;

use std::{path::PathBuf, sync::Arc};

use nessa_auth_ports::application::ports::Clock;

use crate::reading::Reading;

pub use files::RecordFiles;
pub use program::ProgramReader;

pub fn by_this_program(record: PathBuf, clock: Arc<dyn Clock>) -> Option<Arc<Reading>> {
    let reader = ProgramReader::of_this_program()
        .inspect_err(|why| tracing::error!(%why, "databases can't be read this run"))
        .ok()?;
    let record = RecordFiles::new(record, clock);
    Some(Reading::new(Arc::new(reader), Arc::new(record)))
}
