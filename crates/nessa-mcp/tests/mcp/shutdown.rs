use super::*;
use crate::shell::application::{Audit, Evidence, Runner, Task};

fn unclean_stop(error: &Error) -> &UncleanStop {
    error
        .downcast_ref::<UncleanStop>()
        .expect("an unclean stop is reported as one")
}
fn active(completion: Completion) -> (Option<Active>, watch::Receiver<Option<StopCause>>) {
    let (stop, observed) = watch::channel(None);
    let task = tokio::spawn(async move { completion });
    (
        Some(Active {
            id: json!(1),
            stop,
            task,
        }),
        observed,
    )
}

#[tokio::test]
async fn a_command_that_ends_at_eof_keeps_its_cleanup_and_audit_outcome() {
    let (mut audit_failed, observed) = active(Completion {
        response: json!({}),
        cleanup_verified: true,
        audit_error: Some("completion audit failed".into()),
    });
    let error = finish(&mut audit_failed, StopCause::ClientClosed)
        .await
        .expect_err("a final audit failure is not a clean stop");
    let unclean = unclean_stop(&error);
    assert_eq!(
        unclean.audit_error.as_deref(),
        Some("completion audit failed")
    );
    assert!(!unclean.cleanup_unverified);
    assert_eq!(*observed.borrow(), Some(StopCause::ClientClosed));
    assert!(audit_failed.is_none());

    let (mut unverified, _observed) = active(Completion {
        response: json!({}),
        cleanup_verified: false,
        audit_error: None,
    });
    let error = finish(&mut unverified, StopCause::HostShutdown)
        .await
        .expect_err("unverified cleanup is not a clean stop");
    assert!(error
        .to_string()
        .contains("could not verify process cleanup"));

    let (mut both, _observed) = active(Completion {
        response: json!({}),
        cleanup_verified: false,
        audit_error: Some("completion audit failed".into()),
    });
    let error = finish(&mut both, StopCause::HostShutdown)
        .await
        .expect_err("neither fact is a clean stop");
    let error = error.to_string();
    assert!(
        error.contains("could not verify process cleanup"),
        "{error}"
    );
    assert!(error.contains("audit was not accepted"), "{error}");

    let (mut clean, _observed) = active(Completion {
        response: json!({}),
        cleanup_verified: true,
        audit_error: None,
    });
    assert!(finish(&mut clean, StopCause::HostShutdown).await.is_ok());

    let mut idle = None;
    assert!(finish(&mut idle, StopCause::HostShutdown).await.is_ok());
}

struct UnusedRunner;
impl Runner for UnusedRunner {
    fn run<'a>(
        &'a self,
        _: &'a RunRequest,
        _: watch::Receiver<Option<StopCause>>,
        _: &'a dyn Audit,
    ) -> Task<'a, RunResult> {
        unreachable!("admission was refused, so nothing should be started")
    }
}

struct RefusingAudit;
impl Audit for RefusingAudit {
    fn record<'a>(&'a self, _: &'a RunRequest, _: Evidence) -> Task<'a, Result<(), ()>> {
        Box::pin(async { Err(()) })
    }
}

#[tokio::test]
async fn an_admission_audit_that_is_refused_is_not_a_clean_stop() {
    let service = Arc::new(ShellService::new(
        Arc::new(UnusedRunner),
        Arc::new(RefusingAudit),
    ));
    let request = RunRequest {
        id: "command".into(),
        invocation: ToolInvocation::provider(String::from("owner"), ToolRequestId::Signed(1))
            .unwrap(),
        command: ShellCommand::new(String::from("true"), 1).unwrap(),
        cwd: std::env::temp_dir(),
    };
    let (stop, receive) = watch::channel(None);
    let task = tokio::spawn(async move {
        let outcome = service.run(&request, receive).await;
        completion(json!(1), "command", outcome)
    });
    let mut active = Some(Active {
        id: json!(1),
        stop,
        task,
    });

    let error = finish(&mut active, StopCause::ClientClosed)
        .await
        .expect_err("an unacknowledged admission audit is not a clean stop");
    assert!(
        error.to_string().contains("audit was not accepted"),
        "{error}"
    );
}

#[tokio::test]
async fn a_command_that_ran_and_failed_is_still_a_clean_stop() {
    let failed = completion(
        json!(1),
        "command",
        Ok(RunResult {
            cause: RunCause::Exited,
            scope_id: Some(1),
            process_id: Some(1),
            os_pid: Some(1),
            exit_code: Some(7),
            exit_signal: None,
            forced: Some(false),
            stdout: String::new(),
            stderr: String::new(),
            dropped_bytes: 0,
            cleanup_verified: true,
            cleanup_error: None,
            output_errors: vec![],
            audit_error: None,
        }),
    );
    assert!(failed.unclean().is_none());
    assert_eq!(failed.response["result"]["isError"], true);
}
