use super::{
    diagnose, forget_recorded_failure, log_tail, parse_last_exit, parse_record, recorded_failure,
    LastExit,
};
use nessa_local_storage::OpenMode;
use std::{fs, io::Write, os::unix::fs::PermissionsExt, path::Path};

const READINESS: &str = "the gateway did not advertise the expected runtime identity";
const PORT: u16 = 7420;

const REGISTRY_LOG: &str =
    "ERROR nessa_server::core::error: nessa failed self=authentication setup failed: credential registry is invalid";

fn scratch(name: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "nessa-startup-{}-{name}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = fs::remove_dir_all(&directory);
    nessa_local_storage::create_directory(&directory).unwrap();
    directory
}

fn write_private_log(path: &Path, contents: &str) {
    let _ = fs::remove_file(path);
    let mut file = nessa_local_storage::open(path, OpenMode::CreateNew).unwrap();
    file.write_all(contents.as_bytes()).unwrap();
}

#[test]
fn launchd_exit_lines_are_read_across_the_forms_macos_has_printed() {
    assert_eq!(
        parse_last_exit("gui/501/so.nessa.gateway.prod = {\n\tlast exit code = 1\n}"),
        LastExit::Code(1)
    );
    assert_eq!(
        parse_last_exit("\tlast exit code = (never exited)"),
        LastExit::NeverExited
    );
    assert_eq!(parse_last_exit("\tlast exit code = 0"), LastExit::Code(0));
    assert_eq!(
        parse_last_exit("\tlast exit code = 78: EX_CONFIG"),
        LastExit::Code(78)
    );
    assert_eq!(
        parse_last_exit("\tlast exit code = 64: EX_USAGE"),
        LastExit::Code(64)
    );
    assert_eq!(
        parse_last_exit("\tlast exit code = 127"),
        LastExit::Code(127)
    );
    assert_eq!(
        parse_last_exit(
            "\tstate = spawn scheduled\n\tlast terminating signal = Segmentation fault: 11"
        ),
        LastExit::Signal("Segmentation fault: 11".into())
    );
    assert_eq!(
        parse_last_exit("\tlast exit status = 256"),
        LastExit::Code(1)
    );
    assert_eq!(parse_last_exit("\tlast exit status = 0"), LastExit::Code(0));
    assert_eq!(
        parse_last_exit("\tlast exit reason = JETSAM_REASON_MEMORY_IDLE_EXIT"),
        LastExit::Reason("JETSAM_REASON_MEMORY_IDLE_EXIT".into())
    );
}

#[test]
fn a_signal_outranks_an_exit_code_and_an_unreadable_one_outranks_nothing() {
    assert_eq!(
        parse_last_exit("\tlast exit code = 0\n\tlast terminating signal = Killed: 9"),
        LastExit::Signal("Killed: 9".into())
    );
    for text in [
        "\tlast exit code = 0\n\tlast terminating signal = ",
        "\tlast exit code = 0\n\tlast terminating signal = Killed: 9\n\tlast terminating signal = Segmentation fault: 11",
    ] {
        assert_eq!(parse_last_exit(text), LastExit::Unknown, "{text}");
    }
}

#[test]
fn an_output_we_cannot_read_reports_nothing_rather_than_death() {
    for text in [
        "gui/501/so.nessa.gateway.prod = {\n\tstate = running\n}",
        "\tlast exit code = not a number",
        "\tlast exit code = ",
        "\tlast exit code = : EX_CONFIG",
        "\tlast exit code = EX_CONFIG: 78",
        "\tlast exit code = 1\n\tlast exit code = 0",
        "\tlast exit code = 1\n\tlast exit reason = JETSAM_REASON_MEMORY_IDLE_EXIT",
    ] {
        assert_eq!(parse_last_exit(text), LastExit::Unknown, "{text}");
        assert!(!parse_last_exit(text).is_failure(), "{text}");
    }
    assert_eq!(
        parse_last_exit("\tlast exit code = 1\n\tlast exit code = 1"),
        LastExit::Code(1)
    );
}

#[test]
fn only_an_unsuccessful_exit_counts_as_one() {
    assert!(LastExit::Code(1).is_failure());
    assert!(LastExit::Code(127).is_failure());
    assert!(LastExit::Signal("Segmentation fault: 11".into()).is_failure());
    assert!(LastExit::Reason("JETSAM_REASON_MEMORY_IDLE_EXIT".into()).is_failure());
    assert!(!LastExit::Code(0).is_failure());
    assert!(!LastExit::NeverExited.is_failure());
    assert!(!LastExit::Unknown.is_failure());
}

