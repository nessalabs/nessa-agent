use nessa_catalog::application::{
    CatalogAudit, CatalogAuditFailed, CatalogAuditRecord, CatalogChangeCause, CatalogInputs,
    CatalogOutcome, CatalogPorts, CatalogReader, CatalogService, CatalogSources, EnablementRefusal,
    NoLayer, OverrideFile, OverrideRead,
};
use nessa_catalog::infrastructure::{launch_digest, CompiledBaseline, FileAcceptedOverride};
use nessa_types::agents::{AgentId, AgentKind, EnabledLaunch};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[path = "support/enablements.rs"]
mod enablements;
use enablements::Enablements;

fn quokka() -> AgentId {
    AgentId::parse("quokka").unwrap()
}

fn entry() -> Value {
    json!({
        "name": "quokka",
        "kind": "standard-acp",
        "displayName": "Quokka",
        "program": "quokka",
        "arguments": ["serve-acp"],
        "harness": "Quokka ACP",
        "catalogProvider": "quokka",
        "defaultModel": "quokka-one",
        "signIn": { "terminal": "quokka sign-in" },
        "offeredAtSetup": true,
        "mark": null
    })
}

fn model() -> Value {
    json!({
        "provider": "quokka",
        "modelId": "quokka-one",
        "displayName": "Quokka One",
        "input": { "text": true, "image": false, "audio": false },
        "output": { "text": true, "image": false, "audio": false },
        "toolUse": true,
        "reasoning": null,
        "fastMode": false,
        "maxContextWindowTokens": 400000,
        "maxOutputTokens": 32000,
        "knowledgeCutoff": "2026-01",
        "documentationUrl": "https://example.invalid/quokka-one"
    })
}

fn rules() -> Value {
    json!({
        "detection": {
            "names": ["quokka"],
            "fallbackPaths": { "macos": [], "linux": [] },
            "versionArguments": ["--version"],
            "versionPattern": "([0-9]+\\.[0-9]+\\.[0-9]+)"
        },
        "bands": [{
            "adapter": "direct",
            "minCliVersion": "1.0.0",
            "maxTestedCliVersion": "1.0.0",
            "enforceMaxTested": false,
            "blockedCliVersions": []
        }],
        "display": {
            "installCommand": { "macos": "quokka install", "linux": "quokka install" },
            "updateCommand": { "macos": "quokka update", "linux": "quokka update" }
        }
    })
}

fn layer_with(entry: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "agents": [entry],
        "models": [model()],
        "runtimes": { "quokka": rules() }
    }))
    .unwrap()
}

fn quokka_layer() -> Vec<u8> {
    layer_with(entry())
}

fn sources(layer: Option<Vec<u8>>, enabled: bool) -> CatalogSources {
    let mut enablements = BTreeMap::new();
    if enabled {
        enablements.insert(
            quokka(),
            EnabledLaunch {
                launch_digest: launch_digest("quokka", &["serve-acp".to_owned()]),
                model: "quokka-one".into(),
                context_tokens: 200_000,
                output_tokens: 32_000,
            },
        );
    }
    CatalogSources { layer, enablements }
}

fn refused(entry: Value) -> String {
    CompiledBaseline::load()
        .unwrap()
        .members_with(None, &sources(Some(layer_with(entry)), false))
        .unwrap_err()
}

fn with(field: &str, value: Value) -> Value {
    let mut entry = entry();
    entry[field] = value;
    entry
}

