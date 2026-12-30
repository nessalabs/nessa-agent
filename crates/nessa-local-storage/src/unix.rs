use super::*;
use std::{
    ffi::CString,
    fs::{self, OpenOptions},
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        io::{AsRawFd, FromRawFd},
    },
    path::Component,
};
mod retained_directory;
pub(crate) use retained_directory::{
    validate_native_name, RetainedDirectory, RetainedDirectoryEntries,
};
pub fn open(path: &Path, mode: OpenMode) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options
        .read(true)
        .write(!matches!(mode, OpenMode::Read | OpenMode::ReadNonblocking))
        .create(matches!(mode, OpenMode::OpenOrCreate))
        .create_new(matches!(mode, OpenMode::CreateNew))
        .mode(0o600)
        .custom_flags(
            libc::O_NOFOLLOW
                | if matches!(mode, OpenMode::ReadNonblocking) {
                    libc::O_NONBLOCK
                } else {
                    0
                },
        );
    let file = options.open(path)?;
    verify_file(&file)?;
    Ok(file)
}
fn lock_temporary(file: &File) -> io::Result<()> {
    let locked = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if locked != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
pub fn open_temporary(path: &Path) -> io::Result<File> {
    let file = open(path, OpenMode::CreateNew)?;
    lock_temporary(&file)?;
    Ok(file)
}
pub fn open_beneath(root: &Path, relative: &Path, mode: OpenMode) -> io::Result<File> {
    let (parent, leaf) = open_parent_beneath(root, relative)?;
    let mut flags = libc::O_CLOEXEC | libc::O_NOFOLLOW;
    flags |= match mode {
        OpenMode::Read => libc::O_RDONLY,
        OpenMode::ReadNonblocking => libc::O_RDONLY | libc::O_NONBLOCK,
        OpenMode::ReadWrite => libc::O_RDWR,
        OpenMode::OpenOrCreate => libc::O_RDWR | libc::O_CREAT,
        OpenMode::CreateNew => libc::O_RDWR | libc::O_CREAT | libc::O_EXCL,
    };
    let descriptor = unsafe { libc::openat(parent.as_raw_fd(), leaf.as_ptr(), flags, 0o600) };
    if descriptor < 0 {
        return Err(io::Error::last_os_error());
    }
    let file = unsafe { File::from_raw_fd(descriptor) };
    verify_file(&file)?;
    Ok(file)
}
pub fn open_temporary_beneath(root: &Path, relative: &Path) -> io::Result<File> {
    let file = open_beneath(root, relative, OpenMode::CreateNew)?;
    lock_temporary(&file)?;
    Ok(file)
}
pub fn verify_file(file: &File) -> io::Result<()> {
    match private_regular_file_metadata(file)?.nlink() {
        1 => Ok(()),
        0 => Err(replaced_file()),
        _ => Err(unsafe_file()),
    }
}
fn verify_identity_candidate(file: &File) -> io::Result<()> {
    if private_regular_file_metadata(file)?.nlink() > 1 {
        return Err(unsafe_file());
    }
    Ok(())
}
fn private_regular_file_metadata(file: &File) -> io::Result<fs::Metadata> {
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
    {
        return Err(unsafe_file());
    }
    Ok(metadata)
}
pub fn verify_directory(path: &Path) -> io::Result<()> {
    let directory = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
        .open(path)?;
    verify_directory_file(&directory)
}
fn verify_directory_file(directory: &File) -> io::Result<()> {
    let metadata = directory.metadata()?;
    if metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o077 != 0 {
        return Err(unsafe_file());
    }
    Ok(())
}
fn verify_locator_directory_file(directory: &File) -> io::Result<()> {
    let metadata = directory.metadata()?;
    let owner = metadata.uid();
    if !metadata.is_dir()
        || (owner != 0 && owner != unsafe { libc::geteuid() })
        || metadata.mode() & 0o022 != 0
    {
        return Err(unsafe_file());
    }
    Ok(())
}
fn relative_components(relative: &Path) -> io::Result<Vec<CString>> {
    let components = relative
        .components()
        .map(|component| match component {
            Component::Normal(name) => CString::new(name.as_bytes()).map_err(|_| unsafe_file()),
            _ => Err(unsafe_file()),
        })
        .collect::<io::Result<Vec<_>>>()?;
    if components.is_empty() {
        return Err(unsafe_file());
    }
    Ok(components)
}
fn open_root(root: &Path) -> io::Result<File> {
    let root = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_CLOEXEC)
        .open(root)?;
    verify_directory_file(&root)?;
    Ok(root)
}
fn open_child_directory(parent: &File, component: &CString) -> io::Result<File> {
    let descriptor = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            component.as_ptr(),
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_CLOEXEC,
        )
    };
    if descriptor < 0 {
        return Err(io::Error::last_os_error());
    }
    let child = unsafe { File::from_raw_fd(descriptor) };
    verify_directory_file(&child)?;
    Ok(child)
}
fn open_child_locator_directory(parent: &File, component: &CString) -> io::Result<File> {
    let descriptor = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            component.as_ptr(),
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_CLOEXEC,
        )
    };
    if descriptor < 0 {
        return Err(io::Error::last_os_error());
    }
    let child = unsafe { File::from_raw_fd(descriptor) };
    verify_locator_directory_file(&child)?;
    Ok(child)
}

