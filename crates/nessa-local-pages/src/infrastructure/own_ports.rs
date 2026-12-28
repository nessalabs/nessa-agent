use std::collections::BTreeSet;
use std::io;
#[cfg(unix)]
use std::os::fd::RawFd;

#[cfg(unix)]
use socket2::SockAddr;

use crate::OwnPorts;

pub struct ThisProcess;

#[cfg(unix)]
impl OwnPorts for ThisProcess {
    fn listening(&self) -> io::Result<BTreeSet<u16>> {
        let mut ports = BTreeSet::new();
        for open in std::fs::read_dir("/dev/fd")? {
            let descriptor = open?.file_name().to_string_lossy().parse();
            ports.extend(descriptor.ok().and_then(listens_on));
        }
        Ok(ports)
    }
}

#[cfg(not(unix))]
impl OwnPorts for ThisProcess {
    fn listening(&self) -> io::Result<BTreeSet<u16>> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(unix)]
fn listens_on(descriptor: RawFd) -> Option<u16> {
    let connected = named(descriptor, libc::getpeername).is_some();
    let port = named(descriptor, libc::getsockname)?.as_socket()?.port();
    (kind(descriptor)? == libc::SOCK_STREAM && !connected && port != 0).then_some(port)
}

#[cfg(unix)]
type Names = unsafe extern "C" fn(RawFd, *mut libc::sockaddr, *mut libc::socklen_t) -> libc::c_int;

#[cfg(unix)]
fn named(descriptor: RawFd, which: Names) -> Option<SockAddr> {
    // SAFETY: the kernel answers for any number, open or not, and writes at most
    // `length` bytes to the storage `try_init` lends for this call.
    let ((), address) = unsafe {
        SockAddr::try_init(
            |storage, length| match which(descriptor, storage.cast(), length) {
                0 => Ok(()),
                _ => Err(io::Error::last_os_error()),
            },
        )
    }
    .ok()?;
    Some(address)
}

#[cfg(unix)]
fn kind(descriptor: RawFd) -> Option<libc::c_int> {
    let mut kind: libc::c_int = 0;
    let mut length = size_of::<libc::c_int>() as libc::socklen_t;
    // SAFETY: the kernel answers for any number, open or not, and writes at most
    // `length` bytes to `kind`, which outlives the call.
    let told = unsafe {
        libc::getsockopt(
            descriptor,
            libc::SOL_SOCKET,
            libc::SO_TYPE,
            (&raw mut kind).cast(),
            &raw mut length,
        )
    };
    (told == 0).then_some(kind)
}
