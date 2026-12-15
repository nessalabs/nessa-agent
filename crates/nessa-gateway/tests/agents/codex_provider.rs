use super::*;

fn custom(env_key: Option<&str>) -> Option<CustomProvider> {
    Some(CustomProvider {
        id: "corp".into(),
        env_key: env_key.map(str::to_owned),
    })
}

fn environment(pairs: &[(&str, &str)]) -> BTreeMap<OsString, OsString> {
    pairs
        .iter()
        .map(|(name, value)| (OsString::from(name), OsString::from(value)))
        .collect()
}

#[test]
fn spec_hostrt_013_a_selected_custom_provider_is_read_from_the_config() {
    let config = r#"
model = "gpt-5.6-terra"
model_provider = "corp"
[model_providers.corp]
name = "Corp"
base_url = "https://llm.corp.example/v1"
env_key = "CORP_KEY"
"#;
    assert_eq!(from_config(config), custom(Some("CORP_KEY")));
}

#[test]
fn spec_hostrt_013_a_profile_selects_the_provider_before_the_top_level() {
    let config = r#"
model_provider = "openai"
profile = "work"
[profiles.work]
model_provider = "corp"
[model_providers.corp]
base_url = "https://llm.corp.example/v1"
"#;
    assert_eq!(from_config(config), custom(None));
}

#[test]
fn spec_hostrt_013_openai_and_openai_signed_providers_leave_the_answer_to_codex() {
    for config in [
        "",
        "model_provider = \"openai\"\n",
        "model_provider = \"amazon-bedrock\"\n",
        "model_provider = \"corp\"\n[model_providers.corp]\nrequires_openai_auth = true\n",
        "model_provider = [\n",
    ] {
        assert_eq!(from_config(config), None, "{config:?}");
    }
}

#[test]
fn spec_hostrt_013_a_custom_provider_is_usable_when_its_key_is_in_the_launch() {
    let keyed = custom(Some("CORP_KEY")).unwrap();
    assert!(keyed.usable(&environment(&[("CORP_KEY", "secret")])));
    assert!(!keyed.usable(&environment(&[])));
    assert!(!keyed.usable(&environment(&[("CORP_KEY", "")])));
    assert!(custom(None).unwrap().usable(&environment(&[])));
}

const HOME: &str = if cfg!(windows) { "USERPROFILE" } else { "HOME" };

#[test]
fn spec_hostrt_013_the_config_is_read_from_codex_home_then_home() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let codex_home = root.path().join("codex");
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    std::fs::create_dir_all(&codex_home).unwrap();
    std::fs::write(
        home.join(".codex/config.toml"),
        "model_provider = \"corp\"\n[model_providers.corp]\nenv_key = \"HOME_KEY\"\n",
    )
    .unwrap();
    std::fs::write(
        codex_home.join("config.toml"),
        "model_provider = \"corp\"\n[model_providers.corp]\nenv_key = \"CODEX_HOME_KEY\"\n",
    )
    .unwrap();
    let home_value = home.to_str().unwrap();
    let codex_value = codex_home.to_str().unwrap();
    assert_eq!(
        selected(&environment(&[(HOME, home_value)])),
        Ok(custom(Some("HOME_KEY")))
    );
    assert_eq!(
        selected(&environment(&[
            (HOME, home_value),
            ("CODEX_HOME", codex_value)
        ])),
        Ok(custom(Some("CODEX_HOME_KEY")))
    );
    assert_eq!(
        selected(&environment(&[("HOME", root.path().to_str().unwrap())])),
        Ok(None)
    );
}

#[test]
fn spec_hostrt_013_only_the_selected_providers_key_is_taken_from_the_gateway() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        root.path().join("config.toml"),
        "model_provider = \"corp\"\n[model_providers.corp]\nenv_key = \"CORP_KEY\"\n",
    )
    .unwrap();
    let process = environment(&[("CODEX_HOME", root.path().to_str().unwrap())]);
    let gateway = |name: &str| {
        ["CORP_KEY", "OTHER_KEY"]
            .contains(&name)
            .then(|| OsString::from(format!("{name}-value")))
    };
    assert_eq!(
        credentials(&process, gateway),
        environment(&[("CORP_KEY", "CORP_KEY-value")])
    );
    assert!(credentials(&process, |_| None).is_empty());
}

