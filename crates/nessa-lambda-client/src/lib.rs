#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod client;
mod error;
mod models;

pub use client::{LambdaClient, Pace, LAMBDA_API};
pub use error::{LambdaError, Reason, Refused};
pub use models::{
    Filesystem, FilesystemMount, Image, ImageChoice, Instance, InstanceStatus, InstanceType,
    Launch, Offered, Region, Specs, SshKey, SshKeyPair, Tag,
};
