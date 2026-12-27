//! Read external representations and hand their contents to the package validator.

pub(super) mod cedar;
pub(super) mod desktop_call;
pub(super) mod folder;
pub(super) mod grants;
pub(super) mod inline;
pub(super) mod launcher;
pub(super) mod lent_call;
pub(super) mod manifest;
mod named_once;
pub(crate) mod record_json;
pub(super) mod server;
pub(super) mod server_process;
pub(super) mod shipped;

#[cfg(feature = "disposable-store")]
pub(crate) mod installed_store;
#[cfg(feature = "disposable-store")]
pub(crate) mod record_store;