pub fn create_private_directory_path(path: &Path) -> io::Result<()> {
    create_private_directory_path_with(path, open_child_locator_directory, File::sync_all)
}

pub fn create_shared_directory_path(path: &Path) -> io::Result<()> {
    create_private_directory_path_transaction_with(
        path,
        open_child_locator_directory,
        File::sync_all,
        verify_shared_directory_file,
        || Ok(()),
    )
}

pub fn verify_shared_directory_file(directory: &File) -> io::Result<()> {
    verify_locator_directory_file(directory)?;
    if directory.metadata()?.uid() != unsafe { libc::geteuid() } {
        return Err(unsafe_file());
    }
    Ok(())
}

fn create_private_directory_path_with(
    path: &Path,
    mut open_child: impl FnMut(&File, &CString) -> io::Result<File>,
    mut sync: impl FnMut(&File) -> io::Result<()>,
) -> io::Result<()> {
    create_private_directory_path_transaction_with(
        path,
        &mut open_child,
        &mut sync,
        verify_directory_file,
        || Ok(()),
    )
}

pub(crate) fn create_private_directory_path_and_then<T>(
    path: &Path,
    finish: impl FnOnce() -> io::Result<T>,
) -> io::Result<T> {
    create_private_directory_path_transaction_with(
        path,
        open_child_locator_directory,
        File::sync_all,
        verify_directory_file,
        finish,
    )
}

fn create_private_directory_path_transaction_with<T>(
    path: &Path,
    mut open_child: impl FnMut(&File, &CString) -> io::Result<File>,
    mut sync: impl FnMut(&File) -> io::Result<()>,
    verify_leaf: impl Fn(&File) -> io::Result<()>,
    finish: impl FnOnce() -> io::Result<T>,
) -> io::Result<T> {
    if !path.is_absolute() {
        return Err(unsafe_file());
    }
    let components = path
        .components()
        .filter_map(|component| match component {
            Component::RootDir => None,
            Component::Normal(name) => {
                Some(CString::new(name.as_bytes()).map_err(|_| unsafe_file()))
            }
            _ => Some(Err(unsafe_file())),
        })
        .collect::<io::Result<Vec<_>>>()?;
    if components.is_empty() {
        return Err(unsafe_file());
    }
    let mut parent = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_CLOEXEC)
        .open(Path::new("/"))?;
    verify_locator_directory_file(&parent)?;
    let mut created = Vec::new();
    let result = (|| {
        for (index, component) in components.iter().enumerate() {
            let last = index + 1 == components.len();
            let (child, was_created) = match open_child(&parent, component) {
                Ok(child) => (child, false),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    if unsafe { libc::mkdirat(parent.as_raw_fd(), component.as_ptr(), 0o700) } != 0
                    {
                        return Err(io::Error::last_os_error());
                    }
                    let (device, inode) = directory_identity_at(&parent, component)?;
                    created.push(CreatedPrivateDirectory {
                        parent: parent.try_clone()?,
                        name: component.clone(),
                        device,
                        inode,
                        directory: None,
                    });
                    let child = open_child(&parent, component)?;
                    (child, true)
                }
                Err(error) => return Err(error),
            };
            if was_created {
                let metadata = child.metadata()?;
                let created = created.last_mut().expect("created directory identity");
                if metadata.dev() != created.device || metadata.ino() != created.inode {
                    return Err(unsafe_file());
                }
                created.directory = Some(child.try_clone()?);
                sync(&parent)?;
            }
            if last {
                verify_leaf(&child)?;
            }
            parent = child;
        }
        sync(&parent)?;
        finish()
    })();
    let Err(primary) = result else {
        return result;
    };
    let cleanup_failures = rollback_created_directories(created);
    if cleanup_failures.is_empty() {
        Err(primary)
    } else {
        Err(io::Error::new(
            primary.kind(),
            format!(
                "{primary}; private directory rollback failed: {}",
                cleanup_failures.join("; ")
            ),
        ))
    }
}

