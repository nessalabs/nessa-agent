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
mod tests {
    use std::path::Path;

    use super::{bundle_of, name_of};
    use nessa_permission_grant_core::Holder;

    #[test]
    fn spec_permgrant_014_the_helper_is_dragged_and_not_nessa() {
        let nessa = tempfile::tempdir().unwrap();
        assert_eq!(
            bundle_of(Holder::Nessa, nessa.path()).as_deref(),
            Some(nessa.path())
        );
        assert_eq!(bundle_of(Holder::MessagesHelper, nessa.path()), None);
        let helper = nessa
            .path()
            .join("Contents/Resources/runtime/Nessa Messages.app");
        std::fs::create_dir_all(&helper).unwrap();
        assert_eq!(
            bundle_of(Holder::MessagesHelper, nessa.path()),
            Some(helper)
        );
    }

    #[test]
    fn spec_permgrant_013_the_card_names_the_app_it_hands_over() {
        assert_eq!(name_of(Some(Path::new("/Applications/Nessa.app"))), "Nessa");
        assert_eq!(name_of(None), "Nessa");
    }
}
