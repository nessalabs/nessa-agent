//! Read external representations and hand their contents to the package validator.

pub(super) mod cedar;
pub(super) mod desktop_call;
pub(super) mod grants;
pub(super) mod inline;
pub(super) mod launcher;
pub(super) mod manifest;
pub(super) mod server;
pub(super) mod server_process;

#[cfg(feature = "disposable-store")]
pub(crate) mod installed_store;