struct CreatedPrivateDirectory {
    parent: File,
    name: CString,
    device: u64,
    inode: u64,
    directory: Option<File>,
}

fn directory_identity_at(parent: &File, name: &CString) -> io::Result<(u64, u64)> {
    let mut stat = std::mem::MaybeUninit::<libc::stat>::zeroed();
    if unsafe {
        libc::fstatat(
            parent.as_raw_fd(),
            name.as_ptr(),
            stat.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    let stat = unsafe { stat.assume_init() };
    if stat.st_mode & libc::S_IFMT != libc::S_IFDIR {
        return Err(unsafe_file());
    }
    #[cfg(target_vendor = "apple")]
    let device = stat.st_dev as u64;
    #[cfg(target_os = "linux")]
    let device = stat.st_dev;
    Ok((device, stat.st_ino))
}

fn rollback_created_directories(created: Vec<CreatedPrivateDirectory>) -> Vec<String> {
    let mut failures = Vec::new();
    for created in created.into_iter().rev() {
        let Some(original) = created.directory.as_ref() else {
            failures.push(
                "created private directory identity was not retained; preserved before rollback"
                    .into(),
            );
            continue;
        };
        let original_metadata = match original.metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                failures.push(error.to_string());
                continue;
            }
        };
        if original_metadata.dev() != created.device || original_metadata.ino() != created.inode {
            failures
                .push("retained created private directory identity changed before rollback".into());
            continue;
        }
        let current = match open_child_locator_directory(&created.parent, &created.name) {
            Ok(current) => current,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => {
                failures.push(error.to_string());
                continue;
            }
        };
        let metadata = match current.metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                failures.push(error.to_string());
                continue;
            }
        };
        if metadata.dev() != created.device || metadata.ino() != created.inode {
            failures.push("created private directory was replaced before rollback".into());
            continue;
        }
        drop(current);
        if unsafe {
            libc::unlinkat(
                created.parent.as_raw_fd(),
                created.name.as_ptr(),
                libc::AT_REMOVEDIR,
            )
        } != 0
        {
            failures.push(io::Error::last_os_error().to_string());
            continue;
        }
        if let Err(error) = created.parent.sync_all() {
            failures.push(error.to_string());
        }
    }
    failures
}
fn open_parent_beneath(root: &Path, relative: &Path) -> io::Result<(File, CString)> {
    let mut components = relative_components(relative)?;
    let leaf = components.pop().ok_or_else(unsafe_file)?;
    let mut parent = open_root(root)?;
    for component in components {
        parent = open_child_directory(&parent, &component)?;
    }
    Ok((parent, leaf))
}
pub fn create_directory(path: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    verify_directory(path)
}

