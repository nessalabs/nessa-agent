use super::*;
use nessa_sdk::application::agent_execution::providers::ExecutableUseSnapshot;
#[cfg(unix)]
use std::os::unix::fs::{symlink, PermissionsExt};

fn opencode_runtime(model: &str) -> AgentRuntime {
    AgentRuntime {
        command: ExecutableUseSnapshot::unmanaged(PathBuf::from("/unverified/opencode")),
        staged_runtime: Vec::new(),
        args: vec!["old-argument".into()],
        model: model.into(),
        tools_enabled: false,
        mock: false,
        context_tokens: 72_000,
        output_tokens: 3072,
    }
}

/// A bundle holding every file `configure` requires, including one harness per
/// agent Nessa *bundles*: an installed app that shipped without one of those is
/// an installed app that cannot offer it.
fn bundled_runtime(bundle: &Path) {
    for (_, names) in bundled_agents() {
        for name in names {
            let path = bundle.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "fixture").unwrap();
        }
    }
    for name in ["models.json", "nessa-mcp"] {
        std::fs::write(bundle.join(name), "fixture").unwrap();
    }
}

/// Every agent the desktop ships, with its command and entry script as two
/// bundle-relative names. Not every agent Nessa knows: Opencode is meant to be
/// fetched onto the machine rather than shipped, so a bundle containing it
/// would be one nobody builds.
fn bundled_agents() -> Vec<(AgentId, [String; 2])> {
    AgentId::ALL
        .iter()
        .filter_map(|agent| {
            let adapter = bundled_launch(*agent)?;
            Some((*agent, [adapter.command.into(), adapter.entry.into()]))
        })
        .collect()
}

#[test]
fn bundle_configuration_is_relocatable_and_does_not_overwrite_user_settings() {
    let root = tempfile::tempdir().unwrap();
    let bundle = root.path().join("Nessa.app/runtime");
    bundled_runtime(&bundle);
    let data = root.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let mut settings = RuntimeConfig::default();
    configure(&mut settings, &bundle, &data).unwrap();
    let agents = settings.agents.as_mut().unwrap();
    assert_eq!(agents.workspace, data.join("workspaces/default"));
    assert!(agents.workspace.is_dir());
    // Every bundled agent is configured, and the one a new conversation starts
    // on is stated rather than left to be guessed at between them.
    assert_eq!(agents.agents().len(), bundled_agents().len());
    // And nothing was configured for the agent the desktop does not ship.
    assert!(agents.runtime(AgentId::OPENCODE).is_none());
    assert_eq!(agents.selected().unwrap(), AgentId::CLAUDE);
    agents.workspace = root.path().join("chosen-workspace");
    for (name, model) in [("claude", "chosen-model"), ("codex", "chosen-codex-model")] {
        agents.runtimes.get_mut(name).unwrap().model = model.into();
    }
    configure(&mut settings, &bundle, &data).unwrap();
    let agents = settings.agents.unwrap();
    assert_eq!(agents.workspace, root.path().join("chosen-workspace"));
    assert_eq!(agents.runtimes["claude"].model, "chosen-model");
    assert_eq!(agents.runtimes["codex"].model, "chosen-codex-model");
    for (id, [command, entry]) in bundled_agents() {
        let runtime = agents.runtime(id).unwrap();
        assert_eq!(runtime.command.executable(), bundle.join(command), "{id:?}");
        assert_eq!(runtime.paths(), [bundle.join(entry)], "{id:?}");
        assert_eq!(runtime.context_tokens, 200_000, "{id:?}");
        assert_eq!(runtime.output_tokens, 64_000, "{id:?}");
    }
    assert_eq!(agents.mcp_servers.len(), 1);
    assert_eq!(
        agents.mcp_servers[0].stdio().unwrap().server().command(),
        bundle.join("nessa-mcp")
    );
    assert!(!data.join("config.json").exists());
}

