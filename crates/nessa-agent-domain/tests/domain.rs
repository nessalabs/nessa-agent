//! Domain tests are grouped by feature in the adjacent directory.

#[path = "domain/mod.rs"]
mod domain;

// Shared bounded Shepherd isolation for intentional process-level faults.
#[path = "../../../scripts/rust-test-support/subprocess.rs"]
mod subprocess;
