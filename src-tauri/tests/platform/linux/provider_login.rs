use super::*;

#[test]
fn unavailable_launcher_never_offers_login() {
    assert!(!LinuxProviderLogin.available());
    for provider in [
        Provider(nessa_types::agents::AgentId::CLAUDE),
        Provider(nessa_types::agents::AgentId::CODEX),
        Provider(nessa_types::agents::AgentId::OPENCODE),
        Provider(nessa_types::agents::AgentId::KIRO),
    ] {
        assert_eq!(
            LinuxProviderLogin.open(provider),
            Err(LoginFailure::Unavailable)
        );
    }
}
