use super::*;
use nessa_login_shell::SearchPath;
use nessa_types::agents::AgentId;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

type Answer = Result<ShellReport, ShellError>;

struct Answers {
    incoming: mpsc::Receiver<Answer>,
    kept: Option<Answer>,
}

struct Scripted {
    running: AtomicUsize,
    most: AtomicUsize,
    calls: AtomicUsize,
    answers: Mutex<Answers>,
}

impl Scripted {
    fn new() -> (Arc<Self>, mpsc::Sender<Answer>) {
        let (send, receive) = mpsc::channel();
        (
            Arc::new(Self {
                running: AtomicUsize::new(0),
                most: AtomicUsize::new(0),
                calls: AtomicUsize::new(0),
                answers: Mutex::new(Answers {
                    incoming: receive,
                    kept: None,
                }),
            }),
            send,
        )
    }
}

impl LoginShell for Scripted {
    fn capture(
        &self,
        _: &CaptureRequest,
        cancel: &CaptureCancel,
    ) -> Result<ShellReport, ShellError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let now = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        let mut answers = self.answers.lock().unwrap();
        let answer = loop {
            if cancel.is_cancelled() {
                break Err(ShellError::Cancelled);
            }
            if let Some(answer) = answers.kept.take() {
                break answer;
            }
            match answers.incoming.recv_timeout(Duration::from_millis(5)) {
                Ok(answer) if cancel.is_cancelled() => answers.kept = Some(answer),
                Ok(answer) => break answer,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break Err(ShellError::Failed),
            }
        };
        self.running.fetch_sub(1, Ordering::SeqCst);
        answer
    }
}

fn report(path: &str) -> ShellReport {
    ShellReport {
        path: SearchPath::parse(path).unwrap(),
        values: [
            ("AWS_PROFILE".to_owned(), "work".to_owned()),
            (
                "AWS_CONFIG_FILE".to_owned(),
                "/home/me/.aws/config".to_owned(),
            ),
            ("NOT_REQUESTED".to_owned(), "x".to_owned()),
        ]
        .into(),
        credential_names: ["AWS_SECRET_ACCESS_KEY".to_owned(), "AWS_PROFILE".to_owned()].into(),
    }
}

fn request() -> CaptureRequest {
    CaptureRequest::for_agents([AgentId::CLAUDE])
}

fn wait_for(environment: &ShellEnvironment) -> Capture {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            nessa_timer::clock::timeout(Duration::from_secs(10), settled(environment))
                .await
                .expect("the capture settles")
        })
}

#[test]
fn a_capture_starts_in_flight_and_lands_ready() {
    let (shell, answers) = Scripted::new();
    let environment = ShellEnvironment::start(shell, request(), vec![]);
    assert_eq!(
        environment.current(),
        Capture {
            generation: CaptureGeneration::FIRST,
            state: CaptureState::InFlight,
        }
    );
    answers.send(Ok(report("/opt/bin:/usr/bin"))).unwrap();
    let capture = wait_for(&environment);
    assert_eq!(capture.generation, CaptureGeneration::FIRST);
    let CaptureState::Ready(captured) = capture.state else {
        panic!("{capture:?}");
    };
    assert_eq!(
        captured.search_path(),
        [PathBuf::from("/opt/bin"), PathBuf::from("/usr/bin")]
    );
    assert_eq!(
        captured.selectors(),
        &BTreeMap::from([("AWS_PROFILE".to_owned(), "work".to_owned())])
    );
    assert_eq!(
        captured.plumbing(),
        &BTreeMap::from([(
            "AWS_CONFIG_FILE".to_owned(),
            "/home/me/.aws/config".to_owned()
        )])
    );
    assert_eq!(captured.credential_names(), ["AWS_SECRET_ACCESS_KEY"]);
    let printed = format!("{captured:?}");
    assert!(!printed.contains("work") && !printed.contains("/home/me"));
}

#[test]
fn a_failed_capture_says_how() {
    for (error, failure) in [
        (ShellError::TimedOut, CaptureFailure::TimedOut),
        (ShellError::TooMuchOutput, CaptureFailure::TooMuchOutput),
        (ShellError::Failed, CaptureFailure::ShellFailed),
    ] {
        let (shell, answers) = Scripted::new();
        let environment = ShellEnvironment::start(shell, request(), vec![]);
        answers.send(Err(error)).unwrap();
        assert_eq!(wait_for(&environment).state, CaptureState::Failed(failure));
    }
}