fn code(reason: &str) -> i32 {
    let table: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../protocol/defaults/gateway-exit-codes.json"
    ))
    .unwrap();
    table["codes"][reason].as_u64().unwrap() as i32
}

#[test]
fn the_registry_case_reads_as_a_registry_problem() {
    let failure = diagnose(
        &LastExit::Code(code("credentialRegistryInvalid")),
        None,
        REGISTRY_LOG,
        PORT,
        READINESS,
    );
    assert_eq!(
        failure.sentence,
        "Nessa's background service is not starting: its credential registry is not one this version of Nessa can read."
    );
    assert!(!failure.sentence.contains("runtime identity"));
    assert!(!failure.sentence.contains("forward recovery"));
    assert!(failure
        .detail
        .contains(&format!("exit code {}", code("credentialRegistryInvalid"))));
    assert!(failure.detail.contains(READINESS));
    assert!(failure.detail.contains(REGISTRY_LOG));
}

#[test]
fn a_taken_port_names_the_port_the_service_was_registered_for() {
    let failure = diagnose(
        &LastExit::Code(code("portInUse")),
        None,
        "",
        PORT,
        READINESS,
    );
    assert_eq!(
        failure.sentence,
        "Nessa's background service is not starting: port 7420 is already in use."
    );
}

#[test]
fn a_second_gateway_for_this_stage_is_told_that_and_not_blamed_on_the_registry() {
    let failure = diagnose(
        &LastExit::Code(code("alreadyRunning")),
        None,
        "",
        PORT,
        READINESS,
    );
    assert_eq!(
        failure.sentence,
        "Nessa's background service is not starting: another Nessa is already running for this stage."
    );
    assert!(!failure.sentence.contains("registry"));
}

#[test]
fn what_the_log_says_never_decides_what_the_panel_says() {
    let misleading = [
        " INFO nessa_server::composition::provisioning: no local credential registry; creating one and an owner credential",
        REGISTRY_LOG,
        " INFO nessa_server: nessa server listening",
    ]
    .join("\n");
    let failure = diagnose(
        &LastExit::Code(code("portInUse")),
        None,
        &misleading,
        PORT,
        READINESS,
    );
    assert_eq!(
        failure.sentence,
        "Nessa's background service is not starting: port 7420 is already in use."
    );
    assert!(failure.detail.contains(REGISTRY_LOG));

    let quiet = diagnose(
        &LastExit::Code(code("credentialRegistryInvalid")),
        None,
        " INFO nessa_server: nessa server listening",
        PORT,
        READINESS,
    );
    assert_eq!(
        quiet.sentence,
        "Nessa's background service is not starting: its credential registry is not one this version of Nessa can read."
    );

    assert_eq!(
        diagnose(
            &LastExit::Code(code("credentialRegistry")),
            None,
            REGISTRY_LOG,
            PORT,
            READINESS
        )
        .sentence,
        "Nessa's background service is not starting: its credential registry could not be read."
    );
}

#[test]
fn a_service_that_was_stopped_is_not_reported_as_one_that_failed() {
    let failure = diagnose(
        &LastExit::Code(code("stoppedOnRequest")),
        None,
        "",
        PORT,
        READINESS,
    );
    assert_eq!(
        failure.sentence,
        "Nessa's background service is not starting: it was stopped, and is starting again."
    );
    assert!(!failure.sentence.contains("registry"));
}

#[test]
fn a_program_that_never_ran_is_not_reported_as_something_it_said() {
    for exit in [LastExit::Code(78), LastExit::Code(126), LastExit::Code(127)] {
        assert_eq!(
            diagnose(&exit, None, "", PORT, READINESS).sentence,
            "Nessa's background service is not starting: its background program could not be launched."
        );
    }
    let killed = diagnose(
        &LastExit::Signal("Segmentation fault: 11".into()),
        None,
        "",
        PORT,
        READINESS,
    );
    assert_eq!(
        killed.sentence,
        "Nessa's background service is not starting: its background program stopped abruptly."
    );
    assert!(killed.detail.contains("Segmentation fault: 11"));
}

#[test]
fn the_formats_that_used_to_wait_out_the_deadline_now_fail_fast() {
    for text in [
        "\tlast exit code = 78: EX_CONFIG",
        "\tlast terminating signal = Segmentation fault: 11",
        "\tlast terminating signal = Killed: 9",
        "\tlast exit code = 1",
    ] {
        let exit = parse_last_exit(text);
        assert!(exit.is_failure(), "{text}");
        assert_ne!(exit, LastExit::Unknown, "{text}");
    }
}

