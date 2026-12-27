//! Contract tests that every [`LocalPrograms`] implementation must satisfy.

use super::{LocalPrograms, ProgramStart};
use crate::agent_execution::agents::AgentError;
use std::{path::Path, time::Duration};
use tokio::io::AsyncReadExt;

/// Shell script fixture that reports its working directory, arguments, and environment.
pub const REPORTER: &str = r#"#!/bin/sh
echo "at $(/bin/pwd)"
for each in "$@"; do echo "argument $each"; done
/usr/bin/env | while IFS= read -r each; do echo "variable $each"; done
"#;

const GRACE: Duration = Duration::from_secs(5);

/// Runs the [`LocalPrograms`] contract assertions against `programs`.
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
