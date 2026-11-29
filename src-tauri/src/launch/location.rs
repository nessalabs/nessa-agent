use std::path::Path;

pub(crate) fn is_app_translocated(path: &Path) -> bool {
    (path.starts_with("/private/var/folders") || path.starts_with("/var/folders"))
        && path
            .components()
            .any(|part| part.as_os_str() == "AppTranslocation")
}
