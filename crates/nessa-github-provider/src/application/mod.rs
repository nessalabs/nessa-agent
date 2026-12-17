//! The provider's use cases over its ports.
//!
//! ```text
//! transport ──▶ provider::GithubProvider ──▶ ports::GithubIssues (GitHub)
//!                    │                  └──▶ ports::IntentRecords (data directory)
//!                    ├── content: issue ▶ contract issue, native, version
//!                    └── cursor_codec: bookmark ⇄ opaque cursor
//! sign_in: device flow ──▶ the sign-in store
//! ```
//! Arrows are calls.
pub mod content;
pub mod cursor_codec;
pub mod ports;
pub mod provider;
pub mod sign_in;
