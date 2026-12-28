use super::*;
use nessa_github::application::GithubApp;
use nessa_github_https::GithubHttps;
use tokio::io::AsyncReadExt;

#[tokio::test]
async fn cancelled_http_read_and_queued_read_release_disconnect() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let app = GithubApp::parse(
        &serde_json::to_vec(&serde_json::json!({
            "clientId":"Iv1.disposable", "slug":"disposable", "webUrl":base, "apiUrl":base,
        }))
        .unwrap(),
    )
    .unwrap();
    let fixture = Fixture::new();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("ghu_synthetic_http"),
        refresh_token: None,
    });
    let connections = Arc::new(
        GithubConnections::load(
            Arc::new(GithubHttps::new(app).unwrap()),
            fixture.store.clone(),
            fixture.store.clone(),
            fixture.audit.clone(),
            fixture.timer.clone(),
            Arc::new(RunTasks),
        )
        .await,
    );
    let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let (stop, signal) = tokio::sync::watch::channel(false);
    let first = {
        let connections = connections.clone();
        let repository = repository.clone();
        tokio::spawn(async move {
            connections
                .read_repository(&repository, GithubReadKind::Repository, signal)
                .await
        })
    };
    let (mut socket, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept())
        .await
        .unwrap()
        .unwrap();
    let mut request = Vec::new();
    while !request.ends_with(b"\r\n\r\n") {
        request.push(
            tokio::time::timeout(Duration::from_secs(5), socket.read_u8())
                .await
                .unwrap()
                .unwrap(),
        );
        assert!(request.len() < 8192);
    }
    let request = String::from_utf8(request).unwrap();
    assert!(request.starts_with("GET /repos/nessalabs/nessa-agent HTTP/1.1\r\n"));
    assert!(request
        .to_ascii_lowercase()
        .contains("authorization: bearer ghu_synthetic_http\r\n"));
    let disconnect = connections.disconnect(caller("http-test"));
    tokio::pin!(disconnect);
    assert!(futures_util::poll!(&mut disconnect).is_pending());
    let (queued_stop, signal) = tokio::sync::watch::channel(false);
    let queued = connections.read_repository(&repository, GithubReadKind::Issue(1), signal);
    tokio::pin!(queued);
    assert!(futures_util::poll!(&mut queued).is_pending());
    queued_stop.send_replace(true);
    assert_eq!(
        futures_util::poll!(&mut queued),
        std::task::Poll::Ready(Err(GithubReadError::Cancelled))
    );
    stop.send_replace(true);
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(5), first)
            .await
            .unwrap()
            .unwrap(),
        Err(GithubReadError::Cancelled)
    );
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(5), disconnect)
            .await
            .unwrap(),
        Ok(signed_out(None))
    );
    assert!(fixture.store.held.lock().unwrap().is_none());
    let mut byte = [0];
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(5), socket.read(&mut byte))
            .await
            .unwrap()
            .unwrap(),
        0
    );
    assert!(futures_util::poll!(Box::pin(listener.accept())).is_pending());
}

#[tokio::test]
async fn spec_workarea_048_a_merge_is_put_to_github_with_the_head_and_the_method() {
    use nessa_github::domain::{CommitSha, MergeMethod, PullMerge};
    use nessa_github_access::{GithubChangeError, GithubNotChanged};
    use tokio::io::AsyncWriteExt;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/", listener.local_addr().unwrap());
    let app = GithubApp::parse(
        &serde_json::to_vec(&serde_json::json!({
            "clientId":"Iv1.disposable", "slug":"disposable", "webUrl":base, "apiUrl":base,
        }))
        .unwrap(),
    )
    .unwrap();
    let fixture = Fixture::new();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("ghu_synthetic_http"),
        refresh_token: None,
    });
    let connections = GithubConnections::load(
        Arc::new(GithubHttps::new(app).unwrap()),
        fixture.store.clone(),
        fixture.store.clone(),
        fixture.audit.clone(),
        fixture.timer.clone(),
        Arc::new(RunTasks),
    )
    .await;
    let head = "0123456789abcdef0123456789abcdef01234567";
    let answers = tokio::spawn(async move {
        let mut asked = Vec::new();
        for (status, body) in [
            (
                "409 Conflict",
                serde_json::json!({"message": "Head branch was modified."}),
            ),
            (
                "200 OK",
                serde_json::json!({"head": {"sha": "f".repeat(40)}, "merged": false}),
            ),
        ] {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            let headers = String::from_utf8(request).unwrap();
            let length = headers
                .lines()
                .filter_map(|line| line.split_once(": "))
                .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                .map_or(0, |(_, length)| length.parse().unwrap());
            let mut sent = vec![0; length];
            socket.read_exact(&mut sent).await.unwrap();
            asked.push((
                headers.lines().next().unwrap().to_owned(),
                String::from_utf8(sent).unwrap(),
            ));
            let body = body.to_string();
            let answer = format!(
                "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(answer.as_bytes()).await.unwrap();
        }
        asked
    });
    let merged = connections
        .merge_pull(
            caller("phone"),
            "tap".into(),
            GithubRepository::new("nessalabs", "nessa-agent").unwrap(),
            PullMerge {
                number: 8,
                head: CommitSha::parse(head).unwrap(),
                method: MergeMethod::Rebase,
            },
        )
        .await;
    assert_eq!(
        merged,
        Err(GithubChangeError::NotChanged(GithubNotChanged::HeadMoved))
    );
    let asked = tokio::time::timeout(Duration::from_secs(5), answers)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        asked[0].0,
        "PUT /repos/nessalabs/nessa-agent/pulls/8/merge HTTP/1.1"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&asked[0].1).unwrap(),
        serde_json::json!({"sha": head, "merge_method": "rebase"})
    );
    assert_eq!(
        asked[1].0,
        "GET /repos/nessalabs/nessa-agent/pulls/8 HTTP/1.1"
    );
}
