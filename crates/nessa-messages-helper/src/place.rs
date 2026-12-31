use std::path::{Path, PathBuf};

const SERVER: &str = "nessa";
const HELPER: &str = "Nessa Messages.app/Contents/MacOS/Nessa Messages";

pub fn helper_beside(server: &Path) -> PathBuf {
    server.with_file_name(HELPER)
}

pub fn may_ask(parent: &Path, helper: &Path) -> bool {
    parent.file_name().is_some_and(|name| name == SERVER) && helper_beside(parent) == helper
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_messages_019_the_helper_answers_the_server_beside_it_and_no_other_program() {
        let runtime = Path::new("/Applications/Nessa.app/Contents/Resources/runtime");
        let helper = helper_beside(&runtime.join("nessa"));
        assert!(may_ask(&runtime.join("nessa"), &helper));
        for other in ["/bin/zsh", "/tmp/nessa"].map(PathBuf::from) {
            assert!(!may_ask(&other, &helper), "{}", other.display());
        }
        assert!(!may_ask(&runtime.join("node"), &helper));
    }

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
