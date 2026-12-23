//! Dispatch and socket admission share the exhaustive read-refusal wire conversion, `refusal_code`.
mod dispatch;
pub(super) mod probe;
pub(super) use dispatch::{dispatch, refusal_code};