#[test]
fn spec_agent_036_entry_table() {
    let baseline = CompiledBaseline::load().unwrap();
    let members = baseline
        .members_with(None, &sources(Some(quokka_layer()), false))
        .unwrap();
    let offered: Vec<_> = members.agents().offered().map(|entry| entry.id()).collect();
    assert_eq!(offered, [quokka()]);
    assert!(members.agents().get(quokka()).is_none());
    let facts = members
        .agents()
        .described(quokka())
        .unwrap()
        .standard()
        .unwrap();
    assert_eq!(facts.entry().program, "quokka");
    assert_eq!(facts.entry().arguments, ["serve-acp"]);
    assert_eq!(facts.entry().harness, "Quokka ACP");
    assert_eq!(facts.entry().context_tokens, 200_000);
    assert_eq!(facts.entry().output_tokens, 32_000);
    let descriptor = facts.descriptor();
    assert!(descriptor.launch.bundled.is_none());
    assert!(descriptor.launch.api_key.is_none());
    assert!(descriptor.launch.sandbox_egress.is_none());
    assert!(descriptor.launch.account_home.is_none());
    assert!(descriptor.launch.inherited_environment.is_empty());
    assert!(!descriptor.launch.remembers_rules);
    assert!(!descriptor.native_hooks);
    assert!(!descriptor.reports_usage_limits);
    assert!(descriptor.needs_sign_in);
    assert!(members.models().select("quokka", "quokka-one").is_err());

    for (field, value) in [
        ("kind", json!("compiled")),
        ("name", json!("Quokka")),
        ("name", json!("claude")),
        ("program", json!("")),
        ("program", json!(".")),
        ("arguments", json!(vec!["a"; 9])),
        ("arguments", json!(["x".repeat(129)])),
        ("arguments", json!(["a\u{0}b"])),
        ("harness", json!("")),
        ("catalogProvider", json!("anthropic")),
        ("defaultModel", json!("quokka-two")),
        ("signIn", json!({ "terminal": "" })),
        ("displayName", json!("   ")),
    ] {
        let entry = with(field, value.clone());
        let problem = refused(entry);
        assert!(!problem.is_empty(), "{field} = {value} was accepted");
    }
}

#[test]
fn spec_agent_036_program_with_slash_refused() {
    for program in ["/usr/bin/quokka", "bin/quokka", "..\\quokka"] {
        assert!(refused(with("program", json!(program))).contains("program"));
    }
}

#[test]
fn spec_agent_036_behaviour_field_refused() {
    for field in [
        "nativeHooks",
        "approvalModes",
        "apiKey",
        "sandboxEgress",
        "accountHome",
        "reportsUsageLimits",
        "updater",
    ] {
        let problem = refused(with(field, json!(true)));
        assert!(problem.contains("does not parse"), "{field}: {problem}");
    }
}

#[test]
fn spec_agent_036_environment_block_refused() {
    let problem = refused(with("environment", json!({ "QUOKKA_KEY": "x" })));
    assert!(problem.contains("does not parse"), "{problem}");
    let problem = refused(with("env", json!({ "PATH": "/tmp" })));
    assert!(problem.contains("does not parse"), "{problem}");
}

#[test]
fn spec_agent_036_unpriced_provider_refused() {
    let without_models = serde_json::to_vec(&json!({
        "agents": [entry()],
        "runtimes": { "quokka": rules() }
    }))
    .unwrap();
    let problem = CompiledBaseline::load()
        .unwrap()
        .members_with(None, &sources(Some(without_models), false))
        .unwrap_err();
    assert!(problem.contains("no models"), "{problem}");
    let mut stray = model();
    stray["provider"] = json!("anthropic");
    let problem = CompiledBaseline::load()
        .unwrap()
        .members_with(
            None,
            &sources(
                Some(
                    serde_json::to_vec(&json!({
                        "agents": [entry()],
                        "models": [model(), stray],
                        "runtimes": { "quokka": rules() }
                    }))
                    .unwrap(),
                ),
                false,
            ),
        )
        .unwrap_err();
    assert!(problem.contains("for no agent"), "{problem}");
    let without_band = serde_json::to_vec(&json!({
        "agents": [entry()],
        "models": [model()],
        "runtimes": { "quokka": { "detection": rules()["detection"], "bands": [], "display": rules()["display"] } }
    }))
    .unwrap();
    let problem = CompiledBaseline::load()
        .unwrap()
        .members_with(None, &sources(Some(without_band), false))
        .unwrap_err();
    assert!(problem.contains("direct band"), "{problem}");
}

