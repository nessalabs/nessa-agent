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
fn a_session_keeps_what_its_latest_process_started_with() {
    let launched =
        LaunchedAgentCredentials::new(Arc::new(Stored(Some(AgentCredentialKind::ApiKey))));
    assert_eq!(launched.started_with("chat"), None);
    assert!(launched.read(AgentId::Claude).unwrap().is_some());
    launched.launched("chat", Some(AgentCredentialKind::ApiKey));
    assert_eq!(
        launched.started_with("chat"),
        Some(Some(AgentCredentialKind::ApiKey))
    );
    launched.launched("chat", None);
    assert_eq!(launched.started_with("chat"), Some(None));
    assert_eq!(launched.started_with("other"), None);
}
