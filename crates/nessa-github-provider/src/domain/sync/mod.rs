//! A scope's sync position. [`cursor::Bookmark`] is the only state a sync
//! keeps between calls, and it travels inside the opaque cursor the gateway
//! saves; the provider keeps nothing of its own per scope.
pub mod cursor;
