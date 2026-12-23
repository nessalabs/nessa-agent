//! Validated cloud connections, and Cloud Boxes as they are recorded.
mod agent37;
mod cloud_box;
mod workspace;
pub use agent37::{Agent37Account, Agent37Connection};
pub use cloud_box::{
    BoxMachine, CloudBoxEndpoint, CloudBoxEnrollment, CloudBoxError, CloudBoxId, CloudBoxList,
    CloudBoxName, CloudBoxRecord, CloudBoxState, CloudBoxSummary, CloudBoxUrl, OtherMachine, Power,
    RefusedFor, MAX_CLOUD_BOX_NAME_CHARS,
};
pub use workspace::{
    AccountName, BoatAccount, BoatConnection, BoatGrant, Cloud, CloudConnection, Failure, MadeFrom,
    PublicOrigin,
};
