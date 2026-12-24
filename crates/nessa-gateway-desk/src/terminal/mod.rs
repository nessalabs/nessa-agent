//! The person's terminals on this gateway's machine (issue #1398,
//! `docs/design/terminals.md`).
//!
//! A terminal is a PTY session pty-runtime owns, read through Ghostty's
//! terminal model, so the gateway renders the screen and every view paints
//! the same rows. The hub keeps the list, the owner of each terminal, and
//! the rules for several views of one terminal
//! (`docs/state/services/desktop/workspace/share-a-terminal-between-views.md`):
//!
//! - one size owner, the view last focused; only it resizes the terminal,
//!   and when it goes the size is kept;
//! - each view gets a checkpoint of the screen, then frames in order, on its
//!   own connection's queue;
//! - history reads are per view.
//!
//! ```text
//! window ── terminals.focus {view, cols, rows} ──▶ TerminalHub ── resize? ──▶ helper
//! window ◀── terminals.outputAdded {view, frame} ◀── TerminalLink queue ◀────────── helper
//! ```
//!
//! A program in a terminal may ask to come back after the gateway restarts
//! (OSC 7577, `resume_*`): the engine checks its report against the
//! terminal's token, the hub keeps the record in a private folder, and the
//! next start opens the terminal again, by the same id, running the
//! command, when the person turned resume on and a rule allows it.
//!
//! The engine is a seam. The Ghostty model and the PTY pump run in
//! `nessa-terminal-helper`, which the gateway supervises. The hub keeps
//! admission, the list, the size owner, and the row frames. One terminal's
//! saved record, pending intent, and live title change only through
//! `record::step` (`docs/adr/done/1671-supervised-terminal-helper.md`).
//! Without the `terminals` feature every open is refused as unavailable.
mod batch;
#[cfg(all(unix, feature = "terminal-engine"))]
mod engine;
#[cfg(all(unix, feature = "terminal-engine"))]
mod helper_run;
#[cfg(all(unix, feature = "terminal-engine"))]
mod wire;

#[cfg(all(unix, feature = "terminal-engine"))]
pub use helper_run::engine_main;

#[cfg(unix)]
pub mod helper_socket;
mod hub;
#[cfg(unix)]
mod infrastructure;
pub mod ipc;
mod lane;
mod model;
mod ports;
mod program_status;
mod read;
mod record;
mod resume_report;
mod resume_rules;
mod resume_store;
mod resume_tracker;
mod runtime;
#[cfg(unix)]
mod supervise;
mod system_host;
mod title;
mod view_queue;

#[cfg(unix)]
pub use helper_socket::{bind as bind_helper_socket, same_user};
pub use hub::*;
#[cfg(unix)]
pub use infrastructure::{HelperChild, HelperSpawn, HelperSpawner};
pub use ipc::{ended_messages, HelperMessage, MAX_FRAME_BYTES, MAX_SOCKET_PATH};
pub use model::*;
pub use nessa_processes::{ProcessFacts, Processes, SystemProcesses};
pub use ports::*;
pub use program_status::*;
pub use read::{read, TerminalText, MAX_READ_LINES};
pub use resume_report::{display_command, new_token, ResumeCommand, TOKEN_VAR};
pub use resume_rules::*;
pub use resume_store::*;
pub use resume_tracker::{AcceptedRecord, ResumeChange, ResumeTracker};
pub use runtime::*;
#[cfg(unix)]
pub use supervise::SupervisedEngine;
pub use system_host::SystemTerminalHost;
#[cfg(test)]
use title::run_title;
pub use title::*;
pub use view_queue::{view_queue, NoRoom, ViewReceiver, ViewSender};

#[cfg(test)]
mod tests;