/// #391 PR 2 pass 2b, decision 1: the first `mcpServers` write on a fresh
/// install stores an `agents` block from the running values — the bundled
/// catalog and the default workspace. The next start reads that block, and
/// the default workspace is made all the same: making it no longer depends
/// on the block being absent, and making it again is a no-op.
#[test]
fn the_default_workspace_is_made_whenever_it_is_the_one_configured() {
    let root = tempfile::tempdir().unwrap();
    let bundle = root.path().join("runtime");
    bundled_runtime(&bundle);
    let data = root.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let mut first = RuntimeConfig::default();
    configure(&mut first, &bundle, &data).unwrap();
    let agents = first.agents.as_ref().unwrap();
    // The block the first write starts from (`composition::mcp_servers::settings`).
    let written = serde_json::json!({"agents": {
        "catalog": agents.catalog,
        "workspace": agents.workspace,
        "mcpServers": [{"name": "mcptest", "command": "/usr/bin/python3"}],
    }});
    let workspace = data.join("workspaces/default");
    std::fs::remove_dir(&workspace).unwrap();
    for _ in 0..2 {
        let mut next = RuntimeConfig::parse(written.to_string().as_bytes()).unwrap();
        configure(&mut next, &bundle, &data).unwrap();
        let agents = next.agents.unwrap();
        assert_eq!(agents.workspace, workspace);
        assert!(workspace.is_dir());
        // The stored server is kept and the managed one added beside it.
        let names: Vec<_> = agents.mcp_servers.iter().map(|each| each.name()).collect();
        assert_eq!(names, ["mcptest", "nessa"]);
    }
}

#[test]
fn a_bundle_missing_one_agents_harness_is_not_a_runtime_to_start() {
    // Reported as an incomplete bundle rather than quietly configuring the
    // agents that are there: setup would go on offering the missing one.
    for (missing, names) in bundled_agents() {
        let root = tempfile::tempdir().unwrap();
        let bundle = root.path().join("runtime");
        bundled_runtime(&bundle);
        std::fs::remove_file(bundle.join(&names[1])).unwrap();
        let data = root.path().join("data");
        nessa_local_storage::create_directory(&data).unwrap();
        assert!(
            configure(&mut RuntimeConfig::default(), &bundle, &data).is_err(),
            "{missing:?}"
        );
    }
}

#[test]
fn an_installation_that_only_knew_one_agent_keeps_starting_on_it() {
    // The upgrade that adds an agent must not move a running installation onto
    // it. What was the only agent configured stays the one a conversation that
    // names none is created on.
    let root = tempfile::tempdir().unwrap();
    let bundle = root.path().join("runtime");
    bundled_runtime(&bundle);
    let data = root.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let mut settings = RuntimeConfig {
        agents: Some(AgentsConfig {
            catalog: root.path().join("old-models.json"),
            workspace: data.clone(),
            mcp_servers: vec![],
            #[cfg(unix)]
            stand_ins: Default::default(),
            #[cfg(unix)]
            #[cfg(unix)]
            mcp_stand_ins: Default::default(),
            channel_instructions: None,
            reply_style: None,
            role_job: None,
            account: None,
            review_deadlines: crate::composition::agent::review_deadlines(),
            selected: None,
            runtimes: HashMap::from([(
                "codex".into(),
                AgentRuntime {
                    command: ExecutableUseSnapshot::unmanaged(root.path().join("old-node")),
                    staged_runtime: Vec::new(),
                    args: vec![root.path().join("old-codex.js").to_string_lossy().into()],
                    model: "chosen-model".into(),
                    tools_enabled: true,
                    mock: false,
                    context_tokens: 100_000,
                    output_tokens: 4096,
                },
            )]),
        }),
        ..RuntimeConfig::default()
    };
    configure(&mut settings, &bundle, &data).unwrap();
    let agents = settings.agents.unwrap();
    assert_eq!(agents.selected().unwrap(), AgentId::CODEX);
    assert_eq!(agents.agents().len(), bundled_agents().len());
}
#[test]
fn incomplete_runtime_is_rejected() {
    let root = tempfile::tempdir().unwrap();
    assert!(configure(&mut RuntimeConfig::default(), root.path(), root.path()).is_err());
}

