use super::NotStarted;
use std::io;

static HELD_SPAWNS: std::sync::Mutex<()> = std::sync::Mutex::new(());

const HOLD_LIMIT_MS: libc::c_int = 30_000;

pub struct Hold {
    report_read: std::os::fd::OwnedFd,
    report_write: std::os::fd::OwnedFd,
    release_read: std::os::fd::OwnedFd,
    release_write: std::os::fd::OwnedFd,
}

impl Hold {
    pub fn new() -> io::Result<Self> {
        let (report_read, report_write) = cloexec_pipe()?;
        let (release_read, release_write) = cloexec_pipe()?;
        Ok(Self {
            report_read,
            report_write,
            release_read,
            release_write,
        })
    }

    pub fn hook(&self) -> impl FnMut() -> io::Result<()> + Send + Sync + 'static {
        use std::os::fd::AsRawFd;
        let (report_read, report_write, release_read, release_write) = (
            self.report_read.as_raw_fd(),
            self.report_write.as_raw_fd(),
            self.release_read.as_raw_fd(),
            self.release_write.as_raw_fd(),
        );
        move || {
            // SAFETY: async-signal-safe calls on descriptors this fork inherited.
            unsafe {
                libc::close(report_read);
                libc::close(release_write);
                let pid = libc::getpid().to_ne_bytes();
                if !write_all(report_write, &pid) {
                    return Err(io::Error::from(io::ErrorKind::BrokenPipe));
                }
                libc::close(report_write);
                let mut waiting = libc::pollfd {
                    fd: release_read,
                    events: libc::POLLIN,
                    revents: 0,
                };
                loop {
                    let ready = libc::poll(&mut waiting, 1, HOLD_LIMIT_MS);
                    if ready < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted
                    {
                        continue;
                    }
                    if ready != 1 {
                        return Err(io::Error::from(io::ErrorKind::TimedOut));
                    }
                    let mut byte = 0u8;
                    let read = libc::read(release_read, (&mut byte as *mut u8).cast(), 1);
                    if read == 1 {
                        return Ok(());
                    }
                    if read < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                        continue;
                    }
                    return Err(io::Error::from(io::ErrorKind::BrokenPipe));
                }
            }
        }
    }

    pub fn spawn<T: Send, R>(
        self,
        spawn: impl FnOnce() -> io::Result<T> + Send,
        record: impl FnOnce(u32) -> Result<(), R>,
    ) -> Result<T, NotStarted<R>> {
        use std::os::fd::AsRawFd;
        let Self {
            report_read,
            report_write,
            release_read,
            release_write,
        } = self;
        let _one_at_a_time = HELD_SPAWNS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::thread::scope(|scope| {
            let spawner = scope.spawn(move || {
                let spawned = spawn();
                drop((report_write, release_read));
                spawned
            });
            let mut pid = [0u8; 4];
            let reported = readable_within(report_read.as_raw_fd(), HOLD_LIMIT_MS)
                && read_exact(report_read.as_raw_fd(), &mut pid);
            drop(report_read);
            let recorded = reported.then(|| record(u32::from_ne_bytes(pid)));
            if matches!(recorded, Some(Ok(()))) {
                write_all(release_write.as_raw_fd(), &[1]);
            }
            drop(release_write);
            let spawned = spawner
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            match (recorded, spawned) {
                (Some(Ok(())), Ok(child)) => Ok(child),
                (Some(Err(refusal)), _) => Err(NotStarted::Refused(refusal)),
                (_, Err(error)) => Err(NotStarted::Failed(error)),
                (None, Ok(_)) => Err(NotStarted::Failed(io::Error::other(
                    "the held child did not report its process",
                ))),
            }
        })
    }
}

fn write_all(fd: libc::c_int, mut bytes: &[u8]) -> bool {
    while !bytes.is_empty() {
        // SAFETY: writes from a live slice to a descriptor the caller owns.
        let wrote = unsafe { libc::write(fd, bytes.as_ptr().cast(), bytes.len()) };
        if wrote > 0 {
            bytes = &bytes[wrote as usize..];
        } else if wrote < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        } else {
            return false;
        }
    }
    true
}

fn readable_within(fd: libc::c_int, limit_ms: libc::c_int) -> bool {
    let mut waiting = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        // SAFETY: polls one live descriptor the caller owns.
        let ready = unsafe { libc::poll(&mut waiting, 1, limit_ms) };
        if ready < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        }
        return ready == 1;
    }
}

fn read_exact(fd: libc::c_int, mut buffer: &mut [u8]) -> bool {
    while !buffer.is_empty() {
        // SAFETY: reads into a live slice from a descriptor the caller owns.
        let read = unsafe { libc::read(fd, buffer.as_mut_ptr().cast(), buffer.len()) };
        if read > 0 {
            buffer = &mut buffer[read as usize..];
        } else if read < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        } else {
            return false;
        }
    }
    true
}

fn cloexec_pipe() -> io::Result<(std::os::fd::OwnedFd, std::os::fd::OwnedFd)> {
    use std::os::fd::FromRawFd;
    let mut ends = [0 as libc::c_int; 2];
    #[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
    // SAFETY: pipe2 writes two descriptors into the array it is given.
    let made = unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC) };
    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "freebsd")))]
    // SAFETY: pipe writes two descriptors into the array it is given.
    let made = unsafe {
        let made = libc::pipe(ends.as_mut_ptr());
        if made == 0 {
            libc::fcntl(ends[0], libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(ends[1], libc::F_SETFD, libc::FD_CLOEXEC);
        }
        made
    };
    if made != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: both descriptors were just made and nothing else owns them.
    let (read, write) = unsafe {
        (
            std::os::fd::OwnedFd::from_raw_fd(ends[0]),
            std::os::fd::OwnedFd::from_raw_fd(ends[1]),
        )
    };
    Ok((above_stdio(read)?, above_stdio(write)?))
}

fn above_stdio(fd: std::os::fd::OwnedFd) -> io::Result<std::os::fd::OwnedFd> {
    use std::os::fd::{AsRawFd, FromRawFd};
    if fd.as_raw_fd() > 2 {
        return Ok(fd);
    }
    // SAFETY: F_DUPFD_CLOEXEC makes a new descriptor at 3 or above for a live one.
    let moved = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_DUPFD_CLOEXEC, 3) };
    if moved < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the descriptor was just made and nothing else owns it.
    Ok(unsafe { std::os::fd::OwnedFd::from_raw_fd(moved) })
}
