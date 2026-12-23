pub use crate::application::turn_telemetry::{at, turn_ended, turn_point, turn_resumed, turn_span};
use crate::domain::{DirectoryCapabilities, InvalidDirectoryGrant};

pub fn directory_capabilities(bits: u8) -> Result<DirectoryCapabilities, InvalidDirectoryGrant> {
    DirectoryCapabilities::from_bits(bits)
}

pub fn directory_facts(capabilities: DirectoryCapabilities) -> [bool; 3] {
    capabilities.facts()
}
