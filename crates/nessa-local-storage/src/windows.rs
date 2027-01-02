use super::*;
use std::{
    ffi::{c_void, OsStr},
    fs,
    mem::{size_of, zeroed},
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle},
    },
    path::{Component, PathBuf, Prefix},
    ptr::{addr_of_mut, null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, *},
    Storage::FileSystem::*,
    System::{
        Threading::*,
        WindowsProgramming::{
            FILE_RENAME_FLAG_POSIX_SEMANTICS, FILE_RENAME_FLAG_REPLACE_IF_EXISTS,
        },
    },
};
mod native_directory;
mod retained_directory;
pub use native_directory::{
    create_pinned_file_at, create_protected_directory_at, create_protected_file_at,
    create_protected_subdirectory_at, create_session_directory_at, open_directory_at, open_file_at,
    open_relative_directory, open_relative_file, open_session_directory_at,
    open_verified_directory_at, open_verified_file_at, reacquire_exclusive_file,
    relative_entry_kind, relative_names, release_directory_writes, release_file_writes,
    remove_handle, rename_handle_at, seal_directory_writes, DirectoryAcl, NativeObjectId,
    RelativeEntryKind,
};
pub(crate) use retained_directory::{
    validate_native_name, RetainedDirectory, RetainedDirectoryEntries,
};

