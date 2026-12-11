use super::*;

#[test]
fn unavailable_launcher_never_offers_login() {
    assert!(!OtherProviderLogin.available());
    let sign_in = crate::provider_authentication::checked(
        crate::provider_authentication::Provider(nessa_types::agents::AgentId::CODEX),
        &crate::provider_authentication::SignInCommand {
            program: "/usr/bin/codex".to_owned(),
            args: vec!["login".to_owned()],
            environment: Vec::new(),
        },
    )
    .unwrap();
    assert_eq!(
        OtherProviderLogin.open(&sign_in),
        Err(LoginFailure::Unavailable)
    );
}
