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
