use std::path::Path;
#[cfg(any(target_os = "macos", test))]
use std::path::PathBuf;

#[cfg(any(target_os = "macos", test))]
use nessa_permission_grant_core::Holder;

pub(crate) fn name_of(bundle: Option<&Path>) -> String {
    bundle.and_then(Path::file_stem).map_or_else(
        || "Nessa".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn bundle_of(holder: Holder, nessa: &Path) -> Option<PathBuf> {
    match holder {
        Holder::Nessa => Some(nessa.to_path_buf()),
        Holder::MessagesHelper => {
            let helper = nessa.join("Contents/Resources/runtime/Nessa Messages.app");
            helper.is_dir().then_some(helper)
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/permission_grant/bundle.rs"]
mod tests;
