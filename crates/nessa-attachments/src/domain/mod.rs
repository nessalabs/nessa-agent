pub mod aggregates;
pub mod entities;
mod error;
pub mod value_objects;

pub use aggregates::{BookFull, Issued, Redemption, TicketBook, TicketLimits};
pub use entities::{Hold, HoldState, RetiredFrom};
pub use error::AttachmentError;
pub use value_objects::{
    ArtifactId, Attachment, Caller, ImageModel, InvalidArtifactId, MediaType, TicketFingerprint,
    TicketLifetime, UploadMismatch, UploadTicket, TICKET_LIFETIME_MS,
};

#[cfg(test)]
#[path = "../../tests/domain.rs"]
mod tests;
