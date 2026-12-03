use std::path::{Path, PathBuf};

pub fn private_directory(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(|error| format!("{} could not be made: {error}", path.display()))?;
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|error| format!("{} could not be read: {error}", path.display()))?;
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    if !metadata.is_dir() || metadata.uid() != uid {
        return Err(format!(
            "{} is not a directory of this user",
            path.display()
        ));
    }
    if metadata.permissions().mode() & 0o077 != 0 {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("{} could not be made private: {error}", path.display()))?;
    }
    Ok(())
}

pub fn socket_directory(home: &Path) -> Result<PathBuf, String> {
    let sockets = home.join(".nessa/s");
    private_directory(&home.join(".nessa"))?;
    private_directory(&sockets)?;
    Ok(sockets)
}
