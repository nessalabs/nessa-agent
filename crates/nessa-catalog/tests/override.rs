use nessa_catalog::application::{
    AcceptedOverrideStore, CatalogAudit, CatalogAuditFailed, CatalogAuditRecord, CatalogInputs,
    CatalogOutcome, CatalogPorts, CatalogReader, CatalogService, NoLayer,
};
use nessa_catalog::domain::{BandAdapter, CliVersion, OverrideState};
use nessa_catalog::infrastructure::{
    CompiledBaseline, DurableCatalogAudit, FileAcceptedOverride, FileOverride,
};
use nessa_telemetry::testing::Told;
use nessa_types::agents::runtimes::SnapshotId;
use nessa_types::agents::AgentId;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[path = "support/enablements.rs"]
mod enablements;
#[path = "override/prices.rs"]
mod prices;
use enablements::Enablements;

struct Recorded {
    records: Mutex<Vec<CatalogAuditRecord>>,
    failing: Mutex<bool>,
}

impl CatalogAudit for Recorded {
    fn record(&self, record: &CatalogAuditRecord) -> Result<(), CatalogAuditFailed> {
        if *self.failing.lock().unwrap() {
            return Err(CatalogAuditFailed);
        }
        self.records.lock().unwrap().push(record.clone());
        Ok(())
    }
}

fn recorded() -> Arc<Recorded> {
    Arc::new(Recorded {
        records: Mutex::new(Vec::new()),
        failing: Mutex::new(false),
    })
}

fn service(namespace: &Path, audit: Arc<dyn CatalogAudit>) -> CatalogService {
    CatalogService::start(CatalogPorts {
        inputs: Arc::new(CompiledBaseline::load().unwrap()),
        file: Arc::new(FileOverride::in_namespace(namespace)),
        accepted: Arc::new(FileAcceptedOverride::in_namespace(namespace)),
        audit,
        layer: Arc::new(NoLayer),
        enablements: Arc::new(Enablements::default()),
    })
    .unwrap()
}

struct PrivateNamespace {
    _temp: tempfile::TempDir,
    root: std::path::PathBuf,
}

impl PrivateNamespace {
    fn path(&self) -> &Path {
        &self.root
    }
}

fn private_namespace() -> PrivateNamespace {
    let temp = tempfile::tempdir().unwrap();
    #[cfg(windows)]
    let root = temp.path().join("namespace");
    #[cfg(not(windows))]
    let root = temp.path().canonicalize().unwrap().join("namespace");
    nessa_local_storage::create_directory(&root).unwrap();
    PrivateNamespace { _temp: temp, root }
}

fn write_override(namespace: &Path, value: &Value) {
    let directory = namespace.join("catalog");
    nessa_local_storage::create_directory(&directory).unwrap();
    let path = directory.join("override.json");
    let _ = std::fs::remove_file(&path);
    std::fs::write(path, serde_json::to_vec(value).unwrap()).unwrap();
}

fn codex_model(id: &str) -> Value {
    json!({
        "provider": "openai",
        "modelId": id,
        "displayName": "Test Model",
        "input": { "text": true, "image": false, "audio": false },
        "output": { "text": true, "image": false, "audio": false },
        "toolUse": true,
        "reasoning": { "effortLevels": ["low", "high"] },
        "fastMode": false,
        "maxContextWindowTokens": 400000,
        "maxOutputTokens": 64000,
        "knowledgeCutoff": "2026-06",
        "documentationUrl": "https://example.com/test-model"
    })
}

fn codex_price(id: &str) -> Value {
    json!({
        "provider": "openai",
        "model": id,
        "input": 1000000,
        "cacheRead": 100000,
        "cacheWrite": {},
        "output": 8000000,
        "serverToolUse": 0,
        "maxOutputTokens": 64000,
        "maxServerToolUses": 0,
        "maxInputTokens": 400000
    })
}

fn adds(id: &str) -> Value {
    json!({ "models": [codex_model(id)], "prices": [codex_price(id)] })
}

fn listed(service: &CatalogService, id: &str) -> bool {
    service
        .catalog()
        .current()
        .models()
        .select("openai", id)
        .is_ok()
}

