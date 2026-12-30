#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod file;
mod values;

pub use file::{requests, FileRequest, Name, RequestText};
pub use values::TooLarge;
