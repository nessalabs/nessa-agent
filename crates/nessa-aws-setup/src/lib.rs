#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod domain;

pub use domain::{
    ChangeSetId, Effect, Event, ExecuteAnswer, Failure, Offer, Run, Seen, Settled, Setup, Step,
};
