mod names;
mod service;

pub use names::{NotAName, Port, ServiceCommand, ServiceId, ServiceName};
pub use nessa_services_core::{Run, State};
pub use service::{Actor, Entry, Service, What};
