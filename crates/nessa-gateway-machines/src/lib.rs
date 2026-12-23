#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod agent_warm_up;
pub mod agents;
#[cfg(unix)]
pub mod cloud_boxes;
pub mod compute;
pub mod devices;
#[cfg(unix)]
pub mod workspaces;

#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/agents/support.rs"]
pub mod agents_test_support;
