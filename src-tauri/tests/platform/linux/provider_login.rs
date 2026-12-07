use super::*;

#[test]
fn unavailable_launcher_never_offers_login() {
    assert!(!LinuxProviderLogin.available());
    for provider in [
        Provider(nessa_types::agents::AgentId::Claude),
        Provider(nessa_types::agents::AgentId::Codex),
        Provider(nessa_types::agents::AgentId::Opencode),
        Provider(nessa_types::agents::AgentId::Kiro),
    ] {
        assert_eq!(
            LinuxProviderLogin.open(provider),
            Err(LoginFailure::Unavailable)
        );
    }
}
