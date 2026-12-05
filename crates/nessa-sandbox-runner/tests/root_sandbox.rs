use std::{net::Ipv4Addr, time::Duration};

use futures_util::{SinkExt, StreamExt};
use nessa_protocol::{
    lease::CommandEnd,
    sandbox_runner::{
        Adopt, BootstrapClaims, EgressHost, EgressPolicy, LeaderFrame, RunnerFrame, RunnerToken,
        RunnerTokenKind, Secret, StartTask, TaskEnded, WorkloadCertificatePem,
    },
};
use nessa_sandbox_runner::{
    composition::{serve, BOOTSTRAP_TOKEN, RUNNER_EGRESS, RUNNER_URL},
    domain::paths::RunnerPaths,
    infrastructure::processes::{cgroup_base, Isolation},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use tokio_tungstenite::{accept_async, tungstenite::Message, WebSocketStream};

const ALLOWED: Ipv4Addr = Ipv4Addr::new(10, 99, 0, 1);
const STORE: &str = "inc-1";

fn interface_request(name: &str) -> libc::ifreq {
    let mut request: libc::ifreq = unsafe { std::mem::zeroed() };
    for (slot, byte) in request.ifr_name.iter_mut().zip(name.bytes()) {
        *slot = byte as libc::c_char;
    }
    request
}

fn network_namespace() -> Result<(), String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("needs root".to_owned());
    }
    if unsafe { libc::unshare(libc::CLONE_NEWNET) } != 0 {
        return Err(format!("unshare: {}", std::io::Error::last_os_error()));
    }
    let socket = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0) };
    let mut up = interface_request("lo");
    unsafe {
        libc::ioctl(socket, libc::SIOCGIFFLAGS, &mut up);
        up.ifr_ifru.ifru_flags |= libc::IFF_UP as libc::c_short;
        if libc::ioctl(socket, libc::SIOCSIFFLAGS, &up) != 0 {
            return Err(format!("lo up: {}", std::io::Error::last_os_error()));
        }
    }
    let mut alias = interface_request("lo:1");
    let address = libc::sockaddr_in {
        sin_family: libc::AF_INET as libc::sa_family_t,
        sin_port: 0,
        sin_addr: libc::in_addr {
            s_addr: u32::from(ALLOWED).to_be(),
        },
        sin_zero: [0; 8],
    };
    unsafe {
        std::ptr::write(
            &mut alias.ifr_ifru as *mut _ as *mut libc::sockaddr_in,
            address,
        );
        if libc::ioctl(socket, libc::SIOCSIFADDR, &alias) != 0 {
            return Err(format!("address: {}", std::io::Error::last_os_error()));
        }
        libc::close(socket);
    }
    Ok(())
}

fn bootstrap() -> String {
    let claims = BootstrapClaims {
        deployment: "dep".to_owned(),
        cell: "cell".to_owned(),
        sandbox: "sbx-conv".to_owned(),
        store_incarnation: STORE.to_owned(),
        generation: 1,
        exp: u64::MAX,
    };
    RunnerToken {
        kind: RunnerTokenKind::Bootstrap,
        claims: serde_json::to_vec(&claims).unwrap(),
        signature: vec![0; 64],
    }
    .encode()
}

fn adopt() -> LeaderFrame {
    LeaderFrame::Adopt(Adopt {
        epoch: 1,
        store_incarnation: STORE.to_owned(),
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
            revision: 7,
            hosts: vec![EgressHost {
                host: ALLOWED.to_string(),
                port: 8080,
            }],
            git_hosts: Vec::new(),
        },
        idle_report_ms: 0,
    })
}

type Socket = WebSocketStream<tokio::net::TcpStream>;

async fn next(socket: &mut Socket) -> RunnerFrame {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(30), socket.next())
            .await
            .expect("a frame in time")
            .expect("open")
            .expect("frame");
        if let Message::Binary(bytes) = message {
            return RunnerFrame::decode(&bytes).expect("a runner frame");
        }
    }
}

async fn send(socket: &mut Socket, frame: LeaderFrame) {
    socket
        .send(Message::Binary(frame.encode().unwrap().into()))
        .await
        .unwrap();
}

fn web_server(listener: TcpListener) {
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut head = vec![0u8; 4096];
                let _ = stream.read(&mut head).await;
                let _ = stream
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\nConnection: close\r\n\r\nreached",
                    )
                    .await;
            });
        }
    });
}

struct Leader {
    socket: Socket,
    frames: Vec<RunnerFrame>,
}

impl Leader {
    async fn task(&mut self, run: &str, script: &str) -> TaskEnded {
        self.task_within(run, script, 20_000).await
    }

    async fn task_within(&mut self, run: &str, script: &str, timeout_ms: u64) -> TaskEnded {
        send(
            &mut self.socket,
            LeaderFrame::StartTask(StartTask {
                run: run.to_owned(),
                cmd_epoch: 1,
                argv: vec!["sh".into(), "-c".into(), script.into()],
                cwd: "/workspace".to_owned(),
                timeout_ms,
            }),
        )
        .await;
        loop {
            match next(&mut self.socket).await {
                RunnerFrame::TaskEnded(ended) if ended.run == run => return ended,
                frame => self.frames.push(frame),
            }
        }
    }
}

