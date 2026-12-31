use super::*;

fn setup(commands: &[&str], stands: SetupStands) -> ChatSetup {
    ChatSetup {
        commands: commands.iter().map(|one| (*one).to_owned()).collect(),
        folder: Some("/copy/app".into()),
        is_closed: false,
        stands,
    }
}

#[test]
fn spec_wtsetup_003_what_the_agent_is_told() {
    let two = ["npm ci", "uv sync"];
    assert_eq!(setup(&two, SetupStands::Asks).told(), None);
    let running = setup(&two, SetupStands::Running { at: 1 }).told().unwrap();
    assert!(running.contains("`npm ci`, then `uv sync`"), "{running}");
    assert!(running.contains("in `/copy/app`"), "{running}");
    assert!(running.contains(WAIT_FOR_SETUP));
    let done = setup(&two, SetupStands::Done).told().unwrap();
    assert!(done.contains("went well"), "{done}");
}

#[test]
fn spec_wtsetup_004_what_the_agent_is_told_of_a_failure() {
    let mut told = Vec::new();
    for trouble in [
        SetupTrouble::ToolMissing,
        SetupTrouble::LockFileOld,
        SetupTrouble::NoNetwork,
        SetupTrouble::DiskFull,
        SetupTrouble::TookTooLong,
        SetupTrouble::NessaStopped,
        SetupTrouble::Unknown,
    ] {
        let said = "no".into();
        let failed = SetupStands::Failed {
            at: 1,
            trouble,
            said,
        };
        let line = setup(&["npm ci", "uv sync"], failed).told().unwrap();
        assert!(line.contains("`uv sync` ") && line.ends_with("\nno"));
        assert!(!told.contains(&line));
        told.push(line);
    }
    let long = "é".repeat(1_000);
    let failed = SetupStands::Failed {
        at: 7,
        trouble: SetupTrouble::Unknown,
        said: "é".repeat(4_000),
    };
    let line = setup(&[long.as_str(); 8], failed).told().unwrap();
    assert!(line.len() < 4_096, "{}", line.len());
    let running = setup(&[long.as_str(); 8], SetupStands::Running { at: 0 });
    let line = running.told().unwrap();
    assert!(line.contains("and 5 more") && line.len() < 4_096);
}
