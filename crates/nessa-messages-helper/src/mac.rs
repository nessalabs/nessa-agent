use std::{
    env,
    ffi::{c_char, c_int, CString, OsStr},
    io,
    os::unix::{ffi::OsStrExt, process::parent_id},
    path::Path,
    ptr,
};

use nessa_messages_helper::may_ask;

const FOR_ITSELF: &str = "NESSA_MESSAGES_FOR_ITSELF";

extern "C" {
    fn responsibility_spawnattrs_setdisclaim(
        attributes: *mut libc::posix_spawnattr_t,
        disclaim: c_int,
    ) -> c_int;
}

pub(crate) fn asked_by_nessa() -> Result<(), String> {
    let own = env::current_exe()
        .and_then(|own| own.canonicalize())
        .map_err(|error| error.to_string())?;
    let mut path = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let parent = libc::c_int::try_from(parent_id()).map_err(|error| error.to_string())?;
    let written =
        unsafe { libc::proc_pidpath(parent, path.as_mut_ptr().cast(), path.len() as u32) };
    let length = usize::try_from(written).unwrap_or(0);
    let asker = Path::new(OsStr::from_bytes(&path[..length]))
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if may_ask(&asker, &own) {
        Ok(())
    } else {
        Err(format!("only Nessa may ask, not {}", asker.display()))
    }
}

pub(crate) fn answer_for_itself() -> Result<(), String> {
    if env::var_os(FOR_ITSELF).is_some() {
        return Ok(());
    }
    let own = env::current_exe().map_err(|error| error.to_string())?;
    let program = CString::new(own.as_os_str().as_bytes()).map_err(|error| error.to_string())?;
    let kept =
        env::vars_os().map(|(name, value)| [name.as_bytes(), b"=", value.as_bytes()].concat());
    let mark = format!("{FOR_ITSELF}=1").into_bytes();
    let variables = kept
        .chain([mark])
        .map(CString::new)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    let mut environment: Vec<*mut c_char> = variables
        .iter()
        .map(|each| each.as_ptr().cast_mut())
        .collect();
    environment.push(ptr::null_mut());
    let given = env::args_os()
        .skip(1)
        .map(|each| CString::new(each.as_bytes()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    let mut arguments: Vec<*mut c_char> = [&program]
        .into_iter()
        .chain(&given)
        .map(|each| each.as_ptr().cast_mut())
        .collect();
    arguments.push(ptr::null_mut());
    let flags = libc::POSIX_SPAWN_SETEXEC as libc::c_short;
    let failed = unsafe {
        let mut attributes: libc::posix_spawnattr_t = ptr::null_mut();
        [
            libc::posix_spawnattr_init(&mut attributes),
            libc::posix_spawnattr_setflags(&mut attributes, flags),
            responsibility_spawnattrs_setdisclaim(&mut attributes, 1),
        ]
        .into_iter()
        .find(|&failed| failed != 0)
        .unwrap_or_else(|| {
            libc::posix_spawn(
                ptr::null_mut(),
                program.as_ptr(),
                ptr::null(),
                &attributes,
                arguments.as_ptr(),
                environment.as_ptr(),
            )
        })
    };
    Err(io::Error::from_raw_os_error(failed).to_string())
}
