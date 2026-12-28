#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod application;
pub mod domain;
pub mod entrypoint;
pub mod infrastructure;

#[cfg(test)]
#[path = "../tests/verification.rs"]
mod verification_tests;

#[cfg(test)]
#[path = "../tests/verification_format.rs"]
mod verification_format_tests;

#[cfg(test)]
#[path = "../tests/verification_directory.rs"]
mod verification_directory_tests;

#[cfg(test)]
#[path = "../tests/verification_metadata.rs"]
mod verification_metadata_tests;

#[cfg(test)]
#[path = "../tests/restore_planning.rs"]
mod restore_planning_tests;
