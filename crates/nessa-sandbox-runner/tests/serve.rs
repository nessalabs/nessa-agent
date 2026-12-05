use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use nessa_protocol::sandbox_runner::{
    Adopt, BootstrapClaims, EgressPolicy, LeaderFrame, RunnerFrame, RunnerToken, RunnerTokenKind,
    Secret, StartTask, WorkloadCertificatePem,
};
use nessa_sandbox_runner::{
    composition::{serve, BOOTSTRAP_TOKEN, RESTORED, RESTORE_SHA256, RESTORE_URL, RUNNER_URL},
    domain::paths::RunnerPaths,
    infrastructure::{archive::write_archive, processes::Isolation},
};
use tokio::net::TcpListener;
use tokio_tungstenite::{accept_async, tungstenite::Message, WebSocketStream};

const STORE: &str = "inc-1";

fn bootstrap() -> String {
    let claims = BootstrapClaims {
        deployment: "dep".to_owned(),
        cell: "cell".to_owned(),
        sandbox: "sbx-conv".to_owned(),
        store_incarnation: STORE.to_owned(),
        generation: 3,
        exp: u64::MAX,
    };
    RunnerToken {
        kind: RunnerTokenKind::Bootstrap,
        claims: serde_json::to_vec(&claims).unwrap(),
        signature: vec![0; 64],
    }
    .encode()
}

fn adopt(epoch: u64, store: &str) -> LeaderFrame {
    LeaderFrame::Adopt(Adopt {
        epoch,
        store_incarnation: store.to_owned(),
        session: Secret("nss1.x.y".to_owned()),
        proxy: "https://egress.invalid".to_owned(),
        workload_certificate: WorkloadCertificatePem {
            cert_pem: String::new(),
            key_pem: Secret(String::new()),
            chain_pem: String::new(),
            subject: String::new(),
            expires_at_ms: 0,
        },
        egress_policy: EgressPolicy {
            revision: 1,
            hosts: Vec::new(),
            git_hosts: Vec::new(),
        },
        idle_report_ms: 0,
    })
}

type Socket = WebSocketStream<tokio::net::TcpStream>;

async fn next(socket: &mut Socket) -> RunnerFrame {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(20), socket.next())
            .await
            .expect("a frame in time")
            .expect("open")
            .expect("frame");
        match message {
            Message::Binary(bytes) => return RunnerFrame::decode(&bytes).expect("a runner frame"),
            Message::Text(text) => {
                return RunnerFrame::decode(text.as_bytes()).expect("a runner frame")
            }
            _ => {}
        }
    }
}

async fn next_matching(socket: &mut Socket, keep: impl Fn(&RunnerFrame) -> bool) -> RunnerFrame {
    loop {
        let frame = next(socket).await;
        if keep(&frame) {
            return frame;
        }
    }
}

async fn send(socket: &mut Socket, frame: LeaderFrame) {
    socket
        .send(Message::Binary(frame.encode().unwrap().into()))
        .await
        .unwrap();
}

type Running = tokio::task::JoinHandle<Result<i32, (i32, String)>>;

async fn start(root: &std::path::Path) -> (TcpListener, Running) {
    start_with(root, Vec::new()).await
}

async fn start_with(
    root: &std::path::Path,
    extra: Vec<(&'static str, String)>,
) -> (TcpListener, Running) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/v1/sandbox-runner", listener.local_addr().unwrap());
    let token = bootstrap();
    let paths = RunnerPaths::under(root);
    let runner = tokio::spawn(async move {
        serve(paths, Isolation::Shared, move |name| match name {
            RUNNER_URL => Some(url.clone()),
            BOOTSTRAP_TOKEN => Some(token.clone()),
            other => extra
                .iter()
                .find(|(key, _)| *key == other)
                .map(|(_, value)| value.clone()),
        })
        .await
    });
    (listener, runner)
}