#[test]
fn spec_catalog_002_starts_offline() {
    let namespace = private_namespace();
    let service = service(namespace.path(), recorded());
    let snapshot = service.catalog().current();
    assert_eq!(snapshot.id(), SnapshotId::FIRST);
    assert_eq!(snapshot.override_state(), &OverrideState::None);
    assert!(snapshot
        .models()
        .select("anthropic", "claude-sonnet-5")
        .is_ok());
    assert!(snapshot
        .prices()
        .table()
        .model(
            nessa_agent_launch::spec::EgressProvider::Anthropic,
            "claude-sonnet-5"
        )
        .is_some());
}

#[test]
fn spec_catalog_007_an_added_model_is_published_with_its_price_without_a_restart() {
    let namespace = private_namespace();
    let audit = recorded();
    let service = service(namespace.path(), audit.clone());
    let before = service.catalog().current();
    write_override(namespace.path(), &adds("gpt-test-1"));
    let id = service.refresh().unwrap();
    let after = service.catalog().current();
    assert_eq!(id, before.id().next());
    assert_eq!(after.id(), id);
    assert!(listed(&service, "gpt-test-1"));
    assert!(matches!(
        after.override_state(),
        OverrideState::Applied { .. }
    ));
    assert_ne!(after.prices().digest(), before.prices().digest());
    assert!(after
        .prices()
        .table()
        .model(
            nessa_agent_launch::spec::EgressProvider::Openai,
            "gpt-test-1"
        )
        .is_some());
    assert!(namespace
        .path()
        .join("catalog/accepted-override.json")
        .exists());
    let records = audit.records.lock().unwrap();
    assert_eq!(records.last().unwrap().outcome, CatalogOutcome::Applied);
    assert_eq!(records.last().unwrap().snapshot_after, Some(id));
    assert_eq!(service.refresh(), None);
}

#[test]
fn spec_catalog_004_a_model_the_override_adds_is_ask_only_for_every_agent() {
    let namespace = private_namespace();
    let service = service(namespace.path(), recorded());
    write_override(namespace.path(), &adds("gpt-test-1"));
    service.refresh();
    let snapshot = service.catalog().current();
    assert!(snapshot.added_by_override("openai", "gpt-test-1"));
    assert!(!snapshot.added_by_override("openai", "gpt-5.6-sol"));
    let mut document = adds("gpt-test-1");
    document["approvalModes"] = json!({ "gpt-test-1": ["auto"] });
    write_override(namespace.path(), &document);
    service.refresh();
    let state = service.catalog().current().override_state().clone();
    assert!(
        state.problem().unwrap().contains("approvalModes"),
        "{state:?}"
    );
}

#[test]
fn spec_catalog_003_an_override_cannot_replace_remove_or_loosen() {
    let refused = [
        json!({ "models": [codex_model("gpt-test-1")] }),
        json!({ "prices": [codex_price("gpt-5.6-sol")] }),
        json!({ "models": [codex_model("gpt-5.6-sol")], "prices": [codex_price("gpt-5.6-sol")] }),
        json!({ "models": [codex_model("gpt-test-1")], "prices": [codex_price("gpt-test-1")], "removeModels": ["gpt-5.6-sol"] }),
        json!({ "runtimes": { "codex": { "minCliVersion": "not-a-version" } } }),
        json!({ "runtimes": { "nobody": { "minCliVersion": "9.0.0" } } }),
        json!({ "runtimes": { "codex": { "fallbackPaths": ["/tmp/codex"] } } }),
        {
            let mut price = codex_price("gpt-test-1");
            price["maxOutputTokens"] = json!(1);
            json!({ "models": [codex_model("gpt-test-1")], "prices": [price] })
        },
    ];
    for document in refused {
        let namespace = private_namespace();
        let service = service(namespace.path(), recorded());
        let before = service.catalog().current();
        write_override(namespace.path(), &document);
        service.refresh();
        let after = service.catalog().current();
        assert!(
            matches!(after.override_state(), OverrideState::Invalid { .. }),
            "{document}"
        );
        assert!(after.members().same_as(before.members()), "{document}");
    }
}

