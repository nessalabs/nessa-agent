//! Private JSON-file adapters for endpoint publication and health correlation.

mod file;
pub mod listen_record;

pub use file::{FileEndpointDiscovery, FileEndpointPublication, ENDPOINT_FILE};
