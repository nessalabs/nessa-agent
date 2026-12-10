//! ```text
//! SignedDevicesHttpClient --> DevicesControlClient (PUT/DELETE /v1/devices/self, signed by A_m)
//! VaultDirectoryStore     --> DirectoryStore (vault entry `nessa-cloud.directory`)
//! ```
mod http;
mod vault;

pub use http::SignedDevicesHttpClient;
pub use vault::VaultDirectoryStore;
