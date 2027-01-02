use super::bind;

#[tokio::test]
async fn a_relay_socket_a_gateway_holds_is_not_taken_over() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("relay").join("relay.sock");
    let serving = bind(&socket).await.unwrap();
    let refused = bind(&socket).await.unwrap_err();
    assert_eq!(refused.kind(), std::io::ErrorKind::AddrInUse);
    std::fs::remove_file(&socket).unwrap();
    assert_eq!(
        bind(&socket).await.unwrap_err().kind(),
        std::io::ErrorKind::AddrInUse
    );
    assert!(std::fs::symlink_metadata(&socket).is_err());
    drop(serving);
    let started = std::time::Instant::now();
    while let Err(error) = bind(&socket).await {
        assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse, "{error:?}");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "still refused: {error:?}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn the_relay_lock_is_the_sockets_name_private_and_never_followed() {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("relay").join("relay.sock");
    let bound = bind(&socket).await.unwrap();
    let lock = std::fs::symlink_metadata(socket.parent().unwrap().join("relay.sock.lock")).unwrap();
    assert!(lock.is_file());
    assert_eq!(lock.permissions().mode() & 0o777, 0o600);
    drop(bound);
    let other = directory.path().join("relay").join("other.sock");
    let target = directory.path().join("elsewhere");
    std::os::unix::fs::symlink(&target, socket.parent().unwrap().join("other.sock.lock")).unwrap();
    assert!(bind(&other).await.is_err());
    assert!(std::fs::symlink_metadata(&target).is_err());
    assert!(std::fs::symlink_metadata(&other).is_err());
}

#[tokio::test]
async fn a_socket_an_earlier_run_left_is_replaced() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("relay").join("relay.sock");
    nessa_local_storage::create_directory(socket.parent().unwrap()).unwrap();
    drop(std::os::unix::net::UnixListener::bind(&socket).unwrap());
    assert!(std::fs::symlink_metadata(&socket).is_ok());
    let bound = bind(&socket).await.unwrap();
    assert!(std::os::unix::net::UnixStream::connect(&socket).is_ok());
    drop(bound);
}

#[tokio::test]
async fn a_fifo_at_the_lock_path_is_refused_without_blocking() {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("relay").join("fifo.sock");
    nessa_local_storage::create_directory(socket.parent().unwrap()).unwrap();
    let lock = socket.parent().unwrap().join("fifo.sock.lock");
    let c_lock = CString::new(lock.as_os_str().as_bytes()).unwrap();
    // SAFETY: c_lock is a valid NUL-terminated path.
    assert_eq!(unsafe { libc::mkfifo(c_lock.as_ptr(), 0o600) }, 0);
    let result = tokio::time::timeout(std::time::Duration::from_secs(2), bind(&socket))
        .await
        .expect("bind must not block on a FIFO lock");
    assert!(result.is_err());
}

#[tokio::test]
async fn listen_until_drains_active_connections_on_shutdown() {
    use crate::mcp_servers::infrastructure::{ConversationGrants, OsTokens, Relay};
    use nessa_agent_ports::clock::RuntimeClock;
    use nessa_mcp_client::McpServers;
    use nessa_mcp_servers::domain::ConfigurationKey;
    use std::sync::Arc;
    use tokio::io::AsyncReadExt;

    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("relay").join("drain.sock");
    let bound = bind(&socket).await.unwrap();
    let mcp = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new())).unwrap();
    let relay = Arc::new(Relay::new(
        Arc::new(mcp),
        ConversationGrants::new(Arc::new(OsTokens)),
        ConfigurationKey::new([7; 32]),
    ));
    let (stop, stopping) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(super::listen_until(relay, bound, stopping));

    let mut client = tokio::net::UnixStream::connect(&socket).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    let _ = stop.send(());
    tokio::time::timeout(std::time::Duration::from_secs(2), task)
        .await
        .expect("listener must drain and exit on stop")
        .unwrap();

    let mut buf = [0u8; 16];
    let read = tokio::time::timeout(std::time::Duration::from_secs(2), client.read(&mut buf))
        .await
        .expect("aborted connection closes peer")
        .unwrap();
    assert_eq!(read, 0);
}
