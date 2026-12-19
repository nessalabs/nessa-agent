use std::path::{Path, PathBuf};

pub(crate) fn enclosing_app(executable: &Path) -> Option<PathBuf> {
    let macos = executable.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    let is_bundle = macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && app.extension()? == "app";
    is_bundle.then(|| app.to_path_buf())
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::enclosing_app;

    #[test]
    fn an_executable_inside_an_app_names_the_app() {
        assert_eq!(
            enclosing_app(Path::new("/Applications/Nessa.app/Contents/MacOS/Nessa")),
            Some(PathBuf::from("/Applications/Nessa.app"))
        );
    }

    #[test]
    fn a_development_build_has_no_app_to_drag() {
        assert_eq!(
            enclosing_app(Path::new("/work/target/debug/nessa-app")),
            None
        );
    }

    #[test]
    fn a_lookalike_folder_is_not_a_bundle() {
        assert_eq!(
            enclosing_app(Path::new("/tmp/Nessa/Contents/MacOS/Nessa")),
            None
        );
        assert_eq!(enclosing_app(Path::new("Nessa")), None);
    }
}
