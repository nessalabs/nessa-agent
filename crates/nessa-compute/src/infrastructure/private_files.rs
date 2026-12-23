use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

pub fn private_folder(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

pub struct PrivateFile(PathBuf);

impl PrivateFile {
    pub fn write(folder: &Path, stem: &str, bytes: &[u8]) -> io::Result<Self> {
        private_folder(folder)?;
        let mut random = [0_u8; 8];
        getrandom::fill(&mut random).map_err(|error| io::Error::other(error.to_string()))?;
        let file = Self(folder.join(format!("{stem}-{:016x}", u64::from_ne_bytes(random))));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(&file.0)?.write_all(bytes)?;
        Ok(file)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn keep_as(self, name: &Path) -> io::Result<()> {
        fs::rename(&self.0, name)
    }
}

impl Drop for PrivateFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_private_file_is_the_owners_alone_and_goes_with_its_holder() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("compute");
        let file = PrivateFile::write(&folder, "key", b"secret").unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&folder), mode(file.path())), (0o700, 0o600));
        let path = file.path().to_owned();
        drop(file);
        assert!(!path.exists());
        let kept = folder.join("kept");
        PrivateFile::write(&folder, "key", b"it")
            .unwrap()
            .keep_as(&kept)
            .unwrap();
        assert_eq!(fs::read(&kept).unwrap(), b"it");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }
}
