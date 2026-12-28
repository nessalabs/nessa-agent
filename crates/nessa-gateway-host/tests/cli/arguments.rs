use crate::cli::entrypoint::{parse, Command, EnterpriseCommand, LocalProvisioning, ServerOptions};
use std::path::PathBuf;
fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|s| (*s).into()).collect()
}
#[test]
fn local_bootstrap_is_explicit_and_cloud_never_falls_back() {
    assert!(matches!(
        parse(&args(&["auth", "init", "--local"])),
        Ok(Command::Offline(_))
    ));
    assert!(matches!(
        parse(&args(&["auth", "token"])),
        Ok(Command::Token {
            credential_file: None,
            ttl_seconds: None
        })
    ));
    assert!(matches!(
        parse(&args(&["doctor", "--local"])),
        Ok(Command::Doctor {
            credential_file: None
        })
    ));
    assert_eq!(
        parse(&args(&["server"])).unwrap(),
        Command::Server(ServerOptions::new(LocalProvisioning::Manual))
    );
    assert_eq!(
        parse(&args(&["server", "--provision-local"])).unwrap(),
        Command::Server(ServerOptions::new(LocalProvisioning::Automatic))
    );
    let passphrase_path = if cfg!(windows) {
        r"C:\secrets\nessa_vault_passphrase"
    } else {
        "/run/secrets/nessa_vault_passphrase"
    };
    let runtime_path = if cfg!(windows) {
        r"C:\nessa\runtime"
    } else {
        "/opt/nessa/runtime"
    };
    let other_path = if cfg!(windows) {
        r"C:\secrets\other"
    } else {
        "/run/secrets/other"
    };
    assert_eq!(
        parse(&args(&[
            "server",
            "--provision-local",
            "--vault-passphrase-file",
            passphrase_path,
        ]))
        .unwrap(),
        Command::Server(ServerOptions {
            provisioning: LocalProvisioning::Automatic,
            vault_passphrase_file: Some(PathBuf::from(passphrase_path)),
            runtime: None,
            web: None,
        })
    );
    assert_eq!(
        parse(&args(&[
            "server",
            "--vault-passphrase-file",
            passphrase_path,
            "--provision-local",
        ]))
        .unwrap(),
        Command::Server(ServerOptions {
            provisioning: LocalProvisioning::Automatic,
            vault_passphrase_file: Some(PathBuf::from(passphrase_path)),
            runtime: None,
            web: None,
        })
    );
    assert_eq!(
        parse(&args(&[
            "server",
            "--vault-passphrase-file",
            passphrase_path,
        ]))
        .unwrap(),
        Command::Server(ServerOptions {
            provisioning: LocalProvisioning::Manual,
            vault_passphrase_file: Some(PathBuf::from(passphrase_path)),
            runtime: None,
            web: None,
        })
    );
    assert_eq!(
        parse(&args(&[
            "server",
            "--provision-local",
            "--runtime",
            runtime_path,
            "--vault-passphrase-file",
            passphrase_path,
        ]))
        .unwrap(),
        Command::Server(ServerOptions {
            provisioning: LocalProvisioning::Automatic,
            vault_passphrase_file: Some(PathBuf::from(passphrase_path)),
            runtime: Some(PathBuf::from(runtime_path)),
            web: None,
        })
    );
    assert_eq!(
        parse(&args(&[
            "server",
            "--runtime",
            runtime_path,
            "--web",
            other_path
        ]))
        .unwrap(),
        Command::Server(ServerOptions {
            provisioning: LocalProvisioning::Manual,
            vault_passphrase_file: None,
            runtime: Some(PathBuf::from(runtime_path)),
            web: Some(PathBuf::from(other_path)),
        })
    );
    for refused in [
        vec!["server", "--web"],
        vec!["server", "--web", "relative/web"],
        vec!["server", "--web", other_path, "--web", other_path],
        vec!["server", "--runtime"],
        vec!["server", "--runtime", "relative/runtime"],
        vec![
            "server",
            "--runtime",
            runtime_path,
            "--runtime",
            runtime_path,
        ],
    ] {
        assert!(parse(&args(&refused)).is_err(), "{refused:?}");
    }
    assert!(crate::cli::entrypoint::HELP.contains("--vault-passphrase-file"));
    assert!(crate::cli::entrypoint::HELP.contains("--runtime DIR"));
    assert!(crate::cli::entrypoint::HELP.contains("--web DIR"));
    assert_eq!(parse(&[]).unwrap(), Command::Help);
    for words in [
        vec!["auth", "init"],
        vec!["auth", "init", "--cloud"],
        vec!["auth", "token", "--cloud"],
        vec!["doctor", "--local", "--cloud"],
        vec!["doctor", "--local", "--local"],
        vec!["auth", "token", "--credential-file", "relative"],
        vec!["server", "extra"],
        vec!["server", "--provision-local", "--provision-local"],
        vec!["server", "--provision-local", "extra"],
        vec!["server", "--vault-passphrase-file"],
        vec!["server", "--vault-passphrase-file", "relative/path"],
        vec!["server", "--vault-passphrase-file", ""],
        vec![
            "server",
            "--vault-passphrase-file",
            if cfg!(windows) {
                "C:\\secrets\\a\0b"
            } else {
                "/run/secrets/a\0b"
            },
        ],
        vec![
            "server",
            "--vault-passphrase-file",
            passphrase_path,
            "--vault-passphrase-file",
            other_path,
        ],
        vec![
            "server",
            "--desktop-runtime",
            passphrase_path,
            "--provision-local",
        ],
        vec![
            "server",
            "--desktop-runtime",
            passphrase_path,
            "--vault-passphrase-file",
            other_path,
        ],
        vec!["--provision-local"],
        vec!["desktop-service", "/tmp"],
    ] {
        assert!(parse(&args(&words)).is_err(), "{words:?}");
    }
}

