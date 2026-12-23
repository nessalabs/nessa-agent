use nessa_agent_ports::agent_execution::mcp_servers::MCP_SESSION_VARIABLE;
use nessa_conversation::mcp_servers::infrastructure::{relay, Relay, RelayFailure};
use nessa_timer::clock;
use std::{io, sync::Arc, time::Duration};

#[derive(Debug)]
pub struct BoundRelay {
    listener: tokio::net::UnixListener,
    _lock: std::fs::File,
}

pub fn lock_path(socket: &std::path::Path) -> std::path::PathBuf {
    let mut name = socket.as_os_str().to_owned();
    name.push(".lock");
    name.into()
}

pub async fn bind(socket: &std::path::Path) -> io::Result<BoundRelay> {
    use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
    use std::os::unix::io::AsRawFd;
    let directory = socket
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "socket has no directory"))?;
    nessa_local_storage::create_directory(directory)?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(lock_path(socket))?;
    // SAFETY: flock has no memory preconditions; the descriptor is open.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            "another gateway holds this relay socket",
        ));
    }
    match std::fs::symlink_metadata(socket) {
        Ok(found) if found.file_type().is_socket() => std::fs::remove_file(socket)?,
        Ok(_) => return Err(io::Error::new(io::ErrorKind::AlreadyExists, "not a socket")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    Ok(BoundRelay {
        listener: tokio::net::UnixListener::bind(socket)?,
        _lock: lock,
    })
}

pub async fn listen(stand_ins: Arc<Relay>, relay: BoundRelay) {
    loop {
        match relay.listener.accept().await {
            Ok((connection, _)) => {
                let relay = stand_ins.clone();
                tokio::spawn(async move { relay.serve(connection).await });
            }
            Err(error) => {
                tracing::warn!(%error, "MCP relay socket could not accept a stand-in");
                clock::sleep(Duration::from_millis(100)).await;
            }
        }
    }
}

pub async fn run(
    socket: &std::path::Path,
    server: &str,
    configuration: &str,
) -> Result<(), RelayFailure> {
    let connection = tokio::net::UnixStream::connect(socket)
        .await
        .map_err(|_| RelayFailure::Unreachable)?;
    let session = std::env::var(MCP_SESSION_VARIABLE).unwrap_or_default();
    relay(
        connection,
        server,
        configuration,
        &session,
        tokio::io::stdin(),
        tokio::io::stdout(),
    )
    .await
}

#[cfg(test)]
#[path = "../../tests/mcp_servers/relay_socket.rs"]
mod tests;
