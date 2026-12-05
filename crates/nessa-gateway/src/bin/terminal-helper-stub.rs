#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

#[cfg(not(unix))]
fn main() {
    std::process::exit(2);
}

#[cfg(unix)]
mod unix_stub {
    use nessa_gateway::terminal::helper_socket::{bind, same_user};
    use nessa_gateway::terminal::ipc::{
        self, HelperMessage, InventoryResume, InventorySession, SessionLife,
    };
    use nessa_gateway::terminal::ResumeChange;
    use nessa_gateway::terminal::StartSpec;
    use std::collections::HashMap;
    use std::io::{BufReader, Read};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    struct Shell {
        pid: i32,
        spec: StartSpec,
        resume: InventoryResume,
        resume_revision: u64,
    }

    struct Guardian {
        command: OwnedFd,
        reply: OwnedFd,
    }

    pub fn main() {
        let mut socket = None;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            if arg == "--socket" {
                socket = args.next().map(PathBuf::from);
            }
        }
        let Some(socket) = socket else {
            std::process::exit(2);
        };
        let generation = fresh_generation();
        let guardian = start_guardian();
        let listener = bind(&socket).unwrap_or_else(|_| std::process::exit(1));
        let shells = Arc::new(Mutex::new(HashMap::<String, Shell>::new()));
        serve(listener, generation, socket, guardian, shells);
    }

    fn fresh_generation() -> u64 {
        let mut bytes = [0u8; 8];
        if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
            let _ = file.read_exact(&mut bytes);
        }
        let generation = u64::from_ne_bytes(bytes);
        if generation == 0 {
            1
        } else {
            generation
        }
    }

    fn serve(
        listener: std::os::unix::net::UnixListener,
        generation: u64,
        socket: PathBuf,
        guardian: Guardian,
        shells: Arc<Mutex<HashMap<String, Shell>>>,
    ) {
        loop {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            if !same_user(&stream) {
                continue;
            }
            let Ok(mut writer) = stream.try_clone() else {
                continue;
            };
            let _ = ipc::write_frame(&mut writer, generation, &HelperMessage::Ready);
            for page in inventory(generation, &shells) {
                let _ = ipc::write_frame(&mut writer, generation, &page);
            }
            let mut reader = BufReader::new(stream);
            let mut views: HashMap<String, Vec<(u64, String)>> = HashMap::new();
            while let Ok(envelope) = ipc::read_frame(&mut reader) {
                if envelope.generation != generation {
                    continue;
                }
                if matches!(envelope.message, HelperMessage::Shutdown) {
                    std::process::exit(0);
                }
                let attached = matches!(envelope.message, HelperMessage::Attach { .. });
                let reply = handle(&socket, &guardian, &shells, &mut views, envelope.message);
                let mut failed = false;
                for message in reply {
                    if ipc::write_frame(&mut writer, generation, &message).is_err() {
                        failed = true;
                        break;
                    }
                }
                if failed {
                    break;
                }
                if attached && drop_connection(&socket) {
                    break;
                }
            }
        }
    }

    fn drop_connection(socket: &Path) -> bool {
        static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if drop_once_marker(socket).is_file()
            && !ONCE.swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            let _ = std::fs::write(dropped_marker(socket), b"1");
            true
        } else {
            false
        }
    }

    fn dropped_marker(socket: &Path) -> PathBuf {
        let mut name = socket.as_os_str().to_owned();
        name.push(".dropped");
        PathBuf::from(name)
    }

    fn drop_once_marker(socket: &Path) -> PathBuf {
        let mut name = socket.as_os_str().to_owned();
        name.push(".drop-once");
        PathBuf::from(name)
    }

    fn inventory(generation: u64, shells: &Mutex<HashMap<String, Shell>>) -> Vec<HelperMessage> {
        let shells = shells
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        ipc::inventory_pages(
            generation,
            shells
                .iter()
                .map(|(id, shell)| InventorySession {
                    id: id.clone(),
                    spec: shell.spec.clone(),
                    life: SessionLife::Running,
                    program_status: None,
                    resume: shell.resume.clone(),
                    resume_revision: shell.resume_revision,
                })
                .collect(),
        )
    }

    fn handle(
        socket: &Path,
        guardian: &Guardian,
        shells: &Mutex<HashMap<String, Shell>>,
        views: &mut HashMap<String, Vec<(u64, String)>>,
        message: HelperMessage,
    ) -> Vec<HelperMessage> {
        match message {
            HelperMessage::Open { id, spec } => {
                let spec = *spec;
                if shells
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .contains_key(&id)
                {
                    return vec![HelperMessage::OpenFailed {
                        id,
                        reason: "already open".into(),
                    }];
                }
                match guardian.spawn_shell() {
                    Some(pid) => {
                        let _ = std::fs::write(pid_path(socket, &id), pid.to_string());
                        shells
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .insert(
                                id.clone(),
                                Shell {
                                    pid,
                                    spec,
                                    resume: InventoryResume::Unset,
                                    resume_revision: 0,
                                },
                            );
                        if std::env::var_os("NESSA_STUB_HOLD_OPEN").is_some() {
                            Vec::new()
                        } else {
                            vec![HelperMessage::Opened { id }]
                        }
                    }
                    None => vec![HelperMessage::OpenFailed {
                        id,
                        reason: "stub could not start a shell".into(),
                    }],
                }
            }
            HelperMessage::Attach {
                id,
                connection,
                view,
            } => {
                views
                    .entry(id.clone())
                    .or_default()
                    .push((connection, view.clone()));
                let label = if dropped_marker(socket).is_file() {
                    "replayed"
                } else {
                    "attached"
                };
                vec![HelperMessage::Output {
                    id,
                    connection,
                    view,
                    messages: raw_frames(label).unwrap_or_default(),
                }]
            }
            HelperMessage::Input { id, bytes } => {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                fanout(id, views, &text)
            }
            HelperMessage::Resize { id, cols, rows } => {
                if let Some(size) =
                    nessa_gateway::terminal::GridSize::new(u64::from(cols), u64::from(rows))
                {
                    if let Some(shell) = shells
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .get_mut(&id)
                    {
                        shell.spec.size = size;
                    }
                }
                fanout(id, views, &format!("{cols}x{rows}"))
            }
            HelperMessage::Rename { id, title, token } => {
                let mut shells = shells
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let Some(identity) = shells
                    .get_mut(&id)
                    .and_then(|shell| shell.spec.identity.as_mut())
                else {
                    return Vec::new();
                };
                identity.title = title.clone();
                vec![HelperMessage::Renamed { id, token, title }]
            }
            HelperMessage::Close { id, token } => {
                reap(guardian, shells, &id);
                let _ = std::fs::remove_file(pid_path(socket, &id));
                shells
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .remove(&id);
                views.remove(&id);
                vec![HelperMessage::Closed { id, token }]
            }
            HelperMessage::ForgetResume {
                id,
                token,
                revision,
            } => {
                let reported = if let Some(shell) = shells
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .get_mut(&id)
                {
                    let newer = revision.is_some_and(|expected| shell.resume_revision != expected);
                    if !newer {
                        shell.resume = InventoryResume::Forgotten;
                    }
                    shell.resume_revision
                } else {
                    0
                };
                vec![HelperMessage::Resume {
                    id,
                    change: ResumeChange::Forget,
                    token,
                    revision: reported,
                }]
            }
            HelperMessage::Shutdown => std::process::exit(0),
            _ => Vec::new(),
        }
    }

    fn fanout(
        id: String,
        views: &HashMap<String, Vec<(u64, String)>>,
        text: &str,
    ) -> Vec<HelperMessage> {
        let Some(messages) = raw_frames(text) else {
            return Vec::new();
        };
        views
            .get(&id)
            .into_iter()
            .flatten()
            .map(|(connection, view)| HelperMessage::Output {
                id: id.clone(),
                connection: *connection,
                view: view.clone(),
                messages: messages.clone(),
            })
            .collect()
    }

    fn raw_frames(text: &str) -> Option<Vec<serde_json::Value>> {
        ipc::raw_message(frame(text)).map(|raw| vec![raw])
    }

    fn frame(text: &str) -> String {
        serde_json::json!({
            "Frame": {
                "v": 1,
                "seq": 1,
                "cursor": { "col": 0, "row": 0, "visible": true },
                "rows": [{ "y": 0, "cells": [[text, 1, 0]] }],
                "total": 1,
                "scrollback": 0
            }
        })
        .to_string()
    }

    fn pid_path(socket: &Path, id: &str) -> PathBuf {
        let mut name = socket.as_os_str().to_owned();
        name.push(".");
        name.push(id);
        name.push(".pid");
        PathBuf::from(name)
    }

    fn start_guardian() -> Guardian {
        let (command_read, command_write) = cloexec_pipe();
        let (reply_read, reply_write) = cloexec_pipe();
        let child = unsafe { libc::fork() };
        if child < 0 {
            std::process::exit(1);
        }
        if child == 0 {
            drop(command_write);
            drop(reply_read);
            guardian_main(command_read.as_raw_fd(), reply_write.as_raw_fd());
        }
        drop(command_read);
        drop(reply_write);
        Guardian {
            command: command_write,
            reply: reply_read,
        }
    }

    fn cloexec_pipe() -> (OwnedFd, OwnedFd) {
        let mut fds = [0; 2];
        if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
            std::process::exit(1);
        }
        unsafe {
            libc::fcntl(fds[0], libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(fds[1], libc::F_SETFD, libc::FD_CLOEXEC);
            (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1]))
        }
    }

    fn guardian_main(command: i32, reply: i32) -> ! {
        let mut children = Vec::new();
        loop {
            let mut byte = [0u8; 1];
            let read = unsafe { libc::read(command, byte.as_mut_ptr().cast(), 1) };
            if read <= 0 {
                for pid in &children {
                    unsafe { libc::kill(*pid, libc::SIGKILL) };
                }
                for pid in &children {
                    let mut status = 0;
                    unsafe { libc::waitpid(*pid, &mut status, 0) };
                }
                unsafe { libc::_exit(0) };
            }
            match byte[0] {
                1 => {
                    let pid = fork_sleep();
                    if pid > 0 {
                        children.push(pid);
                    }
                    let bytes = pid.to_ne_bytes();
                    unsafe { libc::write(reply, bytes.as_ptr().cast(), 4) };
                }
                2 => {
                    let mut bytes = [0u8; 4];
                    if unsafe { libc::read(command, bytes.as_mut_ptr().cast(), 4) } == 4 {
                        let pid = i32::from_ne_bytes(bytes);
                        unsafe { libc::kill(pid, libc::SIGKILL) };
                        let mut status = 0;
                        unsafe { libc::waitpid(pid, &mut status, 0) };
                        children.retain(|child| *child != pid);
                    }
                    let ack = [0u8; 1];
                    unsafe { libc::write(reply, ack.as_ptr().cast(), 1) };
                }
                _ => {}
            }
        }
    }

    fn fork_sleep() -> i32 {
        let sleeper = unsafe { libc::fork() };
        if sleeper < 0 {
            return -1;
        }
        if sleeper == 0 {
            unsafe {
                let program = c"/bin/sleep";
                let arg0 = c"sleep";
                let arg1 = c"300";
                let args = [arg0.as_ptr(), arg1.as_ptr(), std::ptr::null()];
                libc::execv(program.as_ptr(), args.as_ptr());
                libc::_exit(127);
            }
        }
        sleeper
    }

    impl Guardian {
        fn spawn_shell(&self) -> Option<i32> {
            let command = self.command.as_raw_fd();
            let reply = self.reply.as_raw_fd();
            let byte = [1u8];
            if unsafe { libc::write(command, byte.as_ptr().cast(), 1) } != 1 {
                return None;
            }
            let mut bytes = [0u8; 4];
            if unsafe { libc::read(reply, bytes.as_mut_ptr().cast(), 4) } != 4 {
                return None;
            }
            let pid = i32::from_ne_bytes(bytes);
            (pid > 0).then_some(pid)
        }

        fn kill_shell(&self, pid: i32) {
            let command = self.command.as_raw_fd();
            let reply = self.reply.as_raw_fd();
            let mut bytes = [2u8; 5];
            bytes[1..].copy_from_slice(&pid.to_ne_bytes());
            unsafe { libc::write(command, bytes.as_ptr().cast(), 5) };
            let mut ack = [0u8; 1];
            unsafe { libc::read(reply, ack.as_mut_ptr().cast(), 1) };
        }
    }

    fn reap(guardian: &Guardian, shells: &Mutex<HashMap<String, Shell>>, id: &str) {
        let pid = shells
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(id)
            .map(|shell| shell.pid);
        if let Some(pid) = pid {
            guardian.kill_shell(pid);
        }
    }
}

#[cfg(unix)]
fn main() {
    unix_stub::main();
}
