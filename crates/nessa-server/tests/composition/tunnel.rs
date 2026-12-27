use super::*;
use shepherd::KeptSpec;
use std::time::Duration;

struct EndsGroup(Option<u32>);
impl EndsGroup {
    fn ended(mut self) {
        self.0 = None;
    }
}
impl Drop for EndsGroup {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            // SAFETY: kill takes plain integers; the group is the test's
            unsafe {
                libc::kill(-(pid as libc::pid_t), libc::SIGKILL);
            }
        }
    }
}

fn alive(pid: u32) -> bool {
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

#[tokio::test]
async fn an_ingress_that_cannot_be_bound_ends_the_kept_program() {
    let namespace = tempfile::tempdir().unwrap();
    let files = TunnelFiles::new(namespace.path());
    std::fs::create_dir_all(files.directory()).unwrap();
    let spec = KeptSpec::new(
        service_name(),
        shepherd::ProcessSpec::new("/bin/sleep").arg("60"),
    )
    .log(files.directory().join("cloudflared.log"));
    let process = kept(&files).unwrap().start(spec).await.unwrap();
    let pid = process.os_pid();
    let ends = EndsGroup(Some(pid));
    process.release();
    assert!(alive(pid));
    std::fs::write(files.directory().join(UNKEPT_RECORD), b"{}").unwrap();

    let prepared = prepare(
        namespace.path(),
        &TunnelConfig {
            ingress: "127.0.0.1:47651".parse().unwrap(),
            mode: TunnelMode::Quick,
            hostname: None,
        },
    );
    let status = prepared.view().status;
    let settings = prepared.running();
    assert!(settings.borrow().is_some());
    prepared.ingress_failed().await.unwrap();

    tokio::time::timeout(Duration::from_secs(15), async {
        while alive(pid) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the kept program is ended");
    ends.ended();
    assert!(kept(&files).unwrap().list().await.unwrap().is_empty());
    assert!(!files.directory().join(UNKEPT_RECORD).exists());
    assert!(
        settings.borrow().is_none(),
        "nothing runs for Settings to hold"
    );
    assert_eq!(
        *status.borrow(),
        TunnelStatus::Failed(TunnelFailure::Unavailable("ingress"))
    );
}

#[test]
fn shepherd_statuses_read_as_the_tunnels() {
    use shepherd::ServiceFailureKind as Kind;
    let address =
        nessa_protocol::tunnel::TunnelAddress::try_from("https://a.trycloudflare.com".to_owned())
            .unwrap();
    let backoff = |kind: Kind, refused: Option<TunnelFailure>| {
        tunnel_status(
            &ServiceStatus::Backoff {
                failures: 1,
                delay: Duration::from_secs(1),
                kind,
                reason: "launch: not_ready".into(),
            },
            refused,
        )
    };
    let failed = |failure| Some(TunnelStatus::Failed(failure));
    assert_eq!(
        tunnel_status(&ServiceStatus::Starting { attempt: 1 }, None),
        Some(TunnelStatus::Starting)
    );
    assert_eq!(
        tunnel_status(&ServiceStatus::Starting { attempt: 2 }, None),
        None
    );
    assert_eq!(
        tunnel_status(
            &ServiceStatus::Ready {
                value: address.clone(),
                os_pid: 7,
                adopted: true,
            },
            None
        ),
        Some(TunnelStatus::Ready(address))
    );
    for word in ["unsupported", "download", "unverified", "storage", "token"] {
        let refused = TunnelFailure::Unavailable(word);
        assert_eq!(backoff(Kind::Launch, Some(refused)), failed(refused));
    }
    let refused = Some(TunnelFailure::Unavailable("download"));
    assert_eq!(backoff(Kind::Launch, None), failed(TunnelFailure::Start));
    for kind in [Kind::Start, Kind::ExitedBeforeReady, Kind::Exited] {
        assert_eq!(
            backoff(kind, refused),
            failed(TunnelFailure::Start),
            "{kind:?}"
        );
    }
    for kind in [Kind::NotReadyInTime, Kind::ReadyCheck] {
        assert_eq!(
            backoff(kind, refused),
            failed(TunnelFailure::NotReady),
            "{kind:?}"
        );
    }
    assert_eq!(
        tunnel_status(
            &ServiceStatus::Failed {
                kind: Kind::Launch,
                reason: "launch: download".into()
            },
            refused
        ),
        failed(TunnelFailure::Unavailable("download"))
    );
    assert_eq!(tunnel_status(&ServiceStatus::Stopping, None), None);
    assert_eq!(
        tunnel_status(&ServiceStatus::Released { os_pid: 7 }, None),
        None
    );
}

#[tokio::test]
async fn releasing_with_nothing_kept_creates_nothing() {
    let namespace = tempfile::tempdir().unwrap();
    release_kept(namespace.path()).await.unwrap();
    assert!(!TunnelFiles::new(namespace.path()).directory().exists());
}
