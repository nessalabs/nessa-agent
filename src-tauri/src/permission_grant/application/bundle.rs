use std::path::Path;

pub(crate) fn name_of(bundle: Option<&Path>) -> String {
    bundle.and_then(Path::file_stem).map_or_else(
        || "Nessa".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
#[path = "../../../tests/permission_grant/bundle.rs"]
mod tests;
