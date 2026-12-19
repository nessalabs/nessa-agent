#[cfg(any(target_os = "macos", test))]
pub(crate) fn requires_macos_install(path: &std::path::Path) -> bool {
    path.starts_with("/Volumes") || crate::launch_location::is_app_translocated(path)
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn compose_macos_launch<T, E>(
    executable: Option<&std::path::Path>,
    packaged: bool,
    install_required: E,
    compose: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    if packaged && executable.is_some_and(requires_macos_install) {
        return Err(install_required);
    }
    compose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mounted_and_translocated_packaged_apps_stop_before_composition() {
        let compose = || Ok("composed");
        for path in [
            "/Volumes/Nessa/Nessa.app/Contents/MacOS/nessa-app",
            "/private/var/folders/a/AppTranslocation/b/d/Nessa.app/Contents/MacOS/nessa-app",
            "/var/folders/a/AppTranslocation/b/d/Nessa.app/Contents/MacOS/nessa-app",
        ] {
            let path = Some(std::path::Path::new(path));
            assert_eq!(
                compose_macos_launch(path, true, "install-required", || panic!("composition ran")),
                Err::<&str, _>("install-required")
            );
            assert_eq!(
                compose_macos_launch(path, false, "install-required", compose),
                Ok("composed")
            );
        }
        for path in [
            "/Applications/Nessa.app/Contents/MacOS/nessa-app",
            "/Volumes-other/Nessa.app/Contents/MacOS/nessa-app",
            "/Applications/AppTranslocation/Nessa.app/Contents/MacOS/nessa-app",
        ] {
            assert_eq!(
                compose_macos_launch(
                    Some(std::path::Path::new(path)),
                    true,
                    "install-required",
                    compose
                ),
                Ok("composed")
            );
        }
        assert_eq!(
            compose_macos_launch(None, true, "install-required", compose),
            Ok("composed")
        );
    }
}
