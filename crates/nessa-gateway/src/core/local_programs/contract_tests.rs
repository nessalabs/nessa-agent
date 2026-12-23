use super::{LocalPrograms, ProgramStart};
use nessa_sdk::application::agent_execution::agents::AgentError;
use std::{path::Path, time::Duration};
use tokio::io::AsyncReadExt;

const GRACE: Duration = Duration::from_secs(5);

/// `reporter` is a program that prints one line for its folder as
/// `at <folder>`, one for each argument as `argument <value>`, and one for
/// each variable as `variable <name>=<value>`, then ends.
pub async fn local_programs_contract(
    programs: &dyn LocalPrograms,
    reporter: &Path,
    workspace: &Path,
) {
    let mut process = programs
        .start(ProgramStart {
            executable: reporter,
            arguments: &["one".into(), "two words".into()],
            workspace,
            environment: &[("NESSA_GIVEN".to_owned(), "yes".to_owned())],
        })
        .expect("an installed program starts");
    let mut report = String::new();
    process.output.read_to_string(&mut report).await.unwrap();
    let lines: Vec<&str> = report.lines().collect();
    let at = format!("at {}", workspace.display());
    for expected in [
        at.as_str(),
        "argument one",
        "argument two words",
        "variable NESSA_GIVEN=yes",
    ] {
        assert!(lines.contains(&expected), "{expected:?} in {lines:?}");
    }
    for inherited in ["CARGO_MANIFEST_DIR", "HOME", "USER"] {
        assert!(
            !report.contains(&format!("variable {inherited}=")),
            "{inherited} is the gateway's own: {lines:?}"
        );
    }

    drop(process.input);
    let ended = process.control.cleanup(GRACE, GRACE).await.unwrap();
    assert_eq!(process.control.cleanup(GRACE, GRACE).await, Ok(ended));

    let missing = programs.start(ProgramStart {
        executable: &workspace.join("no-such-program"),
        arguments: &[],
        workspace,
        environment: &[],
    });
    assert!(matches!(missing, Err(AgentError::Transport(_))));
}