struct LocalAllocation(*mut c_void);
impl Drop for LocalAllocation {
    fn drop(&mut self) {
        unsafe {
            LocalFree(self.0);
        }
    }
}
struct User {
    _buffer: Vec<usize>,
    sid: PSID,
}
impl User {
    fn current() -> io::Result<Self> {
        unsafe {
            let mut token = null_mut();
            check(OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_QUERY,
                &mut token,
            ))?;
            let mut needed = 0;
            GetTokenInformation(token, TokenUser, null_mut(), 0, &mut needed);
            let mut buffer = vec![0usize; (needed as usize).div_ceil(size_of::<usize>())];
            let result = GetTokenInformation(
                token,
                TokenUser,
                buffer.as_mut_ptr().cast(),
                needed,
                &mut needed,
            );
            let error = io::Error::last_os_error();
            CloseHandle(token);
            if result == 0 {
                return Err(error);
            }
            let sid = (*(buffer.as_ptr().cast::<TOKEN_USER>())).User.Sid;
            Ok(Self {
                _buffer: buffer,
                sid,
            })
        }
    }
    fn descriptor(&self, directory: bool) -> io::Result<LocalAllocation> {
        self.descriptor_with_access(directory, "FA")
    }

    fn descriptor_with_access(&self, directory: bool, access: &str) -> io::Result<LocalAllocation> {
        unsafe {
            let mut text = null_mut();
            check(ConvertSidToStringSidW(self.sid, &mut text))?;
            let allocation = LocalAllocation(text.cast());
            let mut length = 0;
            while *text.add(length) != 0 {
                length += 1;
            }
            let sid = String::from_utf16(std::slice::from_raw_parts(text, length))
                .map_err(|_| unsafe_file())?;
            drop(allocation);
            let inherit = if directory { "OICI" } else { "" };
            let sddl = format!("O:{sid}D:P(A;{inherit};{access};;;{sid})(A;{inherit};FA;;;SY)");
            let wide: Vec<u16> = sddl.encode_utf16().chain(Some(0)).collect();
            let mut descriptor = null_mut();
            check(ConvertStringSecurityDescriptorToSecurityDescriptorW(
                wide.as_ptr(),
                1,
                &mut descriptor,
                null_mut(),
            ))?;
            Ok(LocalAllocation(descriptor))
        }
    }
}
fn check(result: i32) -> io::Result<()> {
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
fn wide(path: &Path) -> io::Result<Vec<u16>> {
    if !path.is_absolute()
        || !matches!(path.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)))
    {
        return Err(unsafe_file());
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if wide.contains(&0)
        || path.components().any(|component| match component {
            Component::ParentDir => true,
            Component::Normal(name) => ambiguous_component(name),
            _ => false,
        })
        || path
            .as_os_str()
            .to_string_lossy()
            .get(2..)
            .is_some_and(|p| p.contains(':'))
    {
        return Err(unsafe_file());
    }
    let normalized: PathBuf = path.components().collect();
    Ok(r"\\?\"
        .encode_utf16()
        .chain(normalized.as_os_str().encode_wide().map(|unit| {
            if unit == u16::from(b'/') {
                u16::from(b'\\')
            } else {
                unit
            }
        }))
        .chain(Some(0))
        .collect())
}
fn ambiguous_component(name: &OsStr) -> bool {
    if name
        .encode_wide()
        .last()
        .is_some_and(|unit| unit == u16::from(b'.') || unit == u16::from(b' '))
    {
        return true;
    }
    let text = name.to_string_lossy();
    let stem = text
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ');
    ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"]
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
        || stem.get(..3).is_some_and(|prefix| {
            (prefix.eq_ignore_ascii_case("COM") || prefix.eq_ignore_ascii_case("LPT"))
                && matches!(
                    &stem[3..],
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
        })
}
fn information(file: &File) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    unsafe {
        let mut info = zeroed();
        check(GetFileInformationByHandle(file.as_raw_handle(), &mut info))?;
        if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(unsafe_file());
        }
        Ok(info)
    }
}
fn check_parents(path: &Path) -> io::Result<()> {
    for parent in path.ancestors().skip(1).filter(|p| p.parent().is_some()) {
        let file = raw_open(
            parent,
            FILE_READ_ATTRIBUTES | READ_CONTROL,
            OPEN_EXISTING,
            null(),
        )?;
        information(&file)?;
    }
    Ok(())
}
fn raw_open(
    path: &Path,
    access: u32,
    disposition: u32,
    attributes: *const SECURITY_ATTRIBUTES,
) -> io::Result<File> {
    raw_open_sharing(
        path,
        access,
        disposition,
        attributes,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
    )
}
fn raw_open_sharing(
    path: &Path,
    access: u32,
    disposition: u32,
    attributes: *const SECURITY_ATTRIBUTES,
    share: u32,
) -> io::Result<File> {
    unsafe {
        let path = wide(path)?;
        let handle = CreateFileW(
            path.as_ptr(),
            access,
            share,
            attributes,
            disposition,
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            null_mut(),
        );
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(File::from_raw_handle(handle))
    }
}
fn verify_acl(file: &File) -> io::Result<()> {
    let (descriptor, _) = query_stored_dacl(file)?;
    let mut control = 0;
    let mut revision = 0;
    unsafe {
        check(GetSecurityDescriptorControl(
            descriptor.as_ptr().cast_mut().cast(),
            &mut control,
            &mut revision,
        ))?;
    }
    if control & SE_DACL_PROTECTED == 0 {
        return Err(unsafe_file());
    }
    verify_provider_acl(file)
}

fn query_stored_dacl(file: &File) -> io::Result<(Vec<u32>, usize)> {
    const CAPACITY: usize = 64 * 1024;
    let mut descriptor = vec![0u32; CAPACITY / size_of::<u32>()];
    let mut needed = 0;
    let status = unsafe {
        windows_sys::Wdk::Storage::FileSystem::NtQuerySecurityObject(
            file.as_raw_handle(),
            DACL_SECURITY_INFORMATION,
            descriptor.as_mut_ptr().cast(),
            CAPACITY as u32,
            &mut needed,
        )
    };
    if status < 0 {
        return Err(io::Error::from_raw_os_error(
            unsafe { RtlNtStatusToDosError(status) } as i32,
        ));
    }
    if !(20..=CAPACITY).contains(&(needed as usize)) {
        return Err(unsafe_file());
    }
    Ok((descriptor, needed as usize))
}

