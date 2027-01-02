use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

use nessa_browser_contracts::{
    accept_hello, bridge_socket, bridge_token, hello_ok, BRIDGE_ANSWER_WAIT,
};
use tauri::AppHandle;

use super::BrowserCommands;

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

pub(super) fn serve(app: AppHandle, commands: BrowserCommands, namespace: &Path) {
    let token_path = bridge_token(namespace);
    let socket_path = bridge_socket(namespace, current_uid());
    for directory in [&token_path, &socket_path]
        .into_iter()
        .filter_map(|path| path.parent())
    {
        if let Err(error) = install(directory) {
            tracing::warn!(target: "nessa.browser", %error, "browser bridge directory was not created");
            return;
        }
    }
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
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    let found = fs::symlink_metadata(directory)?;
    if !found.is_dir() || found.uid() != current_uid() {
        return Err(std::io::Error::other(format!(
            "{} is not a directory this user owns",
            directory.display()
        )));
    }
    fs::set_permissions(directory, fs::Permissions::from_mode(0o700))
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

fn accept_loop(listener: UnixListener, token: String, app: AppHandle, commands: BrowserCommands) {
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
    let _ = stream.set_read_timeout(Some(BRIDGE_ANSWER_WAIT));
    let _ = stream.set_write_timeout(Some(BRIDGE_ANSWER_WAIT));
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
        let arrived = nessa_timer::clock::os::now();
        let request = line.trim().to_owned();
        if request.is_empty() {
            continue;
        }
        if !still_waited_for(&mut reader) {
            return;
        }
        let response = commands.ask(&request, arrived, app.clone());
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

fn still_waited_for(reader: &mut BufReader<UnixStream>) -> bool {
    if reader.get_ref().set_nonblocking(true).is_err() {
        return false;
    }
    let waited_for = match reader.fill_buf() {
        Ok(more) => !more.is_empty(),
        Err(error) => error.kind() == ErrorKind::WouldBlock,
    };
    waited_for && reader.get_ref().set_nonblocking(false).is_ok()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_browser_043_a_link_in_place_of_the_sockets_folder_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let (real, link) = (root.path().join("real"), root.path().join("link"));
        fs::create_dir(&real).unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(install(&link).is_err());
        assert_eq!(fs::metadata(&real).unwrap().mode() & 0o777, 0o755);
        install(&real).unwrap();
        assert_eq!(fs::metadata(&real).unwrap().mode() & 0o777, 0o700);
    }

    #[test]
    fn spec_browser_024_a_request_whose_sender_hung_up_is_not_started() {
        let (mut sender, desktop) = UnixStream::pair().unwrap();
        let mut reader = BufReader::new(desktop);
        let mut line = String::new();
        sender.write_all(b"first\n").unwrap();
        reader.read_line(&mut line).unwrap();
        assert!(still_waited_for(&mut reader));

        sender.write_all(b"second\n").unwrap();
        drop(sender);
        reader.read_line(&mut line).unwrap();
        assert_eq!(line, "first\nsecond\n");
        assert!(!still_waited_for(&mut reader));
    }
}
