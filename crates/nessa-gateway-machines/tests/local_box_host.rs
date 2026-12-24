#![cfg(unix)]

use std::{path::Path, time::Duration};

use nessa_gateway_machines::workspaces::infrastructure::LocalBoxHost;
use workspace_sdk::{
    domain::machines::{
        Lifetime, MachineError, MachineKey, MachineRequest, MachineState, Proven, StopReason,
    },
    ports::{IMachineCloud, Submitted},
};

fn write(root: &Path, name: &str, words: &str) {
    std::fs::write(root.join(name), words).unwrap();
}

fn request() -> MachineRequest {
    MachineRequest::builder("template", Lifetime::Unlimited)
        .build()
        .unwrap()
}

async fn made(host: &LocalBoxHost, key: &str) -> Result<String, MachineError> {
    let key: MachineKey = MachineKey::new(key).unwrap();
    match host.submit(&request(), &key).await? {
        Submitted::Named(made) => Ok(made.machine().id().unwrap().to_owned()),
        Submitted::Unknown => panic!("a machine without a name"),
    }
}

async fn woken(host: &LocalBoxHost, id: &str) -> Result<(), MachineError> {
    let proven = Proven::new("local:1".into(), None).unwrap();
    host.ready(&request(), id, &proven).await
}

async fn state(host: &LocalBoxHost, id: &str) -> Option<MachineState> {
    host.read(id).await.unwrap().map(|seen| seen.state)
}

fn host_in(root: &Path) -> LocalBoxHost {
    std::fs::create_dir_all(root.join("vms")).unwrap();
    std::fs::create_dir_all(root.join("home")).unwrap();
    LocalBoxHost::new(root.to_owned())
}

#[tokio::test]
async fn as_many_machines_run_as_the_folder_allows() {
    let folder = tempfile::tempdir().unwrap();
    let host = host_in(folder.path());
    write(folder.path(), "most", "1");
    let one = made(&host, "machine-one").await.unwrap();
    assert_eq!(made(&host, "machine-one").await.unwrap(), one);
    assert!(matches!(
        made(&host, "machine-two").await,
        Err(MachineError::Funds)
    ));
    host.stop(&one, StopReason::Closed).await.unwrap();
    let two = made(&host, "machine-two").await.unwrap();
    assert!(matches!(woken(&host, &one).await, Err(MachineError::Funds)));
    host.stop(&two, StopReason::Closed).await.unwrap();
    woken(&host, &one).await.unwrap();
    assert_eq!(state(&host, &one).await, Some(MachineState::Running));
}

#[tokio::test(start_paused = true)]
async fn a_machine_still_stopping_is_woken_only_when_there_is_room_then() {
    let folder = tempfile::tempdir().unwrap();
    let host = host_in(folder.path());
    let one = made(&host, "machine-one").await.unwrap();
    write(folder.path(), "slow-stops", "700");
    host.stop(&one, StopReason::Closed).await.unwrap();
    write(folder.path(), "most", "0");
    assert!(matches!(woken(&host, &one).await, Err(MachineError::Funds)));
    assert_eq!(state(&host, &one).await, Some(MachineState::Stopped));
}

#[tokio::test(start_paused = true)]
async fn a_machine_answers_and_stops_when_the_folder_says() {
    let folder = tempfile::tempdir().unwrap();
    let host = host_in(folder.path());
    let one = made(&host, "machine-one").await.unwrap();
    write(folder.path(), "slow", "50");
    let asked = tokio::time::Instant::now();
    assert_eq!(state(&host, &one).await, Some(MachineState::Running));
    assert_eq!(asked.elapsed().as_millis(), 50);
    std::fs::remove_file(folder.path().join("slow")).unwrap();

    write(folder.path(), "slow-stops", "700");
    host.stop(&one, StopReason::Closed).await.unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_ne!(state(&host, &one).await, Some(MachineState::Stopped));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(state(&host, &one).await, Some(MachineState::Stopped));
}

#[tokio::test]
async fn a_removal_cut_off_by_a_restart_can_be_asked_for_again() {
    let folder = tempfile::tempdir().unwrap();
    let host = host_in(folder.path());
    let one = made(&host, "machine-one").await.unwrap();
    write(folder.path(), "slow-removals", "600000");
    host.delete(&one).await.unwrap();
    assert_eq!(state(&host, &one).await, Some(MachineState::Removing));
    let again = LocalBoxHost::new(folder.path().to_owned());
    write(folder.path(), "slow-removals", "0");
    again.delete(&one).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(state(&again, &one).await, None);
}