#[cfg(unix)]
#[test]
fn default_workspace_rejects_a_symlinked_ancestor() {
    use std::os::unix::fs::symlink;

    let root = tempfile::tempdir().unwrap();
    let bundle = root.path().join("runtime");
    bundled_runtime(&bundle);
    let data = root.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let redirected = root.path().join("redirected");
    nessa_local_storage::create_directory(&redirected).unwrap();
    symlink(&redirected, data.join("workspaces")).unwrap();

    assert!(configure(&mut RuntimeConfig::default(), &bundle, &data).is_err());
    assert!(!redirected.join("default").exists());

    let chosen_workspace = root.path().join("chosen-workspace");
    let mut settings = RuntimeConfig {
        agents: Some(AgentsConfig {
            catalog: root.path().join("old-models.json"),
            workspace: chosen_workspace.clone(),
            mcp_servers: vec![],
            #[cfg(unix)]
            stand_ins: Default::default(),
            #[cfg(unix)]
            #[cfg(unix)]
            mcp_stand_ins: Default::default(),
            channel_instructions: None,
            reply_style: None,
            role_job: None,
            account: None,
            review_deadlines: crate::composition::agent::review_deadlines(),
            selected: None,
            runtimes: HashMap::from([(
                "claude".into(),
                AgentRuntime {
                    command: ExecutableUseSnapshot::unmanaged(root.path().join("old-node")),
                    staged_runtime: Vec::new(),
                    args: vec![root.path().join("old-entry.js").to_string_lossy().into()],
                    model: "chosen-model".into(),
                    tools_enabled: true,
                    mock: false,
                    context_tokens: 100_000,
                    output_tokens: 4096,
                },
            )]),
        }),
        ..RuntimeConfig::default()
    };
    configure(&mut settings, &bundle, &data).unwrap();
    assert_eq!(settings.agents.unwrap().workspace, chosen_workspace);
    assert!(!redirected.join("default").exists());
}

fn fingerprinted_bundle(root: &std::path::Path) -> String {
    std::fs::write(root.join("nessa"), b"gateway").unwrap();
    let fingerprint = super::installed_tree_fingerprint(root).unwrap();
    std::fs::write(
        root.join("manifest.json"),
        serde_json::json!({"fingerprint": fingerprint}).to_string(),
    )
    .unwrap();
    fingerprint
}

#[test]
fn desktop_identity_rejects_configuration_that_names_another_installed_runtime() {
    let root = tempfile::tempdir().unwrap();
    let fingerprint = fingerprinted_bundle(root.path());
    let instance = "b4a38c5b-cf70-4d90-9059-7d9a3a51c658";
    let identity = super::runtime_identity(
        root.path(),
        fingerprint.clone(),
        "c".repeat(64),
        instance.into(),
        123,
    )
    .unwrap();
    assert_eq!(identity.fingerprint().as_str(), fingerprint);
    assert!(super::runtime_identity(
        root.path(),
        "b".repeat(64),
        "c".repeat(64),
        instance.into(),
        123
    )
    .is_err());
    assert!(super::runtime_identity(
        root.path(),
        fingerprint,
        "invalid".into(),
        instance.into(),
        123
    )
    .is_err());
}

#[test]
fn desktop_identity_rejects_a_tree_that_is_not_the_recorded_fingerprint() {
    let root = tempfile::tempdir().unwrap();
    let fingerprint = fingerprinted_bundle(root.path());
    let instance = "b4a38c5b-cf70-4d90-9059-7d9a3a51c658";
    std::fs::write(root.path().join("nessa"), b"replaced bundle").unwrap();
    let error = super::runtime_identity(
        root.path(),
        fingerprint,
        "c".repeat(64),
        instance.into(),
        123,
    )
    .expect_err("changed bytes must not keep the recorded fingerprint");
    assert!(
        error.to_string().contains("installed runtime tree"),
        "{error}"
    );
}

#[cfg(unix)]
#[test]
fn installed_tree_fingerprint_matches_the_packaging_digest() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path();
    std::fs::write(source.join("nessa"), b"gateway\0bytes").unwrap();
    std::fs::set_permissions(source.join("nessa"), std::fs::Permissions::from_mode(0o751)).unwrap();
    symlink("quote\"\\\n\u{2028}.txt", source.join("link")).unwrap();
    for name in ["quote\"\\\n\u{2028}.txt", "\u{e000}", "\u{10000}", "é", "𝄞"] {
        std::fs::write(source.join(name), name.as_bytes()).unwrap();
    }
    std::fs::create_dir(source.join("nested")).unwrap();
    std::fs::write(source.join("nested/manifest.json"), b"included").unwrap();
    std::fs::write(
        source.join("manifest.json"),
        b"{\"fingerprint\":\"ignored\"}",
    )
    .unwrap();
    let fingerprint = super::installed_tree_fingerprint(source).unwrap();
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/desktop/runtime-fingerprint.mjs");
    let result = std::process::Command::new("node")
        .args([
            "--input-type=module",
            "-e",
            "const {runtimeFingerprint}=await import(process.argv[1]); process.stdout.write(runtimeFingerprint(process.argv[2]));",
        ])
        .arg(&script)
        .arg(source)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(String::from_utf8(result.stdout).unwrap(), fingerprint);
}