#[test]
fn the_staged_runtime_is_taken_off_the_captured_path() {
    let (shell, answers) = Scripted::new();
    let environment = ShellEnvironment::start(
        shell,
        request(),
        vec![PathBuf::from("/Applications/Nessa.app/runtime")],
    );
    answers
        .send(Ok(report("/Applications/Nessa.app/runtime/:/usr/bin")))
        .unwrap();
    let CaptureState::Ready(captured) = wait_for(&environment).state else {
        panic!("not ready");
    };
    assert_eq!(captured.search_path(), [Path::new("/usr/bin")]);
}

#[test]
fn spec_hostrt_014_recapture_supersedes_and_drops_the_old_answer() {
    let (shell, answers) = Scripted::new();
    let environment = ShellEnvironment::start(shell.clone(), request(), vec![]);
    while shell.calls.load(Ordering::SeqCst) == 0 {
        nessa_timer::clock::os::sleep(Duration::from_millis(1));
    }
    let mut changes = environment.changes();
    let second = environment.recapture();
    assert_eq!(second, CaptureGeneration::FIRST.next());
    assert!(changes.has_changed().unwrap());
    assert_eq!(*changes.borrow_and_update(), second);
    assert_eq!(environment.current().state, CaptureState::InFlight);
    while shell.calls.load(Ordering::SeqCst) < 2 {
        nessa_timer::clock::os::sleep(Duration::from_millis(1));
    }
    answers.send(Ok(report("/second/bin"))).unwrap();
    let capture = wait_for(&environment);
    assert_eq!(capture.generation, second);
    let CaptureState::Ready(captured) = capture.state else {
        panic!("{capture:?}");
    };
    assert_eq!(captured.search_path(), [Path::new("/second/bin")]);
    assert_eq!(
        shell.most.load(Ordering::SeqCst),
        1,
        "two shells ran at once"
    );
}

#[test]
fn spec_hostrt_014_rapid_rechecks_run_one_shell_at_a_time() {
    let (shell, answers) = Scripted::new();
    let environment = ShellEnvironment::start(shell.clone(), request(), vec![]);
    while shell.calls.load(Ordering::SeqCst) == 0 {
        nessa_timer::clock::os::sleep(Duration::from_millis(1));
    }
    let mut last = CaptureGeneration::FIRST;
    for _ in 0..5 {
        last = environment.recapture();
    }
    answers.send(Ok(report("/last/bin"))).unwrap();
    let capture = wait_for(&environment);
    assert_eq!(capture.generation, last);
    assert!(matches!(capture.state, CaptureState::Ready(_)));
    assert_eq!(shell.most.load(Ordering::SeqCst), 1);
}

#[test]
fn the_request_keeps_the_most_guarded_role_for_a_shared_name() {
    let request = CaptureRequest::for_agents(nessa_types::agents::vendors::ids());
    let valued: BTreeSet<&str> = request.valued().collect();
    let credentials: BTreeSet<&str> = request.credentials().collect();
    assert!(valued.is_disjoint(&credentials));
    for agent in nessa_types::agents::vendors::ids() {
        for variable in nessa_types::agents::vendors::compiled(agent)
            .expect("compiled")
            .launch
            .shell_environment
        {
            if variable.role == nessa_types::agents::launch::ShellVariableRole::Credential {
                assert!(credentials.contains(variable.name), "{}", variable.name);
            }
        }
        for name in nessa_types::agents::vendors::compiled(agent)
            .expect("compiled")
            .launch
            .login_variables
        {
            assert!(credentials.contains(name), "{name} signs an agent in");
        }
    }
}

struct Panicking;

impl LoginShell for Panicking {
    fn capture(&self, _: &CaptureRequest, _: &CaptureCancel) -> Result<ShellReport, ShellError> {
        panic!("the shell adapter broke")
    }
}

#[test]
fn a_capture_whose_worker_panics_ends_failed_not_in_flight() {
    let environment = ShellEnvironment::start(Arc::new(Panicking), request(), vec![]);
    assert_eq!(
        wait_for(&environment).state,
        CaptureState::Failed(CaptureFailure::ShellFailed)
    );
}