#[test]
fn spec_hostrt_013_a_key_named_like_a_launch_or_another_agents_variable_is_not_taken() {
    let root = tempfile::tempdir().unwrap();
    for key in [
        "PATH",
        "HOME",
        "CODEX_HOME",
        "CODEX_PATH",
        "OPENAI_BASE_URL",
        "HTTPS_PROXY",
        "OPENAI_API_KEY",
        "NESSA_EVAL_CONTROL",
        "ALREADY_SET",
    ] {
        std::fs::write(
            root.path().join("config.toml"),
            format!("model_provider = \"corp\"\n[model_providers.corp]\nenv_key = \"{key}\"\n"),
        )
        .unwrap();
        let process = environment(&[
            ("CODEX_HOME", root.path().to_str().unwrap()),
            ("ALREADY_SET", "launch's"),
            ("PATH", "/bin"),
            ("HOME", "/home/me"),
        ]);
        assert!(
            credentials(&process, |_| Some(OsString::from("gateway's"))).is_empty(),
            "{key}"
        );
    }
    for agent in nessa_types::agents::vendors::ids() {
        for key in nessa_types::agents::vendors::compiled(agent)
            .expect("compiled")
            .credential_variables()
        {
            assert!(reserved(key), "{key}");
        }
    }
}

#[test]
fn spec_hostrt_013_a_reserved_key_is_usable_only_when_it_is_codexs_own() {
    let present = environment(&[("CODEX_HOME", "/c"), ("OPENAI_API_KEY", "sk")]);
    assert!(!custom(Some("CODEX_HOME")).unwrap().usable(&present));
    assert!(custom(Some("OPENAI_API_KEY")).unwrap().usable(&present));
}

#[test]
fn spec_hostrt_013_a_profile_that_names_nothing_selects_nothing() {
    let config =
        "model_provider = \"corp\"\nprofile = \"gone\"\n[model_providers.corp]\nenv_key = \"K\"\n";
    assert_eq!(from_config(config), None);
}

#[test]
fn spec_hostrt_013_a_provider_with_a_credential_command_needs_no_key() {
    let config = "model_provider = \"corp\"\n[model_providers.corp]\nbase_url = \"https://x/v1\"\n[model_providers.corp.auth]\ncommand = \"corp-token\"\n";
    assert_eq!(from_config(config), custom(None));
    let inline = "model_provider = \"corp\"\nmodel_providers = { corp = { env_key = \"K\" } }\n";
    assert_eq!(from_config(inline), custom(Some("K")));
}

#[test]
fn spec_hostrt_010_a_selected_custom_provider_signs_in_with_its_provider() {
    use crate::agents::application::SignInProvider;
    use crate::agents::infrastructure::sign_in_provider;
    let root = tempfile::tempdir().unwrap();
    let process = environment(&[("CODEX_HOME", root.path().to_str().unwrap())]);
    assert_eq!(
        sign_in_provider(nessa_protocol::agents::AgentId::CODEX, None, &process),
        SignInProvider::Own
    );
    std::fs::write(
        root.path().join("config.toml"),
        "model_provider = \"corp\"\n[model_providers.corp]\nenv_key = \"K\"\n",
    )
    .unwrap();
    assert_eq!(
        sign_in_provider(nessa_protocol::agents::AgentId::CODEX, None, &process),
        SignInProvider::ThirdParty
    );
    std::fs::write(
        root.path().join("config.toml"),
        " ".repeat(usize::try_from(MAX_CONFIG_BYTES).unwrap() + 1),
    )
    .unwrap();
    assert_eq!(
        sign_in_provider(nessa_protocol::agents::AgentId::CODEX, None, &process),
        SignInProvider::Unknown,
        "an unreadable choice is not taken for the agent's own login"
    );
}

#[test]
fn spec_catalog_034_a_custom_provider_account_has_a_sign_in_version() {
    let home = tempfile::tempdir().unwrap();
    let variable = nessa_types::agents::vendors::codex::DESCRIPTOR
        .launch
        .account_home
        .unwrap();
    let process = environment(&[(variable, home.path().to_str().unwrap())]);
    assert_eq!(version_in(&process), None);
    let config = home.path().join("config.toml");
    std::fs::write(
        &config,
        "model_provider = \"corp\"\n[model_providers.corp]\nenv_key = \"CORP_KEY\"\n",
    )
    .unwrap();
    assert_eq!(version_in(&process), None);
    let mut keyed = process.clone();
    keyed.insert("CORP_KEY".into(), "secret".into());
    let first = version_in(&keyed).unwrap();
    assert!(first.starts_with("corp:"));
    std::fs::write(&config, "model_provider = \"openai\"\n").unwrap();
    assert_eq!(version_in(&keyed), None);
}