fn verify_provider_acl(file: &File) -> io::Result<()> {
    unsafe {
        let handle = file.as_raw_handle();
        let mut flags = 0;
        check(GetVolumeInformationByHandleW(
            handle,
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            &mut flags,
            null_mut(),
            0,
        ))?;
        if flags & 0x8 == 0 {
            return Err(unsafe_file());
        }
        let user = User::current()?;
        let mut owner = null_mut();
        let mut acl = null_mut();
        let mut sd = null_mut();
        let status = GetSecurityInfo(
            handle,
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut acl,
            null_mut(),
            &mut sd,
        );
        if status != 0 {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        let _allocation = LocalAllocation(sd);
        let mut control = 0;
        let mut revision = 0;
        check(GetSecurityDescriptorControl(
            sd,
            &mut control,
            &mut revision,
        ))?;
        if owner.is_null()
            || EqualSid(owner, user.sid) == 0
            || acl.is_null()
            || control & SE_DACL_PROTECTED == 0
        {
            return Err(unsafe_file());
        }
        let mut has_user = false;
        for index in 0..(*acl).AceCount {
            let mut ace = null_mut();
            check(GetAce(acl, index as u32, &mut ace))?;
            let header = &*ace.cast::<ACE_HEADER>();
            if header.AceType != 0
                || (header.AceFlags as u32) & (INHERITED_ACE | INHERIT_ONLY_ACE) != 0
            {
                return Err(unsafe_file());
            }
            let allowed = &*ace.cast::<ACCESS_ALLOWED_ACE>();
            let sid = (&allowed.SidStart as *const u32).cast_mut().cast();
            if IsValidSid(sid) == 0 {
                return Err(unsafe_file());
            }
            if EqualSid(sid, user.sid) != 0 {
                has_user = true;
            } else if IsWellKnownSid(sid, WinLocalSystemSid) == 0 {
                return Err(unsafe_file());
            }
        }
        if !has_user {
            return Err(unsafe_file());
        }
        Ok(())
    }
}
pub fn verify_file(file: &File) -> io::Result<()> {
    let info = information(file)?;
    if info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
        return Err(unsafe_file());
    }
    match info.nNumberOfLinks {
        1 => verify_acl(file),
        0 => Err(replaced_file()),
        _ => Err(unsafe_file()),
    }
}
pub fn open(path: &Path, mode: OpenMode) -> io::Result<File> {
    open_with_additional_access(path, mode, 0)
}
fn open_with_additional_access(
    path: &Path,
    mode: OpenMode,
    additional_access: u32,
) -> io::Result<File> {
    check_parents(path)?;
    let user = User::current()?;
    let descriptor = user.descriptor(false)?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: 0,
    };
    let access = GENERIC_READ
        | additional_access
        | if matches!(mode, OpenMode::Read | OpenMode::ReadNonblocking) {
            0
        } else {
            GENERIC_WRITE
        };
    let disposition = match mode {
        OpenMode::Read | OpenMode::ReadNonblocking | OpenMode::ReadWrite => OPEN_EXISTING,
        OpenMode::OpenOrCreate => OPEN_ALWAYS,
        OpenMode::CreateNew => CREATE_NEW,
    };
    let file = raw_open(path, access, disposition, &attributes)?;
    verify_file(&file)?;
    Ok(file)
}
fn lock_temporary(file: &File) -> io::Result<()> {
    let mut overlapped: windows_sys::Win32::System::IO::OVERLAPPED = unsafe { zeroed() };
    unsafe {
        check(LockFileEx(
            file.as_raw_handle(),
            LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
            0,
            1,
            0,
            &mut overlapped,
        ))
    }
}
pub fn open_temporary(path: &Path) -> io::Result<File> {
    let file = open_with_additional_access(path, OpenMode::CreateNew, DELETE)?;
    lock_temporary(&file)?;
    Ok(file)
}
pub fn verify_directory(path: &Path) -> io::Result<()> {
    check_parents(path)?;
    let file = raw_open(
        path,
        FILE_READ_ATTRIBUTES | READ_CONTROL,
        OPEN_EXISTING,
        null(),
    )?;
    if information(&file)?.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY == 0 {
        return Err(unsafe_file());
    }
    verify_acl(&file)
}
pub fn create_directory(path: &Path) -> io::Result<()> {
    if path.exists() {
        return verify_directory(path);
    }
    let parent = path.parent().ok_or_else(unsafe_file)?;
    if !parent.exists() {
        create_directory(parent)?;
    }
    check_parents(path)?;
    let descriptor = User::current()?.descriptor(true)?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: 0,
    };
    let result = unsafe { CreateDirectoryW(wide(path)?.as_ptr(), &attributes) };
    if result == 0 && io::Error::last_os_error().kind() != io::ErrorKind::AlreadyExists {
        return Err(io::Error::last_os_error());
    }
    verify_directory(path)
}

