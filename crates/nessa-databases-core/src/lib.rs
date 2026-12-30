#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod address;
mod env_file;
mod query;

pub use address::{Address, Place};
pub use env_file::addresses;
pub use query::{
    typed, Compare, Filter, Kind, Named, Order, TableQuery, Written, MAX_CELL_CHARS, MAX_FILTERS,
    MAX_SQL_BYTES, ROWS_IN_A_PART,
};