#[test]
fn token_ttl_is_explicit_bounded_and_exclusive_with_no_expiry() {
    for (text, seconds) in [("1s", 1), ("30m", 1800), ("12h", 43200), ("7d", 604800)] {
        assert!(
            matches!(parse(&args(&["auth","token","--ttl",text])),Ok(Command::Token {ttl_seconds:Some(value),..}) if value==seconds)
        );
    }
    for words in [
        vec!["auth", "token", "--ttl", "0d"],
        vec!["auth", "token", "--ttl", "-1d"],
        vec!["auth", "token", "--ttl", "1"],
        vec!["auth", "token", "--ttl", "18446744073709551615d"],
        vec!["auth", "token", "--ttl", "1d", "--no-expiry"],
        vec!["auth", "token", "--no-expiry", "--no-expiry"],
        vec!["doctor", "--ttl", "1d"],
    ] {
        assert!(parse(&args(&words)).is_err());
    }
}

#[test]
fn install_agent_is_not_a_command() {
    assert!(parse(&args(&["install-agent", "opencode"])).is_err());
    assert!(!crate::cli::entrypoint::HELP.contains("install-agent"));
}

#[test]
fn limits_prints_json_and_takes_nothing_else() {
    assert_eq!(parse(&args(&["limits"])), Ok(Command::Limits));
    assert_eq!(parse(&args(&["limits", "--json"])), Ok(Command::Limits));
    let extra = parse(&args(&["limits", "extra"])).expect_err("extra");
    assert!(extra.contains("only --json"), "{extra}");
    assert!(crate::cli::entrypoint::HELP.contains("nessa limits"));
}

