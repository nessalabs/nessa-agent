mod access;
mod ids;
mod link;
mod problem;
mod record;

pub use nessa_publish_core::bounds::{is_name, is_note};

pub use access::{content_of, Access, Page};
pub use ids::{digest, request_id};
pub use link::{is_made_as, is_named, link, public_address, same_address, whole_link};
pub use problem::{Elsewhere, PageProblem, Refused, ServiceProblem};
pub use record::{
    Asked, Making, Moving, PageRecord, PageSlot, ReleaseNote, RequestRecord, SwitchCall,
};
