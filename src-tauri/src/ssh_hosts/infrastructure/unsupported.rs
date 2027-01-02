use std::process::Output;

const UNSUPPORTED: &str = "SSH hosts need macOS or Linux.";

pub struct SshHosts;

impl SshHosts {
    pub fn unsupported() -> Self {
        Self
    }

    pub fn run(&self, _args: &[String], _alias: Option<&str>) -> Result<Output, String> {
        Err(UNSUPPORTED.into())
    }

    pub fn open(&self, _alias: &str) -> Result<(), String> {
        Err(UNSUPPORTED.into())
    }

    pub fn end(&self, _until: std::time::Instant) {}
}