#[tokio::test(flavor = "multi_thread")]
async fn hello_adopt_task_then_foreign_incarnation_exits() {
    let root = tempfile::tempdir().unwrap();
    let (listener, runner) = start(root.path()).await;
    let (stream, _) = listener.accept().await.unwrap();
    let mut socket = accept_async(stream).await.unwrap();

    let RunnerFrame::Hello(hello) = next(&mut socket).await else {
        panic!("hello first");
    };
    assert_eq!(hello.sandbox, "sbx-conv");
    assert_eq!(hello.store_incarnation, STORE);
    assert_eq!(hello.generation, 3);
    assert_eq!(hello.adopted, None);
    assert_eq!(
        hello.protocol,
        nessa_protocol::sandbox_runner::fingerprint()
    );
    assert_eq!(hello.credential.0, bootstrap());

    send(&mut socket, adopt(2, STORE)).await;
    let RunnerFrame::Adopted(adopted) =
        next_matching(&mut socket, |f| matches!(f, RunnerFrame::Adopted(_))).await
    else {
        unreachable!()
    };
    assert_eq!(adopted.epoch, 2);

    send(
        &mut socket,
        LeaderFrame::StartTask(StartTask {
            run: "task-1".to_owned(),
            cmd_epoch: 1,
            argv: vec!["sh".into(), "-c".into(), "echo stale".into()],
            cwd: "/workspace".to_owned(),
            timeout_ms: 10_000,
        }),
    )
    .await;
    send(
        &mut socket,
        LeaderFrame::StartTask(StartTask {
            run: "task-2".to_owned(),
            cmd_epoch: 2,
            argv: vec![
                "sh".into(),
                "-c".into(),
                "printf %s \"$HTTPS_PROXY\"; echo; pwd".into(),
            ],
            cwd: "/workspace".to_owned(),
            timeout_ms: 10_000,
        }),
    )
    .await;
    let RunnerFrame::TaskEnded(ended) = next_matching(
        &mut socket,
        |f| matches!(f, RunnerFrame::TaskEnded(t) if t.run == "task-2"),
    )
    .await
    else {
        unreachable!()
    };
    let stdout = String::from_utf8(ended.stdout.0.clone()).unwrap();
    let mut lines = stdout.lines();
    assert!(
        lines.next().unwrap().starts_with("http://127.0.0.1:"),
        "{stdout}"
    );
    assert_eq!(
        lines.next().unwrap(),
        root.path().join("workspace").display().to_string()
    );

    send(&mut socket, adopt(3, "inc-other")).await;
    let code = tokio::time::timeout(Duration::from_secs(20), runner)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(code, Ok(0));
}

async fn boot_to_hello(root: &std::path::Path, extra: Vec<(&'static str, String)>) -> Running {
    let (listener, runner) = start_with(root, extra).await;
    let (stream, _) = tokio::time::timeout(Duration::from_secs(20), listener.accept())
        .await
        .expect("the runner dials")
        .unwrap();
    let mut socket = accept_async(stream).await.unwrap();
    assert!(matches!(next(&mut socket).await, RunnerFrame::Hello(_)));
    runner
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_happens_once_per_root() {
    let source = tempfile::tempdir().unwrap();
    let source_paths = RunnerPaths::under(source.path());
    std::fs::create_dir_all(source_paths.workspace()).unwrap();
    std::fs::create_dir_all(source_paths.native_store()).unwrap();
    std::fs::write(source_paths.workspace().join("a.txt"), "one").unwrap();
    let archive = source.path().join("snapshot.tar.zst");
    let file = write_archive(&source_paths, &archive, 1 << 30).unwrap();
    let extra = vec![
        (RESTORE_URL, format!("file://{}", archive.display())),
        (RESTORE_SHA256, hex::encode(file.sha256)),
    ];

    let root = tempfile::tempdir().unwrap();
    let paths = RunnerPaths::under(root.path());
    boot_to_hello(root.path(), extra.clone()).await.abort();
    assert_eq!(
        std::fs::read_to_string(paths.workspace().join("a.txt")).unwrap(),
        "one"
    );
    assert_eq!(
        std::fs::read_to_string(paths.at(RESTORED)).unwrap(),
        hex::encode(file.sha256)
    );

    std::fs::write(paths.workspace().join("a.txt"), "newer work").unwrap();
    boot_to_hello(root.path(), extra.clone()).await.abort();
    assert_eq!(
        std::fs::read_to_string(paths.workspace().join("a.txt")).unwrap(),
        "newer work"
    );

    let mut wrong = extra;
    wrong[1].1 = "0".repeat(64);
    let (_, runner) = start_with(root.path(), wrong).await;
    let code = tokio::time::timeout(Duration::from_secs(20), runner)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(code.map_err(|(code, _)| code), Err(5));
}
