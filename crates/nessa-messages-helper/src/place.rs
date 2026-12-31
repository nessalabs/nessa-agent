use std::path::{Path, PathBuf};

const HELPER: &str = "Nessa Messages.app/Contents/MacOS/Nessa Messages";

pub fn helper_beside(server: &Path) -> PathBuf {
    server.with_file_name(HELPER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_messages_015_the_helper_is_beside_the_server_wherever_its_folder_is_copied() {
        for folder in [
            "/Applications/Nessa.app/Contents/Resources/runtime",
            "/copy",
        ] {
            let helper = helper_beside(&Path::new(folder).join("nessa"));
            assert_eq!(helper, Path::new(folder).join(HELPER));
        }
    }
}
