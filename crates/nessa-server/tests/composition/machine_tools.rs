use super::*;

fn asked(tool: &str, more: Value) -> Result<Request, String> {
    let mut arguments = json!({"cloud": "boat", "group": "xp-1"});
    if let (Some(all), Value::Object(more)) = (arguments.as_object_mut(), more) {
        all.extend(more);
    }
    parsed(tool, arguments).map_err(|Refused(why)| why)
}

#[test]
fn spec_compute_026_reading_and_using_a_machine_are_asked_apart() {
    for (tool, more, needs) in [
        (STATUS, json!({}), READ_MACHINES_TOOL),
        (RUN, json!({"script": "true"}), USE_MACHINES_TOOL),
        (
            JOB,
            json!({"job": "a", "action": "read"}),
            READ_MACHINES_TOOL,
        ),
        (
            JOB,
            json!({"job": "a", "action": "start", "script": "true"}),
            USE_MACHINES_TOOL,
        ),
        (
            JOB,
            json!({"job": "a", "action": "stop"}),
            USE_MACHINES_TOOL,
        ),
        (SEND, json!({"path": "a", "to": "b"}), USE_MACHINES_TOOL),
    ] {
        assert_eq!(admitted_as(&asked(tool, more).unwrap()), needs);
    }
}

#[test]
fn spec_compute_026_a_call_that_makes_no_sense_reaches_no_machine() {
    for (tool, more) in [
        (STATUS, json!({"cloud": "aws"})),
        (STATUS, json!({"group": "Not Plain"})),
        (RUN, json!({"script": " "})),
        (RUN, json!({"script": "true", "seconds": 601})),
        (RUN, json!({"script": "a".repeat(LONGEST_SCRIPT + 1)})),
        (JOB, json!({"job": "a", "action": "start"})),
        (JOB, json!({"job": "a", "action": "read", "script": "true"})),
        (JOB, json!({"job": "a/b", "action": "read"})),
        (SEND, json!({"path": "a", "to": "folder/"})),
        (SEND, json!({"path": "a", "to": ""})),
        ("start_machine", json!({})),
    ] {
        assert!(asked(tool, more.clone()).is_err(), "{tool} {more}");
    }
}

#[test]
fn spec_compute_026_a_file_is_written_where_it_was_asked_for() {
    let home = tempfile::tempdir().unwrap();
    for to in ["plain.txt", "deep/er/it's $HOME;.txt"] {
        let mut shell = std::process::Command::new("sh")
            .arg("-c")
            .arg(send_script(to).unwrap())
            .current_dir(home.path())
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        std::io::Write::write_all(&mut shell.stdin.take().unwrap(), b"held").unwrap();
        assert!(shell.wait().unwrap().success());
        assert_eq!(std::fs::read(home.path().join(to)).unwrap(), b"held");
    }
}

#[test]
fn spec_compute_026_a_refusal_says_what_a_retry_may_assume() {
    let said = |error: DeskError| Refused::from(error).0;
    let why = || "off".to_owned();
    assert!(said(ComputeError::Uncertain(why()).into()).starts_with("uncertain"));
    assert!(said(ComputeError::Unavailable(why()).into()).starts_with("not_now"));
    assert!(said(ComputeError::NotFound.into()).starts_with("not_found"));
    assert!(said(DeskError::NotConnected).starts_with("not_connected"));
}