#[test]
fn spec_catalog_003_a_minimum_only_rises_and_blocked_versions_add_up() {
    let namespace = private_namespace();
    let service = service(namespace.path(), recorded());
    let adapter = BandAdapter::Bundled(
        CliVersion::parse(nessa_agent_launch::vendors::codex::version()).unwrap(),
    );
    let band = |service: &CatalogService| {
        service
            .catalog()
            .current()
            .runtimes()
            .agent(AgentId::parse("codex").unwrap())
            .unwrap()
            .band(&adapter)
            .unwrap()
            .clone()
    };
    let baseline = band(&service);
    write_override(
        namespace.path(),
        &json!({ "runtimes": { "codex": { "minCliVersion": "0.0.1", "blockedCliVersions": ["0.154.0"] } } }),
    );
    service.refresh();
    let lowered = band(&service);
    assert_eq!(lowered.min_cli_version, baseline.min_cli_version);
    assert!(lowered
        .blocked_cli_versions
        .contains(&CliVersion::parse("0.154.0").unwrap()));
    write_override(
        namespace.path(),
        &json!({ "runtimes": { "codex": { "minCliVersion": "2.0.0" } } }),
    );
    let id = service.refresh().unwrap();
    assert_eq!(
        band(&service).min_cli_version,
        CliVersion::parse("2.0.0").unwrap()
    );
    assert_eq!(service.catalog().current().id(), id);
}

#[test]
fn spec_catalog_005_an_invalid_override_keeps_the_last_accepted_across_a_restart() {
    let namespace = private_namespace();
    {
        let service = service(namespace.path(), recorded());
        write_override(namespace.path(), &adds("gpt-test-1"));
        service.refresh();
        assert!(listed(&service, "gpt-test-1"));
        write_override(namespace.path(), &json!({ "models": "nope" }));
        service.refresh();
        assert!(listed(&service, "gpt-test-1"));
        let state = service.catalog().current().override_state().clone();
        assert!(state
            .problem()
            .unwrap()
            .contains("override.json does not parse"));
    }
    let restarted = service(namespace.path(), recorded());
    assert!(listed(&restarted, "gpt-test-1"));
    assert!(matches!(
        restarted.catalog().current().override_state(),
        OverrideState::Invalid { .. }
    ));
}

#[test]
fn a_removed_override_file_clears_the_accepted_override() {
    let namespace = private_namespace();
    let audit = recorded();
    let service = service(namespace.path(), audit.clone());
    write_override(namespace.path(), &adds("gpt-test-1"));
    service.refresh();
    std::fs::remove_file(namespace.path().join("catalog/override.json")).unwrap();
    service.refresh().unwrap();
    assert!(!listed(&service, "gpt-test-1"));
    assert_eq!(
        service.catalog().current().override_state(),
        &OverrideState::None
    );
    assert!(!namespace
        .path()
        .join("catalog/accepted-override.json")
        .exists());
    assert_eq!(
        audit.records.lock().unwrap().last().unwrap().outcome,
        CatalogOutcome::Cleared
    );
}

#[test]
fn spec_catalog_012_audit_before_publish() {
    let namespace = private_namespace();
    let audit = recorded();
    let service = service(namespace.path(), audit.clone());
    let before = service.catalog().current().id();
    *audit.failing.lock().unwrap() = true;
    write_override(namespace.path(), &adds("gpt-test-1"));
    assert_eq!(service.refresh(), None);
    assert_eq!(service.catalog().current().id(), before);
    assert!(!listed(&service, "gpt-test-1"));
    assert_eq!(
        service.catalog().current().override_state(),
        &OverrideState::None
    );
    assert!(!namespace
        .path()
        .join("catalog/accepted-override.json")
        .exists());
    write_override(namespace.path(), &json!({ "models": "nope" }));
    assert_eq!(service.refresh(), None);
    assert_eq!(service.catalog().current().id(), before);
    *audit.failing.lock().unwrap() = false;
    write_override(namespace.path(), &adds("gpt-test-1"));
    *audit.failing.lock().unwrap() = true;
    assert_eq!(service.refresh(), None);
    *audit.failing.lock().unwrap() = false;
    assert!(service.refresh().is_some());
    assert!(listed(&service, "gpt-test-1"));
}

