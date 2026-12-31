use super::*;
use nessa_services::domain::{Port, Run, ServiceCommand, ServiceId, ServiceName};

fn service(name: &str, state: State) -> Service {
    Service {
        id: ServiceId::read("00000000-0000-4000-8000-00000000000a").unwrap(),
        chat: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        name: ServiceName::new(name).unwrap(),
        command: ServiceCommand::new("pnpm dev").unwrap(),
        folder: "/project".into(),
        port: Some(Port::new(5173).unwrap()),
        run: Run::saved(1, state),
        started_at: std::time::UNIX_EPOCH,
    }
}

#[test]
fn spec_services_010_there_after_a_restart() {
    assert_eq!(beside(&[]), None);
    let said = |states: &[State]| {
        let services: Vec<_> = states.iter().map(|state| service("web", *state)).collect();
        beside(&services).unwrap()
    };
    let stopped = State::Stopped { left_over: false };
    let ended = State::Ended { left_over: false };
    let status = |states: &[State]| said(states).status.unwrap();
    assert_eq!(status(&[State::Answering, State::Running]), "2 running");
    assert_eq!(
        status(&[State::Answering, ended]),
        "1 running, 1 not running"
    );
    assert_eq!(status(&[State::Failed]), "1 not running");
    assert_eq!(status(&[stopped]), "Stopped");
    let at = |state| said(&[state]).at.unwrap();
    assert_eq!(at(State::Running), at(State::Running));
    assert_ne!(at(State::Running), at(State::Answering));
    assert_ne!(at(stopped), at(State::Stopped { left_over: true }));
}