#[test]
fn a_reason_we_were_not_given_still_says_less_than_the_readiness_contract_did() {
    for (exit, tail, expected) in [
        (
            LastExit::Code(1),
            "",
            "Nessa's background service is not starting, and it exited without reporting why.",
        ),
        (
            LastExit::Code(99),
            "thread 'main' panicked at src/x.rs",
            "Nessa's background service is not starting.",
        ),
        (
            LastExit::Reason("JETSAM_REASON_MEMORY_IDLE_EXIT".into()),
            "thread 'main' panicked at src/x.rs",
            "Nessa's background service is not starting.",
        ),
    ] {
        let failure = diagnose(&exit, None, tail, PORT, READINESS);
        assert_eq!(failure.sentence, expected);
        assert!(failure.detail.contains("none reported"));
        if tail.is_empty() {
            assert!(!failure.detail.contains("log tail"));
        } else {
            assert!(failure.detail.contains(tail));
        }
    }
}

#[test]
fn the_log_tail_is_the_end_of_the_log_and_never_the_whole_of_it() {
    let directory = scratch("tail");
    let path = directory.join("gateway.log");
    let mut written = String::new();
    for line in 0..200 {
        written.push_str(&format!("line {line}\n"));
    }
    written.insert_str(0, &"x".repeat(32_768));
    written.push('\n');
    write_private_log(&path, &written);
    let tail = log_tail(&path);
    assert!(!tail.contains("xxxx"));
    assert!(tail.lines().count() <= 12);
    assert!(tail.contains("line 199"));
    assert!(!tail.contains("line 100"));

    write_private_log(&path, "only line\n");
    assert_eq!(log_tail(&path), "only line");

    write_private_log(&path, "");
    assert_eq!(log_tail(&path), "");

    assert_eq!(log_tail(&directory.join("absent.log")), "");
    let shared = directory.join("shared.log");
    write_private_log(&shared, "line\nsecond line\n");
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(log_tail(&shared), "");
    fs::remove_dir_all(&directory).unwrap();
}

const GENERATION: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn record_json(reason: &str, generation: &str) -> String {
    serde_json::json!({
        "reason": reason,
        "exitCode": code(reason),
        "message": "authentication setup failed: credential registry is invalid",
        "serviceGeneration": generation,
        "processId": 4711u32,
    })
    .to_string()
}

#[test]
fn the_reason_a_gateway_recorded_is_read_when_its_exit_status_says_nothing() {
    let recorded = parse_record(record_json("credentialRegistryInvalid", GENERATION).as_bytes())
        .expect("record");
    let failure = diagnose(&LastExit::Code(0), Some(&recorded), "", PORT, READINESS);
    assert_eq!(
        failure.sentence,
        "Nessa's background service is not starting: its credential registry is not one this version of Nessa can read."
    );
    assert!(failure.detail.contains("pid 4711"), "{}", failure.detail);

    let taken = diagnose(
        &LastExit::Code(code("portInUse")),
        Some(&recorded),
        "",
        PORT,
        READINESS,
    );
    assert_eq!(
        taken.sentence,
        "Nessa's background service is not starting: port 7420 is already in use."
    );
    assert_eq!(
        diagnose(
            &LastExit::Signal("Killed: 9".into()),
            Some(&recorded),
            "",
            PORT,
            READINESS
        )
        .sentence,
        "Nessa's background service is not starting: its background program stopped abruptly."
    );
}

#[test]
fn saved_data_this_version_cannot_read_is_said_as_such() {
    let record = serde_json::json!({
        "reason": "datasetRefused",
        "exitCode": code("datasetRefused"),
        "message": "stored data refused: conversation metadata at /n/conversations/metadata.sqlite3 cannot be read by this build: database is at schema version 2, and this build reads only 1",
        "serviceGeneration": GENERATION,
        "processId": 4711u32,
    })
    .to_string();
    let recorded = parse_record(record.as_bytes()).expect("record");
    let failure = diagnose(&LastExit::Code(0), Some(&recorded), "", PORT, READINESS);
    assert_eq!(
        failure.sentence,
        "Nessa's background service is not starting: some of its saved data was written by another version of Nessa, or is damaged."
    );
    assert!(
        failure.detail.contains("conversation metadata"),
        "{}",
        failure.detail
    );
}

