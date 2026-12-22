use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::Path;

use crate::{
    encode_inline_package, parse_manifest, InlinePackage, PackageError, MAX_MANIFEST_BYTES,
    MAX_PACKAGE_ASSETS, MAX_PACKAGE_BYTES,
};

pub const APP_MANIFEST: &str = "manifest.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FolderRefusal {
    NoApp,
    Invalid,
    Changed,
    MissingFile,
    TooLarge,
    Unreadable,
}

impl FolderRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoApp => "app_folder_no_app",
            Self::Invalid => "app_folder_invalid",
            Self::Changed => "app_folder_changed",
            Self::MissingFile => "app_folder_missing_file",
            Self::TooLarge => "app_folder_too_large",
            Self::Unreadable => "app_folder_unreadable",
        }
    }
}

pub fn read_package_folder(folder: &Path) -> Result<InlinePackage, FolderRefusal> {
    let root = fs::canonicalize(folder).map_err(|_| FolderRefusal::Unreadable)?;
    let manifest = read_inside(&root, APP_MANIFEST, MAX_MANIFEST_BYTES)
        .map_err(|error| refused(&error, FolderRefusal::NoApp))?;
    if manifest.len() > MAX_MANIFEST_BYTES {
        return Err(FolderRefusal::Invalid);
    }
    let bytes = manifest.len();
    let manifest = parse_manifest(manifest).map_err(|_| FolderRefusal::Invalid)?;
    let declared: Vec<(String, u64)> = manifest
        .declared()
        .map(|(path, size)| (path.to_owned(), size))
        .collect();
    let total = declared
        .iter()
        .try_fold(bytes as u64, |sum, (_, size)| sum.checked_add(*size));
    if declared.len() > MAX_PACKAGE_ASSETS
        || total.is_none_or(|total| total > MAX_PACKAGE_BYTES as u64)
    {
        return Err(FolderRefusal::TooLarge);
    }
    let mut held = BTreeMap::new();
    for (path, _) in declared {
        let file = read_inside(&root, &path, MAX_PACKAGE_BYTES)
            .map_err(|error| refused(&error, FolderRefusal::MissingFile))?;
        held.insert(path, file);
    }
    let package = manifest.verify_held(held).map_err(|error| match error {
        PackageError::AssetIntegrity(_) => FolderRefusal::Changed,
        _ => FolderRefusal::Invalid,
    })?;
    encode_inline_package(&package).map_err(|_| FolderRefusal::TooLarge)
}

fn refused(error: &io::Error, missing: FolderRefusal) -> FolderRefusal {
    if error.kind() == ErrorKind::NotFound {
        missing
    } else {
        FolderRefusal::Unreadable
    }
}

fn read_inside(root: &Path, path: &str, limit: usize) -> io::Result<Vec<u8>> {
    let place = fs::canonicalize(root.join(path))?;
    if !place.starts_with(root) || !fs::metadata(&place)?.is_file() {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let mut bytes = Vec::new();
    File::open(&place)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}