#[test]
fn spec_agent_037_listed_only_while_enabled_for_its_digest() {
    let baseline = CompiledBaseline::load().unwrap();
    let enabled = baseline
        .members_with(None, &sources(Some(quokka_layer()), true))
        .unwrap();
    let entry = enabled.agents().get(quokka()).unwrap();
    assert_eq!(entry.kind(), AgentKind::StandardAcp);
    assert!(enabled.models().select("quokka", "quokka-one").is_ok());
    assert!(enabled.runtimes().agent(quokka()).is_some());

    let changed = layer_with(with("arguments", json!(["serve-acp", "--quiet"])));
    let moved = baseline
        .members_with(None, &sources(Some(changed), true))
        .unwrap();
    assert!(moved.agents().get(quokka()).is_none());
    assert!(moved.agents().described(quokka()).is_some());
    assert!(moved.runtimes().agent(quokka()).is_none());
}

struct Layer(Mutex<OverrideRead>);

impl OverrideFile for Layer {
    fn read(&self) -> OverrideRead {
        self.0.lock().unwrap().clone()
    }
}

#[derive(Default)]
struct Audits(Mutex<Vec<CatalogAuditRecord>>);

impl CatalogAudit for Audits {
    fn record(&self, record: &CatalogAuditRecord) -> Result<(), CatalogAuditFailed> {
        self.0.lock().unwrap().push(record.clone());
        Ok(())
    }
}

fn started(
    layer: Arc<Layer>,
    enablements: Arc<Enablements>,
    audit: Arc<Audits>,
) -> (tempfile::TempDir, CatalogService) {
    let directory = tempfile::tempdir().unwrap();
    let service = CatalogService::start(CatalogPorts {
        inputs: Arc::new(CompiledBaseline::load().unwrap()),
        file: Arc::new(NoLayer),
        accepted: Arc::new(FileAcceptedOverride::in_namespace(directory.path())),
        audit,
        layer,
        enablements,
    })
    .unwrap();
    (directory, service)
}

#[test]
fn spec_agent_037_digest_change_disables() {
    let layer = Arc::new(Layer(Mutex::new(OverrideRead::Present(quokka_layer()))));
    let enablements = Arc::new(Enablements::default());
    let audit = Arc::new(Audits::default());
    let (_directory, service) = started(layer.clone(), enablements.clone(), audit.clone());
    let first = service.catalog().current();
    assert!(first.agents().get(quokka()).is_none());

    let change = service.set_enabled(quokka(), true).unwrap();
    assert_eq!(
        change.launch_digest,
        launch_digest("quokka", &["serve-acp".to_owned()])
    );
    assert_eq!(change.previous, None);
    assert_eq!(change.snapshot, first.id().next());
    assert!(service.catalog().current().agents().get(quokka()).is_some());
    let saved = enablements
        .saved
        .lock()
        .unwrap()
        .get(&quokka())
        .cloned()
        .unwrap();
    assert_eq!(saved.model, "quokka-one");
    assert_eq!(
        audit.0.lock().unwrap().last().unwrap().cause,
        CatalogChangeCause::AgentEnablement
    );

    let again = service.set_enabled(quokka(), true).unwrap();
    assert_eq!(again.snapshot, change.snapshot);

    *layer.0.lock().unwrap() = OverrideRead::Present(layer_with(with(
        "arguments",
        json!(["serve-acp", "--quiet"]),
    )));
    let moved = service.refresh().unwrap();
    let snapshot = service.catalog().current();
    assert_eq!(snapshot.id(), moved);
    assert!(snapshot.agents().get(quokka()).is_none());
    assert_eq!(
        audit.0.lock().unwrap().last().unwrap().cause,
        CatalogChangeCause::AgentLayerChanged
    );

    service.set_enabled(quokka(), true).unwrap();
    let listed = service.catalog().current();
    let facts = listed.agents().get(quokka()).unwrap().standard().unwrap();
    assert_eq!(facts.entry().arguments, ["serve-acp", "--quiet"]);

    service.set_enabled(quokka(), false).unwrap();
    assert!(service.catalog().current().agents().get(quokka()).is_none());
    assert!(enablements.saved.lock().unwrap().is_empty());
}