#[test]
fn spec_catalog_012_an_identical_refusal_is_audited_once() {
    let namespace = private_namespace();
    let audit = recorded();
    let service = service(namespace.path(), audit.clone());
    for _ in 0..3 {
        write_override(namespace.path(), &json!({ "models": "nope" }));
        service.refresh();
    }
    let refusals = audit
        .records
        .lock()
        .unwrap()
        .iter()
        .filter(|record| record.outcome == CatalogOutcome::Refused)
        .count();
    assert_eq!(refusals, 1);
}

#[test]
fn the_durable_audit_writes_one_record_per_change() {
    let namespace = private_namespace();
    let service = service(
        namespace.path(),
        Arc::new(DurableCatalogAudit::in_namespace(namespace.path())),
    );
    write_override(namespace.path(), &adds("gpt-test-1"));
    service.refresh();
    let records: Vec<Value> = std::fs::read_dir(namespace.path().join("audit/catalog"))
        .unwrap()
        .map(|entry| {
            serde_json::from_slice(&std::fs::read(entry.unwrap().path()).unwrap()).unwrap()
        })
        .collect();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["transition"]["outcome"], "applied");
    assert_eq!(records[0]["cause"], "override_file_changed");
    assert!(records[0]["transition"]["requested"].is_string());
}

#[test]
fn spec_devrun_010_a_catalog_change_that_cannot_be_saved_is_told_as_refused() {
    let namespace = private_namespace();
    let told = Told::new();
    let run = told.begin();
    let service = CatalogService::start(CatalogPorts {
        inputs: Arc::new(CompiledBaseline::load().unwrap()),
        file: Arc::new(FileOverride::in_namespace(namespace.path())),
        accepted: Arc::new(FailingStore {
            inner: FileAcceptedOverride::in_namespace(namespace.path()),
            failing: Mutex::new(true),
            unloadable: Mutex::new(false),
        }),
        audit: Arc::new(DurableCatalogAudit::in_namespace(namespace.path())),
        layer: Arc::new(NoLayer),
        enablements: Arc::new(Enablements::default()),
    })
    .unwrap();
    write_override(namespace.path(), &adds("gpt-test-1"));
    run.within(|| service.refresh());
    assert!(!listed(&service, "gpt-test-1"));
    assert_eq!(
        told.in_run(&run),
        [
            "catalog.change_accepted cause=override_file_changed",
            "catalog.change_refused cause=override_file_changed",
        ]
    );
}

#[test]
fn spec_devrun_010_a_change_of_the_catalog_is_told_once_its_record_is_kept() {
    let namespace = private_namespace();
    let told = Told::new();
    let run = told.begin();
    run.within(|| {
        write_override(namespace.path(), &adds("gpt-test-1"));
        let service = service(
            namespace.path(),
            Arc::new(DurableCatalogAudit::in_namespace(namespace.path())),
        );
        service.refresh();
        write_override(
            namespace.path(),
            &json!({"ana": "a word no fact may repeat"}),
        );
        service.refresh();
        service.refresh();
        std::fs::remove_file(namespace.path().join("catalog/override.json")).unwrap();
        service.refresh();
    });
    assert_eq!(
        told.in_run(&run),
        [
            "catalog.change_accepted cause=gateway_start",
            "catalog.change_refused cause=override_file_changed",
            "catalog.override_removal_accepted cause=override_file_changed",
        ]
    );
}

#[test]
fn an_override_larger_than_its_limit_is_refused() {
    let inputs = CompiledBaseline::load().unwrap();
    let large = vec![b' '; 256 * 1024 + 1];
    assert!(inputs.members(Some(&large)).unwrap_err().contains("larger"));
}

#[test]
fn the_accepted_store_round_trips_and_clears() {
    let namespace = private_namespace();
    let store = FileAcceptedOverride::in_namespace(namespace.path());
    assert_eq!(store.load().unwrap(), None);
    store.save(Some(b"{}")).unwrap();
    assert_eq!(store.load().unwrap(), Some(b"{}".to_vec()));
    store.save(None).unwrap();
    assert_eq!(store.load().unwrap(), None);
}

