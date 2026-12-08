use super::*;

struct Stored(Option<AgentCredentialKind>);

impl AgentCredentialSource for Stored {
    fn read(&self, _: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        Ok(self
            .0
            .map(|kind| AgentCredential::new(kind, b"secret".to_vec()).unwrap()))
    }
}

#[test]
fn a_session_keeps_what_its_running_process_started_with_until_it_ends() {
    let launched =
        LaunchedAgentCredentials::new(Arc::new(Stored(Some(AgentCredentialKind::ApiKey))));
    assert_eq!(launched.started_with("chat"), None);
    assert!(launched.read(AgentId::CLAUDE).unwrap().is_some());
    let first = launched.launched("chat", Some(AgentCredentialKind::ApiKey));
    assert_eq!(
        launched.started_with("chat"),
        Some(Some(AgentCredentialKind::ApiKey))
    );
    let second = launched.launched("chat", None);
    assert_eq!(launched.started_with("chat"), Some(None));
    // The earlier process ending does not retire the later start's record.
    drop(first);
    assert_eq!(launched.started_with("chat"), Some(None));
    assert_eq!(launched.started_with("other"), None);
    // Its own process ending does: a parked agent is asked about what its
    // next start would read.
    drop(second);
    assert_eq!(launched.started_with("chat"), None);
}

#[test]
fn a_launch_on_another_source_is_recorded_with_the_rest() {
    let launched =
        LaunchedAgentCredentials::new(Arc::new(Stored(Some(AgentCredentialKind::OAuthToken))));
    let account = launched.recording(Arc::new(Stored(Some(AgentCredentialKind::ApiKey))));
    assert_eq!(
        account.read(AgentId::CLAUDE).unwrap().map(|key| key.kind()),
        Some(AgentCredentialKind::ApiKey)
    );
    let lease = account.launched("chat", Some(AgentCredentialKind::ApiKey));
    assert_eq!(
        launched.started_with("chat"),
        Some(Some(AgentCredentialKind::ApiKey))
    );
    drop(lease);
    assert_eq!(launched.started_with("chat"), None);
}
