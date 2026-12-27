use nessa_product_values::limits::{PASSIVE_DELIVERY_TIMEOUT_MS, PASSIVE_READ_TIMEOUT_MS};
use std::time::Duration;

pub const PASSIVE_READ_TIMEOUT: Duration = Duration::from_millis(PASSIVE_READ_TIMEOUT_MS);
pub const RECORD_SEND_TIMEOUT: Duration = Duration::from_millis(PASSIVE_DELIVERY_TIMEOUT_MS);