#[test]
fn a_missing_receiver_journal_is_said_as_one_that_has_to_be_restored() {
    let record = serde_json::json!({
        "reason": "receiverJournalMissing",
        "exitCode": code("receiverJournalMissing"),
        "message": "receiver access journal missing at /n/receiver-access/receiver-access.sqlite3: an enrollment still owes receiver cleanup",
        "serviceGeneration": GENERATION,
        "processId": 4711u32,
    })
    .to_string();
    let recorded = parse_record(record.as_bytes()).expect("record");
    let failure = diagnose(&LastExit::Code(0), Some(&recorded), "", PORT, READINESS);
    assert_eq!(
        failure.sentence,
        "Nessa's background service is not starting: its receiver access journal is missing and has to be restored."
    );
    assert!(
        failure.detail.contains("receiver access journal missing"),
        "{}",
        failure.detail
    );
}

#[test]
fn a_record_is_only_evidence_about_the_registration_that_wrote_it() {
    let recorded = parse_record(record_json("credentialRegistryInvalid", GENERATION).as_bytes())
        .expect("record");
    assert!(recorded.belongs_to(GENERATION));
    assert!(!recorded.belongs_to(&"b".repeat(64)));
    assert_eq!(
        recorded.sentence(PORT).as_deref(),
        Some("its credential registry is not one this version of Nessa can read.")
    );

    assert_eq!(
        parse_record(
            serde_json::json!({
                "reason": "configuration",
                "exitCode": code("configuration"),
                "message": "",
                "processId": 1u32,
            })
            .to_string()
            .as_bytes()
        ),
        None
    );

    let unknown = parse_record(
        serde_json::json!({
            "reason": "somethingThisHostHasNeverHeardOf",
            "exitCode": 99u8,
            "message": "",
            "serviceGeneration": GENERATION,
            "processId": 1u32,
        })
        .to_string()
        .as_bytes(),
    )
    .expect("record");
    assert_eq!(unknown.sentence(PORT), None);
    assert_eq!(
        diagnose(&LastExit::Code(0), Some(&unknown), "", PORT, READINESS).sentence,
        "Nessa's background service is not starting, and it exited without reporting why."
    );
}

#[test]
fn an_unreadable_or_malformed_record_says_nothing_at_all() {
    let directory = scratch("record");
    assert_eq!(recorded_failure(&directory), None);

    let path = directory.join("gateway-startup-failure.json");
    write_private_log(&path, &record_json("credentialRegistryInvalid", GENERATION));
    assert!(recorded_failure(&directory).is_some_and(|record| record.belongs_to(GENERATION)));

    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(recorded_failure(&directory), None);

    for contents in [
        "",
        "not json",
        "{}",
        "{\"reason\":\"configuration\",\"exitCode\":20,\"message\":\"\",\"serviceGeneration\":\"g\",\"processId\":1,\"extra\":true}",
        "{\"reason\":\"configuration\",\"exitCode\":20,\"message\":\"\",\"processId\":1}",
    ] {
        write_private_log(&path, contents);
        assert_eq!(recorded_failure(&directory), None, "{contents}");
    }
    assert_eq!(parse_record(&vec![b'x'; 65_537]), None);

    let contradictory = serde_json::json!({
        "reason": "credentialRegistryInvalid",
        "exitCode": code("portInUse"),
        "message": "",
        "serviceGeneration": GENERATION,
        "processId": 1u32,
    })
    .to_string();
    assert_eq!(parse_record(contradictory.as_bytes()), None);
    write_private_log(&path, &contradictory);
    assert_eq!(recorded_failure(&directory), None);
    assert!(parse_record(
        serde_json::json!({
            "reason": "somethingThisHostHasNeverHeardOf",
            "exitCode": 99u8,
            "message": "",
            "serviceGeneration": GENERATION,
            "processId": 1u32,
        })
        .to_string()
        .as_bytes()
    )
    .is_some());
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_record_that_has_been_acted_on_is_not_left_for_the_next_run_to_find() {
    let directory = scratch("forget");
    let path = directory.join("gateway-startup-failure.json");
    write_private_log(&path, &record_json("credentialRegistryInvalid", GENERATION));
    forget_recorded_failure(&directory);
    assert!(!path.exists());
    assert_eq!(recorded_failure(&directory), None);
    forget_recorded_failure(&directory);
    fs::remove_dir_all(&directory).unwrap();
}
