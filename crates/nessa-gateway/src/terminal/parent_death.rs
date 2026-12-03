#[cfg(target_os = "macos")]
use std::sync::atomic::{AtomicI32, Ordering};

#[cfg(target_os = "macos")]
static WATCH: AtomicI32 = AtomicI32::new(-1);

#[cfg(target_os = "macos")]
static WAKE: AtomicI32 = AtomicI32::new(-1);

pub fn arm(parent: u32) {
    #[cfg(target_os = "linux")]
    linux_arm(parent);
    #[cfg(target_os = "macos")]
    macos_arm(parent);
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let _ = parent;
}

pub fn wait() {
    #[cfg(target_os = "linux")]
    linux_wait();
    #[cfg(target_os = "macos")]
    macos_wait();
}

pub fn wake(main: libc::pthread_t) {
    #[cfg(target_os = "linux")]
    unsafe {
        libc::pthread_kill(main, libc::SIGTERM);
    }
    #[cfg(target_os = "macos")]
    {
        let _ = main;
        unsafe {
            let fd = WAKE.load(Ordering::Relaxed);
            if fd >= 0 {
                let byte = [1u8];
                libc::write(fd, byte.as_ptr().cast(), 1);
            }
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let _ = main;
}

#[cfg(target_os = "linux")]
fn linux_arm(parent: u32) {
    unsafe {
        let mut set = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGTERM);
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM as libc::c_ulong);
        if libc::getppid() != parent as libc::pid_t {
            libc::_exit(0);
        }
    }
}

#[cfg(target_os = "linux")]
fn linux_wait() {
    unsafe {
        let mut set = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGTERM);
        let mut sig = 0;
        libc::sigwait(&set, &mut sig);
    }
}

#[cfg(target_os = "macos")]
fn macos_arm(parent: u32) {
    unsafe {
        let mut pipes = [0; 2];
        if libc::pipe(pipes.as_mut_ptr()) != 0 {
            libc::_exit(1);
        }
        for fd in pipes {
            libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
        }
        let queue = libc::kqueue();
        if queue < 0 {
            libc::_exit(1);
        }
        let mut changes: [libc::kevent; 2] = std::mem::zeroed();
        changes[0].ident = parent as libc::uintptr_t;
        changes[0].filter = libc::EVFILT_PROC;
        changes[0].flags = libc::EV_ADD | libc::EV_ENABLE;
        changes[0].fflags = libc::NOTE_EXIT;
        changes[1].ident = pipes[0] as libc::uintptr_t;
        changes[1].filter = libc::EVFILT_READ;
        changes[1].flags = libc::EV_ADD | libc::EV_ENABLE;
        if libc::kevent(
            queue,
            changes.as_ptr(),
            2,
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
        ) < 0
        {
            libc::_exit(1);
        }
        WATCH.store(queue, Ordering::Relaxed);
        WAKE.store(pipes[1], Ordering::Relaxed);
        if libc::getppid() != parent as libc::pid_t {
            libc::_exit(0);
        }
    }
}

#[cfg(target_os = "macos")]
fn macos_wait() {
    unsafe {
        let queue = WATCH.load(Ordering::Relaxed);
        let mut event: libc::kevent = std::mem::zeroed();
        libc::kevent(
            queue,
            std::ptr::null_mut(),
            0,
            &mut event,
            1,
            std::ptr::null_mut(),
        );
    }
}
