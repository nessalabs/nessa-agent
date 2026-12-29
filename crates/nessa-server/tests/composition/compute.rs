use super::*;
use crate::composition::startup_capture::tests::{found, Shell};

#[tokio::test]
async fn spec_hostrt_011_a_helper_program_waits_for_the_capture_and_gets_its_path() {
    let shell = Shell::running();
    let asked = tokio::spawn(program_env(shell.clone())());
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert!(!asked.is_finished());
    shell.settles(found("/login/bin"));
    let environment = asked.await.unwrap();
    let (_, path) = environment.iter().find(|(name, _)| name == "PATH").unwrap();
    assert_eq!(
        std::env::split_paths(path).next(),
        Some(PathBuf::from("/login/bin"))
    );
}

#[tokio::test(start_paused = true)]
async fn spec_hostrt_011_a_recheck_starts_the_wait_of_a_helper_program_again() {
    let shell = Shell::running();
    let mut asked = program_env(shell.clone())();
    for _ in 0..3 {
        let nine_seconds = std::time::Duration::from_secs(9);
        assert!(nessa_timer::clock::timeout(nine_seconds, &mut asked)
            .await
            .is_err());
        shell.recapture();
    }
    shell.settles(found("/login/bin"));
    let environment = asked.await;
    let (_, path) = environment.iter().find(|(name, _)| name == "PATH").unwrap();
    assert!(std::env::split_paths(path).any(|entry| entry == Path::new("/login/bin")));
}