#[test]
fn spec_catalog_001_the_price_digest_names_the_bytes_it_was_taken_of() {
    let snapshot = CompiledBaseline::load().unwrap().members(None).unwrap();
    let prices = snapshot.prices();
    assert_eq!(
        nessa_catalog::domain::PriceDigest::of(prices.bytes()),
        prices.digest()
    );
    assert_eq!(
        nessa_catalog::domain::PriceDigest::parse_hex(&prices.digest().hex()),
        Some(prices.digest())
    );
}

#[test]
fn the_wire_bounds_the_override_problem_as_the_state_does() {
    let schema: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../protocol/product/v1.json"
    )))
    .unwrap();
    let problem = &schema["$defs"]["AgentCatalogStatus"]["properties"]["overrideProblem"];
    assert_eq!(
        problem["x-utf8MaxBytes"].as_u64(),
        Some(OverrideState::PROBLEM_BYTES as u64)
    );
    let long = OverrideState::invalid("é".repeat(OverrideState::PROBLEM_BYTES));
    assert!(long.problem().unwrap().len() <= OverrideState::PROBLEM_BYTES);
    assert!(OverrideState::invalid("")
        .problem()
        .is_some_and(|text| !text.is_empty()));
}

fn outcomes(audit: &Recorded) -> Vec<CatalogOutcome> {
    audit
        .records
        .lock()
        .unwrap()
        .iter()
        .map(|record| record.outcome)
        .collect()
}

#[test]
fn spec_catalog_012_every_published_change_is_audited() {
    let namespace = private_namespace();
    let audit = recorded();
    let service = service(namespace.path(), audit.clone());
    write_override(namespace.path(), &adds("gpt-test-1"));
    service.refresh().unwrap();
    write_override(namespace.path(), &json!({ "models": "nope" }));
    service.refresh().unwrap();
    write_override(namespace.path(), &json!({ "models": 1 }));
    service.refresh().unwrap();
    write_override(namespace.path(), &json!({ "models": "nope" }));
    service.refresh().unwrap();
    write_override(namespace.path(), &adds("gpt-test-1"));
    let restored = service.refresh().unwrap();
    assert!(matches!(
        service.catalog().current().override_state(),
        OverrideState::Applied { .. }
    ));
    assert_eq!(
        outcomes(&audit),
        vec![
            CatalogOutcome::Applied,
            CatalogOutcome::Refused,
            CatalogOutcome::Refused,
            CatalogOutcome::Refused,
            CatalogOutcome::Applied,
        ]
    );
    let records = audit.records.lock().unwrap();
    assert_eq!(records.last().unwrap().snapshot_after, Some(restored));
}

struct FailingStore {
    inner: FileAcceptedOverride,
    failing: Mutex<bool>,
    unloadable: Mutex<bool>,
}

impl AcceptedOverrideStore for FailingStore {
    fn load(&self) -> Result<Option<Vec<u8>>, String> {
        if *self.unloadable.lock().unwrap() {
            return Err("too many open files".into());
        }
        self.inner.load()
    }

    fn save(&self, bytes: Option<&[u8]>) -> Result<(), String> {
        if *self.failing.lock().unwrap() {
            return Err("disk full".into());
        }
        self.inner.save(bytes)
    }
}

