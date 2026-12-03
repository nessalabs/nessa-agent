#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]
//! One private ssh master per SSH host, used by `nessa host` now and by the
//! desktop host later (docs/state/services/desktop/workspace/ssh-forward.md).
//!
//! The master is ours alone: its control socket and its local forward socket
//! sit in a 0700 directory the owner made, under names no other owner shares,
//! and it never prompts. Commands run through it with `sh -s`, so the remote
//! login shell only ever parses two words. A forward joins a socket we bound
//! to the gateway's unix socket on the host, so both ends are sockets only we
//! or the gateway can bind.
//!
//! [`domain`] holds what can be decided without a process: the names, the
//! argv, and how an exit is read. [`infrastructure`] starts and holds the
//! process and the listener.
pub mod domain;
#[cfg(unix)]
pub mod infrastructure;
