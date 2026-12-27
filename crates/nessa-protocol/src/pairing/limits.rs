use crate::protocol::MAX_PAYLOAD_BYTES;
use nessa_product_values::limits::MAX_RECORD_RESPONSE_BYTES;

pub const MAX_PROTECTED_REQUEST_BYTES: usize = MAX_PAYLOAD_BYTES as usize;
pub const MAX_PROTECTED_RESPONSE_BYTES: usize = MAX_RECORD_RESPONSE_BYTES;