#[cfg(unix)]
#[test]
fn a_stand_in_names_an_absolute_socket_a_server_and_its_configuration() {
    assert_eq!(
        parse(&args(&[
            "mcp-relay",
            "/ns/mcp/relay.sock",
            "mcptest",
            "sha256:ab"
        ])),
        Ok(Command::McpRelay {
            socket: "/ns/mcp/relay.sock".into(),
            server: "mcptest".into(),
            configuration: "sha256:ab".into(),
        })
    );
    assert!(parse(&args(&["mcp-relay", "relay.sock", "mcptest", "sha256:ab"])).is_err());
    assert!(parse(&args(&["mcp-relay", "/s", "mcptest"])).is_err());
    assert!(parse(&args(&["mcp-relay", "/s", "mcptest", "d", "extra"])).is_err());
}

#[test]
fn relay_serve_names_the_address_it_listens_on() {
    assert_eq!(
        parse(&args(&["relay", "serve", "--listen", "0.0.0.0:7444"])).unwrap(),
        Command::RelayServe {
            listen: "0.0.0.0:7444".into(),
            org: None,
        }
    );
    assert_eq!(
        parse(&args(&[
            "relay",
            "serve",
            "--listen",
            "0.0.0.0:7444",
            "--org",
            "org-1",
            "--org-keys",
            "aa,bb",
        ]))
        .unwrap(),
        Command::RelayServe {
            listen: "0.0.0.0:7444".into(),
            org: Some(crate::cli::entrypoint::RelayOrg {
                organization: "org-1".into(),
                keys: vec!["aa".into(), "bb".into()],
            }),
        }
    );
    for refused in [
        vec!["relay"],
        vec!["relay", "serve"],
        vec!["relay", "serve", "0.0.0.0:7444"],
        vec!["relay", "serve", "--listen"],
        vec!["relay", "serve", "--listen", "--help"],
        vec!["relay", "serve", "--listen", "a:1", "extra"],
        vec!["relay", "serve", "--listen", "a:1", "--org", "org-1"],
        vec![
            "relay",
            "serve",
            "--listen",
            "a:1",
            "--org",
            "org-1",
            "--org-keys",
            "--x",
        ],
        vec![
            "relay",
            "serve",
            "--listen",
            "a:1",
            "--org-keys",
            "aa",
            "--org",
            "o",
        ],
    ] {
        assert!(parse(&args(&refused)).is_err(), "{refused:?}");
    }
    assert!(crate::cli::entrypoint::HELP.contains("nessa relay serve --listen HOST:PORT"));
}

#[test]
fn github_connection_has_no_user_facing_stage_or_endpoint_override() {
    assert!(matches!(
        parse(&args(&["github", "connect", "nessalabs/nessa-agent"])),
        Ok(Command::GithubConnect {
            accept_gap: false,
            ..
        })
    ));
    assert!(matches!(
        parse(&args(&["github", "events", "nessalabs/nessa-agent"])),
        Ok(Command::GithubEvents { .. })
    ));
    assert!(matches!(
        parse(&args(&["github", "disconnect", "nessalabs/nessa-agent"])),
        Ok(Command::GithubDisconnect { .. })
    ));
    for extra in ["--stage", "--url", "--accept-gap"] {
        assert!(parse(&args(&["github", "events", "nessalabs/nessa-agent", extra])).is_err());
    }
}

