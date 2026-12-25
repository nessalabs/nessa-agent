//! Emit telemetry once; send it to whichever backends are turned on.
//!
//! This crate knows nothing of the application that uses it. An [`Event`] is
//! a name, a [`Shape`] and attributes, and the set of events is open: the
//! application names its own. [`Telemetry`] is the one emit point, and hands
//! each event to every [`Sink`] that wants its shape, off the caller's
//! thread. A sink is one backend: [`OtelSink`] (feature `otel`) sends spans
//! to an OpenTelemetry collector, and another backend is another sink.
//!
//! A [`Run`] is one piece of work with an id: a request, or a pass of some
//! background work. What happens in it is raised as a [`Fact`], and a failure
//! carries the steps before it. [`RunLog`] keeps both in a file on this
//! computer.
//!
//! ```text
//! domain/          Event, Shape, SpanRef, Value, Attributes  — what an event says
//!                  RunId, Trail, Fact, Failure                — what a run says
//! application/     Sink (one backend), Telemetry (the dispatcher), Run, OutsideCall
//! infrastructure/  OtelSink (OTLP/HTTP), RunLog (a file here), send_to (HTTP)
//! ```
//!
//! Telemetry may be lost (a full queue drops, a failing sink loses an event);
//! a record that must not be lost belongs in an audit store instead.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

mod application;
mod domain;
mod infrastructure;

/// What a test needs to read which facts a run was told.
#[cfg(any(test, feature = "test-support"))]
pub mod testing;

pub use application::{
    background, blocking, spawn, Held, OutsideCall, Run, Runs, Sink, Telemetry, DEFAULT_CAPACITY,
};
pub use domain::{
    Attributes, Event, Fact, Failure, MeasureKind, RunId, Shape, SpanRef, StartedBy, Step, Trail,
    Value, MAX_NAME_BYTES, MAX_TEXT_BYTES, MOST_ID, MOST_STEPS, RUN_HEADER,
};
#[cfg(feature = "http")]
pub use infrastructure::{send_to, ServiceAnswer};
#[cfg(feature = "otel")]
pub use infrastructure::{OtelSettings, OtelSink, OtelUnavailable};
pub use infrastructure::{RunLog, RUN_LOG_BYTES};
