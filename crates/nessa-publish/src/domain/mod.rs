mod ids;
mod link;
mod problem;
mod record;

pub use nessa_publish_core::bounds::{is_name, is_note};

pub use ids::{digest, request_id};
pub use link::{is_made_as, is_named, link, public_address, same_address};
pub use problem::{Elsewhere, PageProblem, Refused, ServiceProblem};
pub use record::{
    has_access, mode_of, name_of, Asked, Making, Moving, PageRecord, PageSlot, ReleaseNote,
    RequestRecord, SwitchCall,
};