#[test]
fn spec_agent_036_an_invalid_layer_keeps_the_snapshot() {
    let layer = Arc::new(Layer(Mutex::new(OverrideRead::Present(quokka_layer()))));
    let audit = Arc::new(Audits::default());
    let (_directory, service) = started(layer.clone(), Arc::default(), audit.clone());
    service.set_enabled(quokka(), true).unwrap();
    let before = service.catalog().current();
    *layer.0.lock().unwrap() = OverrideRead::Present(layer_with(with("program", json!("a/b"))));
    assert_eq!(service.refresh(), None);
    let after = service.catalog().current();
    assert_eq!(after.id(), before.id());
    assert!(after.agents().get(quokka()).is_some());
    let last = audit.0.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last.outcome, CatalogOutcome::Refused);
    assert!(last.problem.unwrap().contains("program"));
    assert_eq!(service.refresh(), None);
    assert_eq!(audit.0.lock().unwrap().len(), 2);
}

#[test]
fn spec_agent_037_a_retired_entry_leaves_the_listing_and_enabling_it_is_refused() {
    let layer = Arc::new(Layer(Mutex::new(OverrideRead::Present(quokka_layer()))));
    let (_directory, service) = started(layer.clone(), Arc::default(), Arc::default());
    service.set_enabled(quokka(), true).unwrap();
    *layer.0.lock().unwrap() = OverrideRead::Missing;
    service.refresh().unwrap();
    assert!(service
        .catalog()
        .current()
        .agents()
        .described(quokka())
        .is_none());
    assert_eq!(
        service.set_enabled(quokka(), true),
        Err(EnablementRefusal::NotCatalogAgent)
    );
    assert_eq!(
        service.set_enabled(AgentId::CLAUDE, true),
        Err(EnablementRefusal::NotCatalogAgent)
    );
    *layer.0.lock().unwrap() = OverrideRead::Present(quokka_layer());
    service.refresh().unwrap();
    assert!(service.catalog().current().agents().get(quokka()).is_some());
}

#[test]
fn spec_agent_037_an_unsaved_enablement_changes_nothing() {
    let layer = Arc::new(Layer(Mutex::new(OverrideRead::Present(quokka_layer()))));
    let enablements = Arc::new(Enablements::default());
    let (_directory, service) = started(layer, enablements.clone(), Arc::default());
    *enablements.failing.lock().unwrap() = true;
    let before = service.catalog().current().id();
    assert!(matches!(
        service.set_enabled(quokka(), true),
        Err(EnablementRefusal::Storage(_))
    ));
    assert_eq!(service.catalog().current().id(), before);
    assert!(service.catalog().current().agents().get(quokka()).is_none());
}

#[test]
fn spec_agent_041_limits_are_configured() {
    let layer = Arc::new(Layer(Mutex::new(OverrideRead::Present(quokka_layer()))));
    let enablements = Arc::new(Enablements::default());
    let (_directory, service) = started(layer.clone(), enablements.clone(), Arc::default());
    service.set_enabled(quokka(), true).unwrap();
    let mut bigger = model();
    bigger["maxOutputTokens"] = json!(48000);
    *layer.0.lock().unwrap() = OverrideRead::Present(
        serde_json::to_vec(&json!({
            "agents": [entry()],
            "models": [bigger],
            "runtimes": { "quokka": rules() }
        }))
        .unwrap(),
    );
    service.refresh().unwrap();
    let snapshot = service.catalog().current();
    let facts = snapshot.agents().get(quokka()).unwrap().standard().unwrap();
    assert_eq!(facts.entry().output_tokens, 48_000);
    assert_eq!(facts.enabled().unwrap().output_tokens, 32_000);
    assert_eq!(
        enablements.saved.lock().unwrap()[&quokka()].output_tokens,
        32_000
    );
}
