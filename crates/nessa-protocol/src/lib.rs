//! The contract between the Nessa gateway and its clients.
//!
//! Everything here is what both ends of a gateway connection need to agree on,
//! and nothing that only one end does. The gateway (`nessa-server`) depends on
//! this crate, and so will a device client; this crate depends on neither.
//!
//! ```text
//! nessa-server ──▶ nessa-protocol ◀── device client
//! ```
//! Arrows are compile-time dependencies.
//!
//! - `protocol`: wire frames and the payloads generated from the protocol schemas.
//! - `product_contract`: the product contract's pure outcome values.
//! - `product`: the generated product DTOs, the handshake rules, and the read codecs.
//! - `pairing`: native pairing framing, envelope codec, enrollment channel and socket.
//! - `conversation`: the conversation read model, and `agents`, the agent names it uses.
//! - `lease`: the lease frames a gateway and an environment (`nessa env serve`) exchange.
//! - `build_update`: the frames, never changed, that bring a paired environment its gateway's build.
//! - `clock`: the monotonic clock port the pairing socket's deadlines read.
//! - `nessa_cloud`: Nessa Cloud defaults, issuer tokens, device directory records and
//!   the account introduction bytes the gateway, the phone and the Worker share.
//! - `relay`: the preamble a gateway and a reader speak to a relay before it joins them.
//! - `sandbox_runner`: the frames an org sandbox's runner and the leader exchange.
//!
//! Admission rule: no process state and no runtime of its own. `pairing::socket`
//! is the one deliberate exception, blocking std socket mechanics both ends
//! need; `tokio` is taken with `rt` only, for the one shared worker-fault mapping.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod agents;
pub mod build_update;
pub mod clock;
pub mod conversation;
pub mod lease;
pub mod mcp_stand_in;
pub mod nessa_cloud;
pub mod pairing;
pub mod product;
pub mod product_contract;
pub mod protocol;
pub mod relay;
pub mod sandbox_runner;
pub mod sandbox_runner_cli;
pub mod tunnel;