#[test]
fn spec_catalog_012_a_failed_accepted_copy_is_withdrawn_and_published_as_invalid() {
    let namespace = private_namespace();
    let audit = recorded();
    let store = Arc::new(FailingStore {
        inner: FileAcceptedOverride::in_namespace(namespace.path()),
        failing: Mutex::new(true),
        unloadable: Mutex::new(false),
    });
    let service = CatalogService::start(CatalogPorts {
        inputs: Arc::new(CompiledBaseline::load().unwrap()),
        file: Arc::new(FileOverride::in_namespace(namespace.path())),
        accepted: store.clone(),
        audit: audit.clone(),
        layer: Arc::new(NoLayer),
        enablements: Arc::new(Enablements::default()),
    })
    .unwrap();
    write_override(namespace.path(), &adds("gpt-test-1"));
    service.refresh().unwrap();
    assert!(!listed(&service, "gpt-test-1"));
    let state = service.catalog().current().override_state().clone();
    assert!(
        state.problem().unwrap().contains("accepted-override.json"),
        "{state:?}"
    );
    assert_eq!(service.refresh(), None);
    {
        let records = audit.records.lock().unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].outcome, CatalogOutcome::Applied);
        assert_eq!(records[1].outcome, CatalogOutcome::Refused);
        assert_eq!(records[1].snapshot_after, records[0].snapshot_after);
        assert!(records[1]
            .problem
            .as_deref()
            .unwrap()
            .contains("accepted-override.json"));
    }
    *store.failing.lock().unwrap() = false;
    write_override(namespace.path(), &adds("gpt-test-2"));
    service.refresh().unwrap();
    assert!(listed(&service, "gpt-test-2"));
    assert!(store.load().unwrap().is_some());
}

#[test]
fn spec_catalog_005_a_refusal_never_touches_the_accepted_copy() {
    let namespace = private_namespace();
    {
        let service = service(namespace.path(), recorded());
        write_override(namespace.path(), &adds("gpt-test-1"));
        service.refresh().unwrap();
    }
    let kept = FileAcceptedOverride::in_namespace(namespace.path())
        .load()
        .unwrap();
    assert!(kept.is_some());
    write_override(namespace.path(), &json!({ "models": "nope" }));
    let store = Arc::new(FailingStore {
        inner: FileAcceptedOverride::in_namespace(namespace.path()),
        failing: Mutex::new(false),
        unloadable: Mutex::new(true),
    });
    let service = CatalogService::start(CatalogPorts {
        inputs: Arc::new(CompiledBaseline::load().unwrap()),
        file: Arc::new(FileOverride::in_namespace(namespace.path())),
        accepted: store.clone(),
        audit: recorded(),
        layer: Arc::new(NoLayer),
        enablements: Arc::new(Enablements::default()),
    })
    .unwrap();
    assert!(matches!(
        service.catalog().current().override_state(),
        OverrideState::Invalid { .. }
    ));
    *store.unloadable.lock().unwrap() = false;
    assert_eq!(store.load().unwrap(), kept);
    drop(service);
    let restarted = self::service(namespace.path(), recorded());
    assert!(listed(&restarted, "gpt-test-1"));
}

#[test]
fn a_same_size_edit_in_the_same_instant_is_seen_by_its_bytes() {
    let namespace = private_namespace();
    let service = service(namespace.path(), recorded());
    write_override(namespace.path(), &adds("gpt-test-1"));
    service.refresh().unwrap();
    let path = namespace.path().join("catalog/override.json");
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    let bytes = serde_json::to_vec(&adds("gpt-test-2")).unwrap();
    assert_eq!(
        bytes.len(),
        std::fs::metadata(&path).unwrap().len() as usize
    );
    let mut file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.write_all(&bytes).unwrap();
    file.set_modified(modified).unwrap();
    drop(file);
    service.refresh().unwrap();
    assert!(listed(&service, "gpt-test-2"));
    assert!(!listed(&service, "gpt-test-1"));
}

#[test]
fn spec_catalog_012_a_stale_accepted_copy_is_audited_and_rewritten_at_start() {
    let namespace = private_namespace();
    FileAcceptedOverride::in_namespace(namespace.path())
        .save(Some(br#"{"models":"nope"}"#))
        .unwrap();
    let audit = recorded();
    let service = service(namespace.path(), audit.clone());
    assert_eq!(
        service.catalog().current().override_state(),
        &OverrideState::None
    );
    let records = audit.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].outcome, CatalogOutcome::Cleared);
    assert!(records[0]
        .problem
        .as_deref()
        .unwrap()
        .contains("no longer applies"));
    assert_eq!(
        FileAcceptedOverride::in_namespace(namespace.path())
            .load()
            .unwrap(),
        None
    );
}

#[path = "override/discovery.rs"]
mod discovery;
