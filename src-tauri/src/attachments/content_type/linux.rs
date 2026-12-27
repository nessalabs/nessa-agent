#![allow(clippy::disallowed_types)]

use std::path::Path;
use std::process::Command;

use super::system::{settled, ContentTypes};

pub struct SystemTypes;

impl ContentTypes for SystemTypes {
    fn of(&self, path: &Path) -> String {
        let Ok(answered) = Command::new("xdg-mime")
            .args(["query", "filetype"])
            .arg(path)
            .output()
        else {
            return String::new();
        };
        if !answered.status.success() {
            return String::new();
        }

        settled(&String::from_utf8_lossy(&answered.stdout))
    }
}