fn text(data: &nessa_protocol::lease::Data) -> String {
    String::from_utf8_lossy(&data.0).trim().to_owned()
}

async fn case_8() {
    web_server(TcpListener::bind((ALLOWED, 8080)).await.unwrap());
    web_server(TcpListener::bind((ALLOWED, 8081)).await.unwrap());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let root = tempfile::tempdir().unwrap();
    std::fs::set_permissions(
        root.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let token = bootstrap();
    let paths = RunnerPaths::under(root.path());
    let runner = tokio::spawn(async move {
        serve(
            paths,
            Isolation::Users {
                cgroups: cgroup_base(),
            },
            move |name| match name {
                RUNNER_URL => Some(url.clone()),
                BOOTSTRAP_TOKEN => Some(token.clone()),
                RUNNER_EGRESS => Some("[]".to_owned()),
                _ => None,
            },
        )
        .await
    });
    let (stream, _) = listener.accept().await.unwrap();
    let mut socket = accept_async(stream).await.unwrap();
    assert!(matches!(next(&mut socket).await, RunnerFrame::Hello(_)));
    send(&mut socket, adopt()).await;
    let mut leader = Leader {
        socket,
        frames: Vec::new(),
    };

    let who = leader.task("who", "id -u").await;
    let uid: u32 = text(&who.stdout).parse().unwrap();
    assert!((20000..=20999).contains(&uid), "task uid {uid}");

    let made = leader
        .task("made", "git init -q repo && git -C repo status --short")
        .await;
    assert_eq!(
        made.end,
        CommandEnd::Exited { code: 0 },
        "stderr: {}",
        text(&made.stderr)
    );
    let other = leader.task("other", "git -C repo status --short").await;
    assert_eq!(
        other.end,
        CommandEnd::Exited { code: 0 },
        "a repository made by an earlier run's uid: {}",
        text(&other.stderr)
    );
    let root_repo = leader
        .task("root-repo", "git init -q . && git status --short")
        .await;
    assert_eq!(
        root_repo.end,
        CommandEnd::Exited { code: 0 },
        "the root-owned workspace: {}",
        text(&root_repo.stderr)
    );

    let through = leader
        .task("through", "curl -sS http://10.99.0.1:8080/")
        .await;
    assert_eq!(
        text(&through.stdout),
        "reached",
        "stderr: {}",
        text(&through.stderr)
    );

    let tunnel = leader
        .task("tunnel", "curl -sS --proxytunnel http://10.99.0.1:8080/")
        .await;
    assert_eq!(
        text(&tunnel.stdout),
        "reached",
        "stderr: {}",
        text(&tunnel.stderr)
    );

    let refused = leader
        .task("refused", "curl -sS -f http://10.99.0.1:8081/")
        .await;
    assert_ne!(refused.end, CommandEnd::Exited { code: 0 });
    assert_eq!(text(&refused.stdout), "");

    let direct = leader
        .task(
            "direct",
            "curl -sS -m 5 --noproxy '*' http://10.99.0.1:8080/",
        )
        .await;
    assert_ne!(direct.end, CommandEnd::Exited { code: 0 });
    assert_eq!(text(&direct.stdout), "");

    let lite = leader
        .task(
            "lite",
            "python3 -c \"import socket; s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM, 136); s.sendto(b'x', ('10.99.0.1', 9))\"",
        )
        .await;
    assert_ne!(
        lite.end,
        CommandEnd::Exited { code: 0 },
        "a turn uid sent UDP-Lite past the firewall"
    );

    let runner_direct = tokio::process::Command::new("curl")
        .args(["-sS", "-m", "5", "--noproxy", "*", "http://10.99.0.1:8081/"])
        .output()
        .await
        .unwrap();
    assert!(
        runner_direct.stdout.is_empty(),
        "the runner uid reached a host outside its rules"
    );

    let started = std::time::Instant::now();
    let slow = leader.task_within("slow", "sleep 30 & sleep 30", 500).await;
    assert_eq!(slow.end, CommandEnd::TimedOut);
    assert!(
        slow.cleanup.confirmed,
        "a killed task's own zombie counted as a survivor"
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "cleanup waited for the kill deadline"
    );

    let reports: Vec<_> = leader
        .frames
        .iter()
        .filter_map(|frame| match frame {
            RunnerFrame::EgressConnection(report) => Some(report.clone()),
            _ => None,
        })
        .collect();
    assert!(reports.iter().any(|r| r.run == "through"
        && r.allowed
        && r.port == 8080
        && r.policy_revision == 7
        && r.bytes_down > 0));
    assert!(reports
        .iter()
        .any(|r| r.run == "tunnel" && r.allowed && r.bytes_down > 0));
    assert!(reports
        .iter()
        .any(|r| r.run == "refused" && !r.allowed && r.port == 8081));
    assert!(!reports.iter().any(|r| r.run == "direct"));
    runner.abort();
}

fn main() {
    if let Err(reason) = network_namespace() {
        assert!(
            std::env::var_os("NESSA_REQUIRE_ROOT_TESTS").is_none(),
            "NESSA_REQUIRE_ROOT_TESTS is set, and the root sandbox tests cannot run: {reason}"
        );
        println!("root sandbox tests skipped: {reason}");
        return;
    }
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(case_8());
    println!("root sandbox case 8: ok");
}
