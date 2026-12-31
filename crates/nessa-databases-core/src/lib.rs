#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod address;
mod env_entries;
mod env_file;
mod file_address;
mod query;

pub use address::{Address, Place};
pub use env_entries::{learn, Known};
pub use env_file::{addresses, is_env};
pub use file_address::{
    database_it_is_beside, is_named_as_sqlite, with_files_elsewhere, BESIDE_SQLITE, SQLITE_START,
};
pub use query::{
    typed, Compare, Filter, Kind, Named, Order, TableQuery, Written, MAX_CELL_CHARS, MAX_FILTERS,
    MAX_SQL_BYTES, ROWS_IN_A_PART,
};
