pub(crate) mod application;
pub(crate) mod domain;
pub(crate) mod infrastructure;

#[cfg(test)]
#[path = "../../tests/ask/ask.rs"]
mod tests;
