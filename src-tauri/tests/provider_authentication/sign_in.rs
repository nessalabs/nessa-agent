use super::*;
use nessa_types::agents::AgentId;

fn command(program: &str, args: &[&str], environment: &[(&str, &str)]) -> SignInCommand {
    SignInCommand {
        program: program.to_owned(),
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        environment: environment
            .iter()
            .map(|(name, value)| SignInVariable {
                name: (*name).to_owned(),
                value: (*value).to_owned(),
            })
            .collect(),
    }
}

const AWKWARD: &str = r#"/Users/me/my "odd" it's; rm -rf ~/bin/claude"#;

#[test]
fn spec_hostrt_010_sign_in_uses_catalog_binary_and_ignores_arbitrary_ipc_path() {
    let checked = checked(
        Provider(AgentId::CLAUDE),
        &command(AWKWARD, &["auth", "login"], &[]),
    )
    .unwrap();
    assert_eq!(checked.shell_line(), "'claude' 'auth' 'login'");

    let forged = checked_for(Provider(AgentId::CLAUDE), "/tmp/evil", &["auth", "login"]);
    assert_eq!(forged.shell_line(), "'claude' 'auth' 'login'");
}

fn checked_for(provider: Provider, program: &str, args: &[&str]) -> CheckedSignIn {
    checked(provider, &command(program, args, &[])).unwrap()
}

#[test]
fn spec_hostrt_010_versioned_gateway_path_still_resolves_to_catalog_binary() {
    let checked = checked(
        Provider(AgentId::CLAUDE),
        &command(
            "/Users/me/.local/share/claude/versions/2.1.257",
            &["auth", "login"],
            &[],
        ),
    )
    .unwrap();
    assert_eq!(checked.shell_line(), "'claude' 'auth' 'login'");
}

#[test]
fn spec_hostrt_010_a_folder_account_sets_only_its_home_variable() {
    let checked = checked(
        Provider(AgentId::CODEX),
        &command("/opt/bin/codex", &["login"], &[("CODEX_HOME", "/a b/it's")]),
    )
    .unwrap();
    assert_eq!(
        checked.shell_line(),
        r#"env CODEX_HOME='/a b/it'\''s' 'codex' 'login'"#
    );
}

#[test]
fn spec_hostrt_010_anything_but_the_agents_own_sign_in_is_refused() {
    for (provider, refused) in [
        (AgentId::CLAUDE, command("claude", &["auth", "login"], &[])),
        (AgentId::CLAUDE, command("/bin/claude", &["-c", "x"], &[])),
        (
            AgentId::CODEX,
            command("/bin/codex", &["login"], &[("PATH", "/tmp")]),
        ),
        (
            AgentId::CODEX,
            command("/bin/codex", &["login"], &[("CODEX_HOME", "relative")]),
        ),
        (
            AgentId::CODEX,
            command("/bin/codex", &["login"], &[("CODEX_HOME", "/a\nb")]),
        ),
        (
            AgentId::CLAUDE,
            command("/x\"\n/claude", &["auth", "login"], &[]),
        ),
        (
            AgentId::CLAUDE,
            command(r"/a\b/claude", &["auth", "login"], &[]),
        ),
        (
            AgentId::CLAUDE,
            command("/bang!/claude", &["auth", "login"], &[]),
        ),
        (
            AgentId::CODEX,
            command("/bin/codex", &["login"], &[("CODEX_HOME", "/a!b")]),
        ),
    ] {
        assert_eq!(
            checked(Provider(provider), &refused),
            Err(LoginFailure::InvalidCommand),
            "{refused:?}"
        );
    }
}