pub fn create_directory_exclusive(path: &Path) -> io::Result<()> {
    let name = CString::new(path.as_os_str().as_bytes()).map_err(|_| unsafe_file())?;
    if unsafe { libc::mkdir(name.as_ptr(), 0o700) } != 0 {
        return Err(io::Error::last_os_error());
    }
    if let Err(error) = verify_directory(path) {
        let _ = fs::remove_dir(path);
        return Err(error);
    }
    Ok(())
}
pub fn create_directory_beneath(root: &Path, relative: &Path) -> io::Result<()> {
    let components = relative_components(relative)?;
    let mut parent = open_root(root)?;
    for component in components {
        let created = unsafe { libc::mkdirat(parent.as_raw_fd(), component.as_ptr(), 0o700) };
        if created != 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(error);
            }
        }
        parent = open_child_directory(&parent, &component)?;
    }
    Ok(())
}
pub fn remove_file_beneath(root: &Path, relative: &Path) -> io::Result<()> {
    unlink_beneath(root, relative, 0)
}

pub fn remove_reserved_beneath(_: &File, root: &Path, relative: &Path) -> io::Result<()> {
    remove_file_beneath(root, relative)
}

pub fn remove_directory_beneath(root: &Path, relative: &Path) -> io::Result<()> {
    unlink_beneath(root, relative, libc::AT_REMOVEDIR)
}

fn unlink_beneath(root: &Path, relative: &Path, flags: i32) -> io::Result<()> {
    let (parent, leaf) = open_parent_beneath(root, relative)?;
    let removed = unsafe { libc::unlinkat(parent.as_raw_fd(), leaf.as_ptr(), flags) };
    if removed != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn sync_directory_beneath(root: &Path, relative: &Path) -> io::Result<()> {
    let directory = if relative.as_os_str().is_empty() {
        open_root(root)?
    } else {
        let mut directory = open_root(root)?;
        for component in relative_components(relative)? {
            directory = open_child_directory(&directory, &component)?;
        }
        directory
    };
    directory.sync_all()
}
fn open_sync_directory(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
}

struct DirStream(*mut libc::DIR);
impl Drop for DirStream {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                libc::closedir(self.0);
            }
        }
    }
}

