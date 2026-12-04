//! Adapters of this crate's ports that need no outside service.

pub mod memory_lease;
mod term_tasks;

pub use memory_lease::MemoryLease;
pub use term_tasks::TermTasks;