pub fn create_directory_exclusive(path: &Path) -> io::Result<()> {
    if path.parent().is_none_or(|parent| !parent.exists()) {
        return Err(unsafe_file());
    }
    check_parents(path)?;
    let descriptor = User::current()?.descriptor(true)?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: 0,
    };
    let result = unsafe { CreateDirectoryW(wide(path)?.as_ptr(), &attributes) };
    if result == 0 {
        return Err(io::Error::last_os_error());
    }
    if let Err(error) = verify_directory(path) {
        let _ = fs::remove_dir(path);
        return Err(error);
    }
    Ok(())
}

pub fn create_directory_beneath(root: &Path, relative: &Path) -> io::Result<()> {
    if relative.components().next().is_none()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(unsafe_file());
    }
    verify_directory(root)?;
    create_directory(&root.join(relative))
}
pub fn open_beneath(root: &Path, relative: &Path, mode: OpenMode) -> io::Result<File> {
    if relative.components().next().is_none()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(unsafe_file());
    }
    verify_directory(root)?;
    open(&root.join(relative), mode)
}
pub fn open_temporary_beneath(root: &Path, relative: &Path) -> io::Result<File> {
    if relative.components().next().is_none()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(unsafe_file());
    }
    verify_directory(root)?;
    open_temporary(&root.join(relative))
}
pub fn sync_directory(_: &Path) -> io::Result<()> {
    Ok(())
}
pub fn sync_tree(root: &Path) -> io::Result<()> {
    verify_directory(root)?;
    sync_directory(root)
}
pub fn remove_file_beneath(root: &Path, relative: &Path) -> io::Result<()> {
    let path = beneath(root, relative)?;
    check_parents(&path)?;
    fs::remove_file(path)
}

pub fn remove_reserved_beneath(file: &File, _: &Path, _: &Path) -> io::Result<()> {
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        check(SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            (&raw const disposition).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        ))
    }
}

pub fn remove_directory_beneath(root: &Path, relative: &Path) -> io::Result<()> {
    let path = beneath(root, relative)?;
    check_parents(&path)?;
    fs::remove_dir(path)
}

fn beneath(root: &Path, relative: &Path) -> io::Result<PathBuf> {
    if relative.components().next().is_none()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(unsafe_file());
    }
    verify_directory(root)?;
    Ok(root.join(relative))
}

pub fn sync_directory_beneath(root: &Path, relative: &Path) -> io::Result<()> {
    if relative.as_os_str().is_empty() {
        verify_directory(root)
    } else {
        verify_directory(&root.join(relative))
    }
}

