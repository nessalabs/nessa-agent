//! What a command line this build cannot run ends as.
//!
//! Parsing is the one step every invocation passes through before anything is
//! dispatched, so its failure is the one any invocation can end in. These cover
//! which failure that is and what it says, which is what the desktop host reads
//! back as an exit code.
use super::*;

/// Words to arguments, since a command line is strings and nothing here is
/// testing how a `Vec` is built.
fn arguments(words: [&str; 3]) -> Vec<String> {
    words
        .iter()
        .filter(|word| !word.is_empty())
        .map(|word| (*word).to_string())
        .collect()
}

/// A mistyped command used to be reported as an authentication failure whatever
/// it was trying to do. A usage problem is its own fact and says only what was
/// wrong.
#[test]
fn a_command_line_this_binary_cannot_run_is_a_usage_failure_not_an_authentication_one() {
    for words in [
        ["auth", "token", "--cloud"],
        ["install-agent", "", ""],
        ["nonsense", "", ""],
    ] {
        let args = arguments(words);
        let error = parsed(&args).expect_err("the command line is not one nessa can run");
        assert!(matches!(error, RunError::Usage(_)), "{words:?}: {error:?}");
        let reported = error.to_string();
        assert!(
            !reported.contains("authentication setup failed"),
            "{words:?}: {reported}"
        );
        // Nothing was dispatched, so the message is the parser's own, carried
        // out whole rather than summarized by the variant carrying it.
        assert_eq!(reported, parse(&args).expect_err("rejected"), "{words:?}");
    }

    // And the one that says what to do instead still says it.
    let error = parsed(&arguments(["auth", "token", "--cloud"])).unwrap_err();
    assert!(error.to_string().contains("use --local"), "{error}");
}

/// A command line this build *can* run is handed back untouched, so the
/// mapping above is a mapping of failures and not a refusal of everything.
#[test]
fn a_command_this_binary_can_run_is_not_a_failure() {
    assert!(matches!(
        parsed(&arguments(["--help", "", ""])),
        Ok(Command::Help)
    ));
}

fn runtime_doing(work: impl FnOnce() + Send + 'static) -> Runtime {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .build()
        .expect("runtime");
    let (started, starts) = std::sync::mpsc::channel();
    runtime.spawn_blocking(move || {
        started.send(()).expect("the test waits for the start");
        work();
    });
    starts.recv().expect("the blocking work starts");
    runtime
}

#[test]
fn an_unanswered_blocking_call_does_not_keep_the_process_alive() {
    let (_unanswered, answer) = std::sync::mpsc::channel::<()>();
    let (returned, returns) = std::sync::mpsc::channel();
    let runtime = runtime_doing(move || {
        let _ = answer.recv();
    });
    std::thread::spawn(move || {
        let wait = Duration::from_millis(100);
        returned.send(run_to_end(
            runtime,
            async { Ok(()) },
            &Launch::Standalone,
            wait,
        ))
    });

    let status = returns
        .recv_timeout(Duration::from_secs(10))
        .expect("the runtime is let go while the call is still unanswered");

    assert_eq!(status, std::process::ExitCode::SUCCESS);
}

#[test]
fn blocking_work_that_ends_in_time_is_waited_for() {
    let (done, finished) = std::sync::mpsc::channel();
    let runtime = runtime_doing(move || {
        std::thread::sleep(Duration::from_millis(100));
        done.send(()).expect("the test waits for the work");
    });

    assert!(finished_within(runtime, Duration::from_secs(10)));
    assert_eq!(finished.try_recv(), Ok(()));
}
