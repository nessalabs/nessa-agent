mod session;

pub(crate) use session::LingerOffer;
#[cfg(not(target_os = "linux"))]
pub(crate) use session::NotApplicableLinger;
#[cfg(target_os = "linux")]
pub(crate) use session::{LingerSession, LogindLinger};