#[test]
fn github_passphrases_use_stdin_and_never_an_argument_or_stage_override() {
    for verb in ["connect", "events", "disconnect"] {
        let args: Vec<String> = ["github", verb, "owner/repo", "--passphrase-stdin"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        assert!(parse(&args).is_ok());
        for extra in ["--stage", "private-passphrase", "--passphrase-stdin"] {
            let mut rejected = args.clone();
            rejected.push(extra.into());
            assert!(parse(&rejected).is_err());
        }
    }
}

#[test]
fn call_and_mcp_take_a_method_or_only_a_credential_file() {
    let credential = std::env::temp_dir().join("cli.token");
    let credential = credential.to_str().expect("temp path is unicode");
    assert_eq!(
        parse(&args(&[
            "call",
            "sessions.list",
            "--params",
            "{}",
            "--credential-file",
            credential
        ]))
        .unwrap(),
        Command::Call {
            method: "sessions.list".into(),
            params: "{}".into(),
            credential_file: Some(credential.into()),
            gateway: None,
        }
    );
    assert_eq!(
        parse(&args(&[
            "call",
            "gateway.getHealth",
            "--params",
            "{}",
            "--gateway",
            "team.example.com"
        ]))
        .unwrap(),
        Command::Call {
            method: "gateway.getHealth".into(),
            params: "{}".into(),
            credential_file: None,
            gateway: Some("team.example.com".into()),
        }
    );
    assert!(parse(&args(&[
        "call",
        "gateway.getHealth",
        "--params",
        "{}",
        "--gateway",
        "team.example.com",
        "--credential-file",
        credential
    ]))
    .is_err());
    assert_eq!(
        parse(&args(&["login", "team.example.com"])).unwrap(),
        Command::Login {
            gateway: "team.example.com".into()
        }
    );
    assert_eq!(
        parse(&args(&["logout", "https://team.example.com"])).unwrap(),
        Command::Logout {
            gateway: "https://team.example.com".into()
        }
    );
    assert!(parse(&args(&["login"])).is_err());
    assert!(parse(&args(&["login", "--gateway"])).is_err());
    assert_eq!(
        parse(&args(&["web", "link", "--credential-file", credential])).unwrap(),
        Command::WebLink {
            credential_file: Some(credential.into()),
        }
    );
    assert_eq!(
        parse(&args(&["web", "link"])).unwrap(),
        Command::WebLink {
            credential_file: None
        }
    );
    assert!(matches!(
        parse(&args(&["mcp"])).unwrap(),
        Command::Mcp {
            credential_file: None
        }
    ));
    for words in [
        vec!["call"],
        vec!["call", "sessions.list"],
        vec!["call", "--params", "{}"],
        vec!["call", "sessions.list", "--params", "-1"],
        vec!["mcp", "--credential-file", "relative"],
        vec!["mcp", "--params", "{}"],
        vec!["web"],
        vec!["web", "open"],
        vec!["web", "link", "--credential-file", "relative"],
        vec!["web", "link", "--ttl", "1h"],
    ] {
        assert!(parse(&args(&words)).is_err(), "{words:?}");
    }
}

#[test]
fn spec_cellsettings_003_cell_commands_parse_and_anything_else_prints_their_help() {
    use crate::cli::entrypoint::{CellCommand, CELL_HELP};
    assert_eq!(
        parse(&args(&["cell", "serve"])).unwrap(),
        Command::Cell(CellCommand::Serve)
    );
    assert_eq!(
        parse(&args(&["cell", "tenancy", "list"])).unwrap(),
        Command::Cell(CellCommand::TenancyList)
    );
    let put = [
        "cell",
        "tenancy",
        "put",
        "acme",
        "--organization",
        "org_1",
        "--state",
        "serving",
        "--placement-epoch",
        "4",
    ];
    assert_eq!(
        parse(&args(&put)).unwrap(),
        Command::Cell(CellCommand::TenancyPut {
            deployment: "acme".into(),
            organization: "org_1".into(),
            state: "serving".into(),
            placement_epoch: 4,
            expected_revision: None,
        })
    );
    let mut again = put.to_vec();
    again.extend(["--expected-revision", "2"]);
    assert!(matches!(
        parse(&args(&again)).unwrap(),
        Command::Cell(CellCommand::TenancyPut {
            expected_revision: Some(2),
            ..
        })
    ));
    for help in [vec!["cell"], vec!["cell", "--help"]] {
        assert_eq!(
            parse(&args(&help)).unwrap(),
            Command::Cell(CellCommand::Help)
        );
    }
    let mut extra = again.clone();
    extra.push("more");
    let mut unnumbered = put.to_vec();
    unnumbered[9] = "four";
    for words in [
        vec!["cell", "serve", "now"],
        vec!["cell", "tenancy"],
        vec!["cell", "tenancy", "put", "acme"],
        extra,
        unnumbered,
    ] {
        assert_eq!(parse(&args(&words)).unwrap_err(), CELL_HELP, "{words:?}");
    }
}

#[test]
fn deployment_commands_parse_and_anything_else_prints_their_help() {
    use crate::cli::entrypoint::{DeploymentCommand, DEPLOYMENT_HELP};
    assert_eq!(
        parse(&args(&["deployment", "check"])).unwrap(),
        Command::Deployment(DeploymentCommand::Check)
    );
    assert_eq!(
        parse(&args(&["deployment", "recreate", "--confirm", "acme"])).unwrap(),
        Command::Deployment(DeploymentCommand::Recreate {
            confirm: "acme".into()
        })
    );
    assert_eq!(
        parse(&args(&[
            "deployment",
            "adopt-restore",
            "--source-url",
            "postgres://scratch",
            "--confirm",
            "acme"
        ]))
        .unwrap(),
        Command::Deployment(DeploymentCommand::AdoptRestore {
            source_url: "postgres://scratch".into(),
            confirm: "acme".into()
        })
    );
    assert_eq!(
        parse(&args(&[
            "deployment",
            "import-sandbox-ca",
            "--cert",
            "/run/root.pem",
            "--key",
            "/run/root.key"
        ]))
        .unwrap(),
        Command::Deployment(DeploymentCommand::ImportSandboxCa {
            cert: "/run/root.pem".into(),
            key: "/run/root.key".into(),
            if_absent: false,
        })
    );
    assert_eq!(
        parse(&args(&[
            "deployment",
            "import-sandbox-ca",
            "--cert",
            "/run/root.pem",
            "--key",
            "/run/root.key",
            "--if-absent"
        ]))
        .unwrap(),
        Command::Deployment(DeploymentCommand::ImportSandboxCa {
            cert: "/run/root.pem".into(),
            key: "/run/root.key".into(),
            if_absent: true,
        })
    );
    for more in [vec!["--replace"], vec!["--if-absent", "--if-absent"]] {
        let mut asked = vec![
            "deployment",
            "import-sandbox-ca",
            "--cert",
            "/run/root.pem",
            "--key",
            "/run/root.key",
        ];
        asked.extend(more);
        assert!(parse(&args(&asked)).is_err(), "{asked:?}");
    }
    for (more, if_absent) in [(None, false), (Some("--if-absent"), true)] {
        let mut asked = vec!["deployment", "set-boat-key", "--key-file", "/run/boat.key"];
        asked.extend(more);
        assert_eq!(
            parse(&args(&asked)).unwrap(),
            Command::Deployment(DeploymentCommand::SetBoatKey {
                key_file: "/run/boat.key".into(),
                if_absent,
            })
        );
    }
    for refused in [
        vec!["deployment", "set-boat-key"],
        vec!["deployment", "set-boat-key", "--key-file"],
        vec!["deployment", "set-boat-key", "--key", "boat_live_123"],
        vec!["deployment", "set-boat-key", "--key-file", "--if-absent"],
        vec![
            "deployment",
            "set-boat-key",
            "--key-file",
            "/run/boat.key",
            "--if-absent",
            "--if-absent",
        ],
    ] {
        assert!(parse(&args(&refused)).is_err(), "{refused:?}");
    }
    assert_eq!(
        parse(&args(&["deployment", "aws-gateway-setup"])).unwrap(),
        Command::Deployment(DeploymentCommand::AwsGatewaySetup)
    );
    for help in [vec!["deployment"], vec!["deployment", "--help"]] {
        assert_eq!(
            parse(&args(&help)).unwrap(),
            Command::Deployment(DeploymentCommand::Help)
        );
    }
    for refused in [
        vec!["deployment", "recreate"],
        vec!["deployment", "recreate", "acme"],
        vec!["deployment", "recreate", "--confirm", "--yes"],
        vec!["deployment", "check", "now"],
        vec!["deployment", "aws-gateway-setup", "now"],
        vec!["deployment", "destroy"],
        vec!["deployment", "adopt-restore", "--confirm", "acme"],
        vec!["deployment", "import-sandbox-ca"],
        vec!["deployment", "import-sandbox-ca", "--cert", "/run/root.pem"],
        vec![
            "deployment",
            "import-sandbox-ca",
            "--key",
            "/run/root.key",
            "--cert",
            "/run/root.pem",
        ],
        vec![
            "deployment",
            "import-sandbox-ca",
            "--cert",
            "--key",
            "--key",
            "/run/root.key",
        ],
        vec![
            "deployment",
            "adopt-restore",
            "--source-url",
            "--confirm",
            "--confirm",
            "acme",
        ],
        vec![
            "deployment",
            "adopt-restore",
            "--confirm",
            "acme",
            "--source-url",
            "postgres://scratch",
        ],
    ] {
        assert_eq!(parse(&args(&refused)).unwrap_err(), DEPLOYMENT_HELP);
    }
}

#[test]
fn issue_provider_takes_github_and_an_optional_sign_in_or_out() {
    use crate::cli::entrypoint::IssueProviderCommand;
    for (words, command) in [
        (
            vec!["issue-provider", "github"],
            IssueProviderCommand::Serve,
        ),
        (
            vec!["issue-provider", "github", "sign-in"],
            IssueProviderCommand::SignIn,
        ),
        (
            vec!["issue-provider", "github", "sign-out"],
            IssueProviderCommand::SignOut,
        ),
    ] {
        assert_eq!(
            parse(&args(&words)).unwrap(),
            Command::IssueProvider(command)
        );
    }
    for words in [
        vec!["issue-provider"],
        vec!["issue-provider", "linear"],
        vec!["issue-provider", "github", "sign-in", "now"],
        vec!["issue-provider", "github", "--data", "/tmp"],
    ] {
        assert!(parse(&args(&words)).is_err(), "{words:?}");
    }
}

#[test]
fn spec_lent_006_tool_lists_names_and_uses() {
    use crate::cli::application::LentToolCommand;
    let command = |words: &[&str]| match parse(&args(words)) {
        Ok(Command::LentTool(command)) => command,
        other => panic!("{other:?}"),
    };
    assert_eq!(command(&["tool"]), LentToolCommand::List);
    assert_eq!(command(&["tool", "--help"]), LentToolCommand::Help);
    assert_eq!(
        command(&["tool", "phones/tap"]),
        LentToolCommand::Named("phones/tap".into())
    );
    let serde_json::Value::Object(input) = serde_json::json!({"x": 1}) else {
        unreachable!()
    };
    assert_eq!(
        command(&["tool", "phones/tap", r#"{"x":1}"#]),
        LentToolCommand::Use {
            name: "phones/tap".into(),
            input
        }
    );
    for refused in [
        vec!["tool", "phones/tap", "x=1"],
        vec!["tool", "phones/tap", "[1]"],
        vec!["tool", "phones/tap", "{}", "{}"],
        vec!["tool", "--all"],
    ] {
        assert!(parse(&args(&refused)).is_err(), "{refused:?}");
    }
}

#[test]
fn spec_awsdep_025_founding_may_be_asked_again() {
    const FOUND: [&str; 14] = [
        "enterprise",
        "found",
        "--id",
        "e",
        "--name",
        "Acme",
        "--issuer",
        "https://login.example.com",
        "--client",
        "nessa",
        "--membership",
        "roster",
        "--first-organization-name",
        "Acme",
    ];
    let if_absent = |more: &[&str]| match parse(&args(&[&FOUND, more].concat())) {
        Ok(Command::Enterprise(EnterpriseCommand::Found(options))) => Ok(options.if_absent),
        other => Err(format!("{other:?}")),
    };
    assert_eq!(if_absent(&[]), Ok(false));
    assert_eq!(if_absent(&["--if-absent"]), Ok(true));
    assert!(if_absent(&["--if-absent", "--if-absent"]).is_err());
}
