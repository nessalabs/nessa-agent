//! What the gateway context owns as rules rather than as effects.
//!
//! ```text
//! application::Gateway ──request/attempt evidence▶ infrastructure audit
//! ```
//! Arrows mean values handed inward and then back out. Nothing here reads
//! anything from outside the process; the adapters on either end do that.
pub mod value_objects;