fn read_directory_names(dir: &File) -> io::Result<Vec<CString>> {
    let dot = CString::new(".").expect("literal dot has no interior nul");
    let fd = unsafe {
        libc::openat(
            dir.as_raw_fd(),
            dot.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NONBLOCK | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let raw = unsafe { libc::fdopendir(fd) };
    if raw.is_null() {
        let error = io::Error::last_os_error();
        unsafe {
            libc::close(fd);
        }
        return Err(error);
    }
    let stream = DirStream(raw);
    let mut names = Vec::new();
    loop {
        let entry = unsafe { libc::readdir(stream.0) };
        if entry.is_null() {
            break;
        }
        let name = unsafe { std::ffi::CStr::from_ptr((*entry).d_name.as_ptr()) };
        let bytes = name.to_bytes();
        if bytes == b"." || bytes == b".." {
            continue;
        }
        names.push(CString::from(name));
    }
    Ok(names)
}

fn fstatat_nofollow(dir: &File, name: &CString) -> io::Result<Option<libc::stat>> {
    let mut stat = std::mem::MaybeUninit::<libc::stat>::zeroed();
    if unsafe {
        libc::fstatat(
            dir.as_raw_fd(),
            name.as_ptr(),
            stat.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } != 0
    {
        let error = io::Error::last_os_error();
        return if error.kind() == io::ErrorKind::NotFound {
            Ok(None)
        } else {
            Err(error)
        };
    }
    Ok(Some(unsafe { stat.assume_init() }))
}

fn sync_directory_tree(dir: &File) -> io::Result<()> {
    for name in read_directory_names(dir)? {
        let Some(stat) = fstatat_nofollow(dir, &name)? else {
            continue;
        };
        match stat.st_mode & libc::S_IFMT {
            libc::S_IFDIR => {
                let fd = unsafe {
                    libc::openat(
                        dir.as_raw_fd(),
                        name.as_ptr(),
                        libc::O_RDONLY
                            | libc::O_DIRECTORY
                            | libc::O_NOFOLLOW
                            | libc::O_NONBLOCK
                            | libc::O_CLOEXEC,
                    )
                };
                if fd < 0 {
                    let error = io::Error::last_os_error();
                    if error.kind() == io::ErrorKind::NotFound {
                        continue;
                    }
                    return Err(error);
                }
                let child = unsafe { File::from_raw_fd(fd) };
                sync_directory_tree(&child)?;
            }
            libc::S_IFREG => {
                let fd = unsafe {
                    libc::openat(
                        dir.as_raw_fd(),
                        name.as_ptr(),
                        libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
                    )
                };
                if fd < 0 {
                    let error = io::Error::last_os_error();
                    if error.kind() == io::ErrorKind::NotFound {
                        continue;
                    }
                    return Err(error);
                }
                let file = unsafe { File::from_raw_fd(fd) };
                if file.metadata()?.is_file() {
                    file.sync_all()?;
                }
            }
            _ => {}
        }
    }
    dir.sync_all()
}

pub fn sync_directory(path: &Path) -> io::Result<()> {
    open_sync_directory(path)?.sync_all()
}
pub fn sync_tree(root: &Path) -> io::Result<()> {
    let dir = open_sync_directory(root)?;
    sync_directory_tree(&dir)
}

pub fn clear_stale_temporaries(directory: &Path) -> io::Result<()> {
    let dir = open_root(directory)?;
    for name in read_directory_names(&dir)? {
        let Ok(text) = name.to_str() else { continue };
        if !text.starts_with(TEMPORARY_PREFIX) || !text.ends_with(TEMPORARY_SUFFIX) {
            continue;
        }
        let fd = unsafe {
            libc::openat(
                dir.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::NotFound
                || error.raw_os_error() == Some(libc::ELOOP)
            {
                continue;
            }
            return Err(error);
        }
        let file = unsafe { File::from_raw_fd(fd) };
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.uid() != unsafe { libc::geteuid() } {
            continue;
        }
        // Only unlink temporary files no active writer holds locked.
        let locked = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if locked != 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::WouldBlock
                || error.raw_os_error() == Some(libc::EWOULDBLOCK)
                || error.raw_os_error() == Some(libc::EAGAIN)
            {
                continue;
            }
            return Err(error);
        }
        let Some(current) = fstatat_nofollow(&dir, &name)? else {
            continue;
        };
        #[cfg(target_vendor = "apple")]
        let current_dev = current.st_dev as u64;
        #[cfg(target_os = "linux")]
        let current_dev = current.st_dev;
        if current.st_mode & libc::S_IFMT != libc::S_IFREG
            || current_dev != metadata.dev()
            || current.st_ino != metadata.ino()
        {
            continue;
        }
        let removed = unsafe { libc::unlinkat(dir.as_raw_fd(), name.as_ptr(), 0) };
        if removed != 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::NotFound {
                return Err(error);
            }
        }
    }
    Ok(())
}
pub fn replace(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}
pub fn publish_new(from: &Path, to: &Path) -> io::Result<()> {
    let source = CString::new(from.as_os_str().as_bytes()).map_err(|_| unsafe_file())?;
    let destination = CString::new(to.as_os_str().as_bytes()).map_err(|_| unsafe_file())?;
    #[cfg(target_vendor = "apple")]
    let renamed =
        unsafe { libc::renamex_np(source.as_ptr(), destination.as_ptr(), libc::RENAME_EXCL) };
    #[cfg(target_os = "linux")]
    let renamed = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            source.as_ptr(),
            libc::AT_FDCWD,
            destination.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if renamed != 0 {
        let error = io::Error::last_os_error();
        let unsupported = error.raw_os_error().is_some_and(|code| {
            code == libc::ENOTSUP || code == libc::EOPNOTSUPP || code == libc::EINVAL
        });
        return Err(if unsupported {
            io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "the filesystem holding {} cannot publish a file without replacing one; \
                     local data has to live on a volume that can, not a network or FUSE mount",
                    to.display()
                ),
            )
        } else {
            error
        });
    }
    Ok(())
}