pub fn clear_stale_temporaries(directory: &Path) -> io::Result<()> {
    verify_directory(directory)?;
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        if !crate::is_stale_temporary_name(&name) {
            continue;
        }
        let path = entry.path();
        let file = match open_with_additional_access(&path, OpenMode::Read, DELETE) {
            Ok(file) => file,
            Err(error)
                if error.kind() == io::ErrorKind::NotFound
                    || error.kind() == io::ErrorKind::PermissionDenied =>
            {
                continue;
            }
            Err(error) => return Err(error),
        };
        if let Err(error) = lock_temporary(&file) {
            if error.raw_os_error() == Some(ERROR_LOCK_VIOLATION as i32)
                || error.kind() == io::ErrorKind::WouldBlock
                || error.kind() == io::ErrorKind::PermissionDenied
            {
                continue;
            }
            return Err(error);
        }
        if let Err(error) = remove_reserved_beneath(&file, directory, Path::new(&name)) {
            if error.kind() != io::ErrorKind::NotFound
                && error.kind() != io::ErrorKind::PermissionDenied
            {
                return Err(error);
            }
        }
    }
    Ok(())
}
fn rename_file(file: &File, to: &Path, replace: bool) -> io::Result<()> {
    let name = wide(to)?;
    let name_bytes = name
        .len()
        .checked_sub(1)
        .and_then(|length| length.checked_mul(size_of::<u16>()))
        .and_then(|length| u32::try_from(length).ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "destination is too long"))?;
    let bytes = std::mem::offset_of!(FILE_RENAME_INFO, FileName)
        .checked_add(name.len().checked_mul(size_of::<u16>()).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "destination is too long")
        })?)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "destination is too long"))?;
    let buffer_bytes = u32::try_from(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "destination is too long"))?;
    let words = bytes.div_ceil(size_of::<usize>());
    let mut buffer = vec![0usize; words];
    let rename = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    unsafe {
        (*rename).Anonymous.Flags = if replace {
            FILE_RENAME_FLAG_REPLACE_IF_EXISTS | FILE_RENAME_FLAG_POSIX_SEMANTICS
        } else {
            0
        };
        (*rename).RootDirectory = null_mut();
        (*rename).FileNameLength = name_bytes;
        std::ptr::copy_nonoverlapping(
            name.as_ptr(),
            addr_of_mut!((*rename).FileName).cast::<u16>(),
            name.len(),
        );
        check(SetFileInformationByHandle(
            file.as_raw_handle(),
            if replace {
                FileRenameInfoEx
            } else {
                FileRenameInfo
            },
            rename.cast(),
            buffer_bytes,
        ))
    }
}

pub fn replace(from: &Path, to: &Path) -> io::Result<()> {
    check_parents(from)?;
    check_parents(to)?;
    let source = open_with_additional_access(from, OpenMode::Read, DELETE)?;
    rename_file(&source, to, true)
}
pub fn publish_new(from: &Path, to: &Path) -> io::Result<()> {
    check_parents(from)?;
    check_parents(to)?;
    unsafe {
        check(MoveFileExW(
            wide(from)?.as_ptr(),
            wide(to)?.as_ptr(),
            MOVEFILE_WRITE_THROUGH,
        ))
    }
}
pub fn publish_new_beneath(root: &Path, from: &Path, to: &Path) -> io::Result<()> {
    if from.components().next().is_none()
        || to.components().next().is_none()
        || from
            .components()
            .chain(to.components())
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(unsafe_file());
    }
    verify_directory(root)?;
    publish_new(&root.join(from), &root.join(to))
}
pub fn replace_beneath(root: &Path, from: &Path, to: &Path) -> io::Result<()> {
    if from.components().next().is_none()
        || to.components().next().is_none()
        || from
            .components()
            .chain(to.components())
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(unsafe_file());
    }
    verify_directory(root)?;
    replace(&root.join(from), &root.join(to))
}

pub(crate) fn open_shared_read(_: &Path, _: SharedReadKind) -> io::Result<Option<(File, u32)>> {
    Err(unsafe_file())
}
pub(crate) fn tighten(_: &File, _: u32) -> io::Result<()> {
    Err(unsafe_file())
}
#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
