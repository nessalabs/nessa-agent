use tauri::AppHandle;

use super::BrowserCommands;

#[cfg(not(unix))]
pub(super) fn serve(_app: AppHandle, _commands: BrowserCommands) {}

#[cfg(unix)]
pub(super) fn serve(app: AppHandle, commands: BrowserCommands) {
    unix::serve(app, commands);
}

#[cfg(unix)]
mod unix {
    use std::fs::{self, OpenOptions};
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;
    use std::time::Duration;

    use nessa_browser_contracts::{accept_hello, hello_ok};
    use tauri::AppHandle;

    use super::super::BrowserCommands;

    const WAIT: Duration = Duration::from_secs(3);

    fn current_uid() -> u32 {
        unsafe { libc::geteuid() }
    }

    fn peer_uid(stream: &UnixStream) -> Option<u32> {
        use std::os::unix::io::AsRawFd;
        #[cfg(target_os = "linux")]
        {
            let mut cred = libc::ucred {
                pid: 0,
                uid: 0,
                gid: 0,
            };
            let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
            let rc = unsafe {
                libc::getsockopt(
                    stream.as_raw_fd(),
                    libc::SOL_SOCKET,
                    libc::SO_PEERCRED,
                    &mut cred as *mut libc::ucred as *mut libc::c_void,
                    &mut len,
                )
            };
            if rc == 0 {
                Some(cred.uid)
            } else {
                None
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let mut uid: libc::uid_t = 0;
            let mut gid: libc::gid_t = 0;
            let rc = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
            if rc == 0 {
                Some(uid)
            } else {
                None
            }
        }
    }

    pub(super) fn serve(app: AppHandle, commands: BrowserCommands) {
        let uid = current_uid();
        let directory = nessa_browser_contracts::bridge_directory(uid);
        if install(&directory).is_err() {
            tracing::warn!(target: "nessa.browser", "browser bridge directory was not created");
            return;
        }
        let token_path = nessa_browser_contracts::bridge_token(uid);
        let socket_path = nessa_browser_contracts::bridge_socket(uid);
        let token = match mint(&token_path) {
            Ok(token) => token,
            Err(error) => {
                tracing::warn!(target: "nessa.browser", %error, "browser bridge token was not written");
                return;
            }
        };
        if socket_path.exists() {
            let _ = fs::remove_file(&socket_path);
        }
        let listener = match UnixListener::bind(&socket_path) {
            Ok(listener) => listener,
            Err(error) => {
                tracing::warn!(target: "nessa.browser", %error, "browser bridge did not listen");
                return;
            }
        };
        if let Ok(metadata) = fs::metadata(&socket_path) {
            let mut permissions = metadata.permissions();
            permissions.set_mode(0o600);
            let _ = fs::set_permissions(&socket_path, permissions);
        }
        std::thread::Builder::new()
            .name("browser-bridge".to_owned())
            .spawn(move || accept_loop(listener, token, app, commands))
            .ok();
    }

    fn install(directory: &Path) -> std::io::Result<()> {
        fs::create_dir_all(directory)?;
        let mut permissions = fs::metadata(directory)?.permissions();
        permissions.set_mode(0o700);
        fs::set_permissions(directory, permissions)
    }

    fn mint(path: &Path) -> std::io::Result<String> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(std::io::Error::other)?;
        let token: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(token.as_bytes())?;
        file.write_all(b"\n")?;
        Ok(token)
    }

    fn accept_loop(
        listener: UnixListener,
        token: String,
        app: AppHandle,
        commands: BrowserCommands,
    ) {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                continue;
            };
            let Some(peer) = peer_uid(&stream) else {
                continue;
            };
            if peer != current_uid() {
                continue;
            }
            let token = token.clone();
            let app = app.clone();
            let commands = commands.clone();
            std::thread::spawn(move || session(stream, &token, app, commands));
        }
    }

    fn session(stream: UnixStream, token: &str, app: AppHandle, commands: BrowserCommands) {
        let _ = stream.set_read_timeout(Some(WAIT));
        let _ = stream.set_write_timeout(Some(WAIT));
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() {
            return;
        }
        let Ok(presented) = accept_hello(line.trim()) else {
            return;
        };
        if !same_token(&presented, token) {
            return;
        }
        let stream = reader.into_inner();
        if write_line(&stream, &hello_ok()).is_err() {
            return;
        }
        let mut reader = BufReader::new(stream);
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            let request = line.trim().to_owned();
            if request.is_empty() {
                continue;
            }
            let response = commands.ask(&request, app.clone());
            let stream = reader.get_mut();
            match response {
                Some(response) => {
                    if write_line(stream, &response).is_err() {
                        commands.cancel(&request);
                        return;
                    }
                    commands.ack(&request);
                }
                None => commands.cancel(&request),
            }
        }
    }

    fn write_line(mut stream: &UnixStream, line: &str) -> std::io::Result<()> {
        stream.write_all(line.as_bytes())?;
        stream.write_all(b"\n")?;
        stream.flush()
    }

    fn same_token(left: &str, right: &str) -> bool {
        if left.len() != right.len() {
            return false;
        }
        let mut diff = 0u8;
        for (a, b) in left.bytes().zip(right.bytes()) {
            diff |= a ^ b;
        }
        diff == 0
    }
}