#[test]
fn several_configured_agents_with_no_choice_between_them_is_not_the_desktops_to_guess() {
    // The gateway refuses this configuration and says to name one. The desktop
    // reaching a different answer for the same file — and quietly starting every
    // conversation on Nessa's own default — would send someone's work to a
    // vendor they never picked, on the surface where nobody would ever be told.
    let root = tempfile::tempdir().unwrap();
    let bundle = root.path().join("runtime");
    bundled_runtime(&bundle);
    let data = root.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let runtime = || AgentRuntime {
        command: ExecutableUseSnapshot::unmanaged(root.path().join("old-node")),
        staged_runtime: Vec::new(),
        args: vec![root.path().join("old-entry.js").to_string_lossy().into()],
        model: "chosen-model".into(),
        tools_enabled: true,
        mock: false,
        context_tokens: 100_000,
        output_tokens: 4096,
    };
    let mut settings = RuntimeConfig {
        agents: Some(AgentsConfig {
            catalog: root.path().join("old-models.json"),
            workspace: data.clone(),
            mcp_servers: vec![],
            #[cfg(unix)]
            stand_ins: Default::default(),
            #[cfg(unix)]
            #[cfg(unix)]
            mcp_stand_ins: Default::default(),
            channel_instructions: None,
            reply_style: None,
            role_job: None,
            account: None,
            review_deadlines: crate::composition::agent::review_deadlines(),
            selected: None,
            runtimes: HashMap::from([("claude".into(), runtime()), ("codex".into(), runtime())]),
        }),
        ..RuntimeConfig::default()
    };
    configure(&mut settings, &bundle, &data).unwrap();
    let agents = settings.agents.unwrap();
    assert_eq!(agents.selected, None);
    assert!(agents.selected().is_err());
}

#[test]
fn desktop_configuration_preserves_an_explicit_opencode_choice_for_runtime_resolution() {
    let root = tempfile::tempdir().unwrap();
    let bundle = root.path().join("runtime");
    bundled_runtime(&bundle);
    let data = root.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let mut settings = RuntimeConfig::default();
    configure(&mut settings, &bundle, &data).unwrap();
    let agents = settings.agents.as_mut().unwrap();
    agents.runtimes.insert(
        AgentId::OPENCODE.name().into(),
        opencode_runtime("opencode/minimax-m3"),
    );
    agents.selected = Some(AgentId::OPENCODE.name().into());

    configure(&mut settings, &bundle, &data).unwrap();

    let agents = settings.agents.unwrap();
    let configured = agents.runtime(AgentId::OPENCODE).unwrap();
    assert_eq!(
        configured.command.executable(),
        Path::new("/unverified/opencode")
    );
    assert_eq!(configured.args, ["old-argument"]);
    assert_eq!(configured.model, "opencode/minimax-m3");
    assert!(!configured.tools_enabled);
    assert_eq!(configured.context_tokens, 72_000);
    assert_eq!(configured.output_tokens, 3072);
    assert_eq!(agents.selected().unwrap(), AgentId::OPENCODE);
}

#[test]
fn an_unreadable_optional_store_does_not_take_down_bundled_agents() {
    let root = tempfile::tempdir().unwrap();
    let bundle = root.path().join("runtime");
    bundled_runtime(&bundle);
    let data = root.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    // A file where the managed-runtime directory belongs makes every store
    // query fail without relying on host permission enforcement.
    std::fs::write(data.join("agents"), b"not a directory").unwrap();
    let mut settings = RuntimeConfig::default();

    configure(&mut settings, &bundle, &data).unwrap();

    let agents = settings.agents.unwrap();
    assert!(agents.runtime(AgentId::CLAUDE).is_some());
    assert!(agents.runtime(AgentId::CODEX).is_some());
    assert!(agents.runtime(AgentId::OPENCODE).is_none());
    assert_eq!(agents.selected().unwrap(), default_agent());
}
