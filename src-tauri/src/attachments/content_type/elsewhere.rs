use std::path::Path;

use super::system::ContentTypes;

pub struct SystemTypes;

impl ContentTypes for SystemTypes {
    fn of(&self, _path: &Path) -> String {
        String::new()
    }
}
