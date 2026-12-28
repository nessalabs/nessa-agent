//! What a host supplies so one agent can own others: storage, audit and children.
#![deny(missing_docs)]

mod failure;
mod ports;

pub use failure::OwnershipFailure;
pub use ports::{
    BindResourcesFailure, BindResourcesRefusal, ChildFactory, ChildResources, InitialSubmit,
    LiveRoom, OwnershipAudit, OwnershipStore, PortFailure, PrepareFailure, PrepareRequest,
    PreparedChild, ResourceReport,
};
