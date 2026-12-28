pub mod application;
pub mod entrypoint;
pub mod infrastructure;

#[cfg(test)]
#[path = "../../tests/cli/application.rs"]
mod application_tests;
#[cfg(test)]
#[path = "../../tests/cli/arguments.rs"]
mod argument_tests;
#[cfg(test)]
#[path = "../../tests/cli/gateway.rs"]
mod gateway_tests;
#[cfg(test)]
#[path = "../../tests/cli/hosted.rs"]
mod hosted_tests;
#[cfg(test)]
#[path = "../../tests/cli/lent_tool.rs"]
mod lent_tool_tests;
#[cfg(test)]
#[path = "../../tests/cli/surface.rs"]
mod surface_tests;
