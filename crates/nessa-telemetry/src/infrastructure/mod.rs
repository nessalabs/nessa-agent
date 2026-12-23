//! Sinks for real backends.
#[cfg(feature = "otel")]
mod otel;
mod run_log;
#[cfg(feature = "http")]
mod service_call;

#[cfg(feature = "otel")]
pub use otel::{OtelSettings, OtelSink, OtelUnavailable};
pub use run_log::{RunLog, RUN_LOG_BYTES};
#[cfg(feature = "http")]
pub use service_call::{send_to, ServiceAnswer};
