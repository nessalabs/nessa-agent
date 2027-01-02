mod ports;
mod records;

pub use ports::{
    BackgroundCallMatcher, BackgroundCalls, BackgroundCleanupFailure, BackgroundRun,
    BackgroundRunner, BackgroundStore, BackgroundTarget, BackgroundTaskError,
};
pub use records::{BackgroundRecord, BackgroundSource};

pub const MAX_BACKGROUND_TASKS: usize = 32;
pub const MAX_CONVERSATION_BACKGROUND_TASKS: usize = 4;

pub const BACKGROUND_SERVER: &str = "nessa-background";
pub const BACKGROUND_START: &str = "start";
