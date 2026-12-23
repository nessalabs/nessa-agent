#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod api;
mod app_api;

pub use api::GithubHttps;
