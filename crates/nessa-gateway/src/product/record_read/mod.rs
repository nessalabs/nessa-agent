//! Authorized record routing. The bounded wire representation is
//! `nessa_product_codecs::record_read`.
//! Dispatch and socket admission share the exhaustive read-refusal wire conversion, `refusal_code`.
mod dispatch;
pub(super) mod probe;
pub(super) use dispatch::{dispatch, refusal_code};