pub fn publish_new_beneath(root: &Path, from: &Path, to: &Path) -> io::Result<()> {
    let (from_parent, from_leaf) = open_parent_beneath(root, from)?;
    let (to_parent, to_leaf) = open_parent_beneath(root, to)?;
    #[cfg(target_vendor = "apple")]
    let renamed = unsafe {
        libc::renameatx_np(
            from_parent.as_raw_fd(),
            from_leaf.as_ptr(),
            to_parent.as_raw_fd(),
            to_leaf.as_ptr(),
            libc::RENAME_EXCL,
        )
    };
    #[cfg(target_os = "linux")]
    let renamed = unsafe {
        libc::renameat2(
            from_parent.as_raw_fd(),
            from_leaf.as_ptr(),
            to_parent.as_raw_fd(),
            to_leaf.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if renamed != 0 {
        let error = io::Error::last_os_error();
        let unsupported = error.raw_os_error().is_some_and(|code| {
            code == libc::ENOTSUP || code == libc::EOPNOTSUPP || code == libc::EINVAL
        });
        return Err(if unsupported {
            io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "the filesystem holding {} cannot publish a file without replacing one; local data has to live on a volume that can, not a network or FUSE mount",
                    root.join(to).display()
                ),
            )
        } else {
            error
        });
    }
    Ok(())
}
pub fn replace_beneath(root: &Path, from: &Path, to: &Path) -> io::Result<()> {
    let (from_parent, from_leaf) = open_parent_beneath(root, from)?;
    let (to_parent, to_leaf) = open_parent_beneath(root, to)?;
    let result = unsafe {
        libc::renameat(
            from_parent.as_raw_fd(),
            from_leaf.as_ptr(),
            to_parent.as_raw_fd(),
            to_leaf.as_ptr(),
        )
    };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(crate) fn open_shared_read(
    path: &Path,
    kind: SharedReadKind,
) -> io::Result<Option<(File, u32)>> {
    let directory = matches!(kind, SharedReadKind::Directory);
    let object = OpenOptions::new()
        .read(true)
        .custom_flags(
            libc::O_NOFOLLOW | libc::O_NONBLOCK | if directory { libc::O_DIRECTORY } else { 0 },
        )
        .open(path)?;
    let metadata = object.metadata()?;
    let mode = metadata.mode() & 0o7777;
    let expected_kind = if directory {
        metadata.is_dir()
    } else {
        metadata.is_file() && metadata.nlink() == 1
    };
    if !expected_kind || metadata.uid() != unsafe { libc::geteuid() } || mode & 0o022 != 0 {
        return Err(unsafe_file());
    }
    if mode & 0o077 == 0 {
        return Ok(None);
    }
    Ok(Some((object, mode)))
}
pub(crate) fn tighten(object: &File, mode: u32) -> io::Result<()> {
    if unsafe { libc::fchmod(object.as_raw_fd(), mode as libc::mode_t) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    fn created_directory(parent_path: &Path, name: &str) -> CreatedPrivateDirectory {
        let parent = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_CLOEXEC)
            .open(parent_path)
            .unwrap();
        let name = CString::new(name).unwrap();
        let child = open_child_locator_directory(&parent, &name).unwrap();
        let metadata = child.metadata().unwrap();
        CreatedPrivateDirectory {
            parent,
            name,
            device: metadata.dev(),
            inode: metadata.ino(),
            directory: Some(child),
        }
    }

    #[test]
    fn rollback_preserves_a_replacement_at_the_created_name() {
        let root = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let child = root.path().join("child");
        create_directory(&child).unwrap();
        let created = created_directory(root.path(), "child");
        fs::rename(&child, root.path().join("original-child")).unwrap();
        create_directory(&child).unwrap();

        let failures = rollback_created_directories(vec![created]);
        assert_eq!(
            failures,
            ["created private directory was replaced before rollback"]
        );
        assert!(child.is_dir());
    }

    #[test]
    fn sync_failure_rolls_back_the_exact_new_leaf() {
        let root = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let private_root = root.path().join("private-root");
        let child = private_root.join("child");
        let mut syncs = 0;
        let error =
            create_private_directory_path_with(&child, open_child_locator_directory, |_| {
                syncs += 1;
                if syncs == 2 {
                    Err(io::Error::other("injected sync failure"))
                } else {
                    Ok(())
                }
            })
            .unwrap_err();

        assert_eq!(error.to_string(), "injected sync failure");
        assert!(!child.exists());
        assert!(!private_root.exists());
    }

    #[test]
    fn reopen_failure_after_creation_preserves_the_unretained_leaf() {
        let root = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let private_root = root.path().join("private-root");
        let child = private_root.join("child");
        let mut target_opens = 0;
        let error = create_private_directory_path_with(
            &child,
            |parent, name| {
                if name.as_bytes() == b"child" {
                    target_opens += 1;
                    if target_opens == 2 {
                        return Err(io::Error::other("injected reopen failure"));
                    }
                }
                open_child_locator_directory(parent, name)
            },
            File::sync_all,
        )
        .unwrap_err();

        let message = error.to_string();
        assert!(message.contains("injected reopen failure"));
        assert!(message.contains("created private directory identity was not retained"));
        assert!(message.contains("private directory rollback failed"));
        assert!(child.is_dir());
        assert!(private_root.is_dir());
    }

    #[test]
    fn retained_open_failure_rolls_back_root_and_child_as_one_transaction() {
        let parent = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let private_root = parent.path().join("private-root");
        let directory = private_root.join("journal");

        let error = create_private_directory_path_and_then(&directory, || {
            Err::<(), _>(io::Error::other("injected retained-open failure"))
        })
        .unwrap_err();

        assert_eq!(error.to_string(), "injected retained-open failure");
        assert!(!directory.exists());
        assert!(!private_root.exists());
    }

    #[test]
    fn retained_open_failure_preserves_a_preexisting_private_root() {
        let parent = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let private_root = parent.path().join("private-root");
        create_directory(&private_root).unwrap();
        let directory = private_root.join("journal");

        create_private_directory_path_and_then(&directory, || {
            Err::<(), _>(io::Error::other("injected retained-open failure"))
        })
        .unwrap_err();

        assert!(private_root.is_dir());
        assert!(!directory.exists());
    }

    #[test]
    fn retained_open_failure_preserves_replacement_and_reports_cleanup_failure() {
        let parent = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let private_root = parent.path().join("private-root");
        let directory = private_root.join("journal");
        let original = private_root.join("original-journal");

        let error = create_private_directory_path_and_then(&directory, || {
            fs::rename(&directory, &original)?;
            create_directory(&directory)?;
            Err::<(), _>(io::Error::other("injected retained-open failure"))
        })
        .unwrap_err();

        assert!(directory.is_dir());
        let message = error.to_string();
        assert!(message.contains("injected retained-open failure"));
        assert!(message.contains("created private directory was replaced before rollback"));
        assert!(message.contains("private directory rollback failed"));
    }

    #[test]
    fn retained_open_failure_preserves_nonempty_tree_and_combines_diagnostics() {
        let parent = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let private_root = parent.path().join("private-root");
        let directory = private_root.join("journal");
        let occupant = directory.join("record");

        let error = create_private_directory_path_and_then(&directory, || {
            fs::write(&occupant, b"occupied")?;
            Err::<(), _>(io::Error::other("injected retained-open failure"))
        })
        .unwrap_err();

        assert!(occupant.is_file());
        let message = error.to_string();
        assert!(message.contains("injected retained-open failure"));
        assert!(message.contains("private directory rollback failed"));
    }

    #[test]
    fn rollback_reports_a_created_directory_that_became_nonempty() {
        let root = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let child = root.path().join("child");
        create_directory(&child).unwrap();
        let created = created_directory(root.path(), "child");
        fs::write(child.join("later"), b"occupied").unwrap();

        let failures = rollback_created_directories(vec![created]);
        assert_eq!(failures.len(), 1);
        assert!(child.join("later").is_file());
    }
}
