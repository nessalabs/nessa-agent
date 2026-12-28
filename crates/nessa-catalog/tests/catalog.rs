use nessa_catalog::application::{Catalog, CatalogInputs, CatalogMembers, CatalogReader};
use nessa_catalog::domain::{
    BandAdapter, CatalogSource, CliVersion, OverrideState, Platform, RuntimeRules,
    RuntimeRulesError,
};
use nessa_catalog::infrastructure::{baseline, parse_runtime_rules, CompiledBaseline};
use nessa_types::agents::runtimes::{CatalogRevision, SnapshotId};
use nessa_types::agents::AgentId;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

type Breaks = Box<dyn Fn(&mut serde_json::Value)>;

fn baseline_json() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../catalog/runtimes.json")).unwrap()
}

fn members() -> CatalogMembers {
    CompiledBaseline::load().unwrap().members(None).unwrap()
}

fn parse(value: &serde_json::Value) -> Result<RuntimeRules, RuntimeRulesError> {
    parse_runtime_rules(
        &serde_json::to_vec(value).unwrap(),
        &nessa_types::agents::AgentRegistry::compiled(),
    )
}

#[test]
fn spec_catalog_014_baseline_rules_parse() {
    let catalog = baseline().unwrap();
    let snapshot = catalog.current();
    assert_eq!(snapshot.id(), SnapshotId::FIRST);
    assert_eq!(snapshot.source(), CatalogSource::Baseline);
    for agent in nessa_types::agents::vendors::ids() {
        let rules = snapshot.runtimes().agent(agent).unwrap();
        let adapter = match &nessa_types::agents::vendors::compiled(agent)
            .expect("compiled")
            .launch
            .bundled
        {
            Some(_) => rules
                .bands
                .iter()
                .find(|band| band.adapter != BandAdapter::Direct),
            None => rules.band(&BandAdapter::Direct),
        };
        let band = adapter.unwrap_or_else(|| panic!("{} has no band", agent.name()));
        assert!(band.min_cli_version <= band.max_tested_cli_version);
        assert!(!rules.display.install_command.on(Platform::Macos).is_empty());
        assert!(!rules.update.arguments.is_empty());
        if band.enforce_max_tested {
            assert!(rules.update.takes_version, "{}", agent.name());
        }
    }
}

#[test]
fn each_band_names_the_adapter_this_build_ships() {
    let catalog = baseline().unwrap();
    let snapshot = catalog.current();
    let rules = |name| {
        snapshot
            .runtimes()
            .agent(AgentId::parse(name).unwrap())
            .unwrap()
    };
    for (name, shipped) in [
        ("claude", nessa_agent_launch::vendors::claude::version()),
        ("codex", nessa_agent_launch::vendors::codex::version()),
    ] {
        let adapter = BandAdapter::Bundled(CliVersion::parse(shipped).unwrap());
        assert!(
            rules(name).band(&adapter).is_some(),
            "{name} adapter {shipped}"
        );
    }
}

#[test]
fn the_version_pattern_reads_the_version_a_cli_prints() {
    let catalog = baseline().unwrap();
    let snapshot = catalog.current();
    let printed: &[(&str, &str, &str)] = &[
        ("claude", "2.1.346 (Claude Code)\n", "2.1.346"),
        ("claude", "Claude Code v2.1.346\n", "2.1.346"),
        (
            "claude",
            "\u{1b}[1m2.1.346\u{1b}[0m (Claude Code)\n",
            "2.1.346",
        ),
        (
            "claude",
            "Update available!\n2.1.346 (Claude Code)\n",
            "2.1.346",
        ),
        ("codex", "codex-cli 0.177.3\n", "0.177.3"),
        ("opencode", "1.19.6\n", "1.19.6"),
        ("opencode", "1.19.0-nightly\n", "1.19.0"),
        ("kiro", "kiro-cli 3.8.0\n", "3.8.0"),
        ("antigravity", "agy 1.5.25\n", "1.5.25"),
    ];
    for (agent, output, version) in printed {
        let rules = snapshot
            .runtimes()
            .agent(AgentId::parse(agent).unwrap())
            .unwrap();
        assert_eq!(
            rules.detection.version(output),
            CliVersion::parse(version),
            "{agent} printed {output:?}"
        );
    }
}

#[test]
fn spec_catalog_014_malformed_rules_refused() {
    let refused: Vec<(&str, Breaks)> = vec![
        (
            "unknown field",
            Box::new(|v| v["agents"]["claude"]["path"] = "/bin/claude".into()),
        ),
        (
            "unknown agent",
            Box::new(|v| v["agents"]["quokka"] = v["agents"]["claude"].clone()),
        ),
        (
            "missing agent",
            Box::new(|v| {
                v["agents"].as_object_mut().unwrap().remove("kiro");
            }),
        ),
        (
            "name with a slash",
            Box::new(|v| {
                v["agents"]["codex"]["detection"]["names"] = serde_json::json!(["bin/codex"])
            }),
        ),
        (
            "relative fallback",
            Box::new(|v| {
                v["agents"]["codex"]["detection"]["fallbackPaths"]["linux"] =
                    serde_json::json!(["codex"])
            }),
        ),
        (
            "parent folder",
            Box::new(|v| {
                v["agents"]["codex"]["detection"]["fallbackPaths"]["linux"] =
                    serde_json::json!(["/usr/../tmp/codex"])
            }),
        ),
        (
            "pattern without a group",
            Box::new(|v| v["agents"]["codex"]["detection"]["versionPattern"] = "[0-9.]+".into()),
        ),
        (
            "minimum above max tested",
            Box::new(|v| v["agents"]["codex"]["bands"][0]["minCliVersion"] = "9.0.0".into()),
        ),
        (
            "version that is not semver",
            Box::new(|v| {
                v["agents"]["codex"]["bands"][0]["blockedCliVersions"] =
                    serde_json::json!(["latest"])
            }),
        ),
        (
            "two bands for one adapter",
            Box::new(|v| {
                let band = v["agents"]["kiro"]["bands"][0].clone();
                v["agents"]["kiro"]["bands"]
                    .as_array_mut()
                    .unwrap()
                    .push(band);
            }),
        ),
        (
            "display text too long",
            Box::new(|v| {
                v["agents"]["kiro"]["display"]["installCommand"]["linux"] = "x".repeat(257).into()
            }),
        ),
        (
            "no update arguments",
            Box::new(|v| v["agents"]["kiro"]["update"]["arguments"] = serde_json::json!([])),
        ),
        (
            "no version arguments",
            Box::new(|v| {
                v["agents"]["kiro"]["detection"]["versionArguments"] = serde_json::json!([])
            }),
        ),
    ];
    assert!(parse(&baseline_json()).is_ok());
    for (case, change) in refused {
        let mut value = baseline_json();
        change(&mut value);
        assert!(parse(&value).is_err(), "{case}");
    }
}

fn publish_next(
    catalog: &Catalog,
    revision: CatalogRevision,
    source: CatalogSource,
    members: CatalogMembers,
    state: OverrideState,
) -> SnapshotId {
    let mut expected = catalog.current().id().next();
    loop {
        match catalog.publish(expected, revision, source, members.clone(), state.clone()) {
            Ok(id) => return id,
            Err(stale) => expected = stale.current,
        }
    }
}

#[test]
fn spec_catalog_001_readers_share_snapshot() {
    let catalog = baseline().unwrap();
    let held = catalog.current();
    let admitted = {
        let admission = catalog.admission();
        assert!(std::ptr::eq(admission.snapshot(), held.as_ref()));
        admission.snapshot().id()
    };
    assert!(std::sync::Arc::ptr_eq(&held, &catalog.current()));
    assert_eq!(admitted, held.id());
    let revision = held.revision();
    let id = publish_next(
        &catalog,
        CatalogRevision::new(revision.get() + 1).unwrap(),
        CatalogSource::Baseline,
        members(),
        OverrideState::None,
    );
    assert_eq!(held.id(), admitted);
    assert_eq!(held.revision(), revision);
    let after = catalog.current();
    assert_eq!(after.id(), id);
    assert_eq!(after.revision().get(), revision.get() + 1);
    assert!(!std::sync::Arc::ptr_eq(&held, &after));
}

#[test]
fn a_publish_under_a_stale_id_changes_nothing() {
    let catalog = baseline().unwrap();
    let stale = catalog.publish(
        SnapshotId::FIRST,
        CatalogRevision::new(2).unwrap(),
        CatalogSource::Baseline,
        members(),
        OverrideState::None,
    );
    assert_eq!(
        stale,
        Err(nessa_catalog::application::StalePublish {
            current: SnapshotId::FIRST.next()
        })
    );
    assert_eq!(catalog.current().id(), SnapshotId::FIRST);
}

#[test]
fn a_publish_waits_for_an_admission_and_completes_once_it_is_dropped() {
    let catalog = baseline().unwrap();
    let admission = catalog.admission();
    assert_eq!(admission.snapshot().id(), SnapshotId::FIRST);
    let (done, published) = mpsc::channel();
    let publisher = catalog.clone();
    let revision = CatalogRevision::new(2).unwrap();
    let handle = thread::spawn(move || {
        done.send(publish_next(
            &publisher,
            revision,
            CatalogSource::Baseline,
            members(),
            OverrideState::None,
        ))
        .unwrap();
    });
    assert!(published.recv_timeout(Duration::from_millis(200)).is_err());
    assert_eq!(catalog.current().id(), SnapshotId::FIRST);
    drop(admission);
    assert_eq!(
        published.recv_timeout(Duration::from_secs(5)).unwrap(),
        SnapshotId::FIRST.next()
    );
    handle.join().unwrap();
    assert_eq!(catalog.current().id(), SnapshotId::FIRST.next());
    assert_eq!(catalog.admission().snapshot().revision(), revision);
}

#[test]
fn a_publish_completes_while_an_admitted_process_runs_after_its_admission_was_dropped() {
    let catalog = baseline().unwrap();
    let admission = catalog.admission();
    let admitted_on = admission.snapshot().id();
    let process_running = admitted_on;
    drop(admission);
    let id = publish_next(
        &catalog,
        CatalogRevision::new(2).unwrap(),
        CatalogSource::Baseline,
        members(),
        OverrideState::None,
    );
    assert!(id > process_running);
}

#[tokio::test]
async fn every_publish_is_announced_with_its_new_snapshot_id() {
    let catalog = baseline().unwrap();
    let mut changes = catalog.changes();
    let id = publish_next(
        &catalog,
        CatalogRevision::new(1).unwrap(),
        CatalogSource::Baseline,
        members(),
        OverrideState::None,
    );
    changes.changed().await.unwrap();
    assert_eq!(*changes.borrow(), id);
}

#[test]
fn two_waiting_publishes_keep_the_waiting_admission_out_and_announce_the_highest_id_last() {
    for _ in 0..20 {
        two_waiting_publishes_round();
    }
}

fn two_waiting_publishes_round() {
    let catalog = baseline().unwrap();
    let changes = catalog.changes();
    let admission = catalog.admission();
    let (done, published) = mpsc::channel();
    let publishers: Vec<_> = (2..=3)
        .map(|revision| {
            let publisher = catalog.clone();
            let done = done.clone();
            thread::spawn(move || {
                let id = publish_next(
                    &publisher,
                    CatalogRevision::new(revision).unwrap(),
                    CatalogSource::Baseline,
                    members(),
                    OverrideState::None,
                );
                done.send(id).unwrap();
            })
        })
        .collect();
    thread::sleep(Duration::from_millis(100));
    let (admitted, admissions) = mpsc::channel();
    let reader = catalog.clone();
    let late = thread::spawn(move || {
        let admission = reader.admission();
        admitted.send(admission.snapshot().id()).unwrap();
    });
    assert!(admissions.recv_timeout(Duration::from_millis(200)).is_err());
    drop(admission);
    let mut ids = vec![
        published.recv_timeout(Duration::from_secs(5)).unwrap(),
        published.recv_timeout(Duration::from_secs(5)).unwrap(),
    ];
    ids.sort();
    let last = SnapshotId::FIRST.next().next();
    assert_eq!(ids, vec![SnapshotId::FIRST.next(), last]);
    assert!(admissions.recv_timeout(Duration::from_secs(5)).unwrap() > SnapshotId::FIRST);
    for publisher in publishers {
        publisher.join().unwrap();
    }
    late.join().unwrap();
    assert_eq!(*changes.borrow(), last);
    assert_eq!(catalog.current().id(), last);
}

fn recorded_versions(agent: &str) -> Vec<String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let clients: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("scripts/agents/mcp-clients.json")).unwrap(),
    )
    .unwrap();
    let mut versions: Vec<String> = clients["agents"][agent]["version"]
        .as_str()
        .map(str::to_owned)
        .into_iter()
        .collect();
    for entry in std::fs::read_dir(root.join("verification/agents/recordings")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if let Some(rest) = name
            .strip_prefix(&format!("{agent}-"))
            .and_then(|rest| rest.strip_suffix(".json"))
        {
            versions.push(rest.to_owned());
        }
    }
    versions
}

#[test]
fn spec_agent_008_every_direct_agents_newest_tested_version_was_recorded() {
    let catalog = baseline().unwrap();
    let snapshot = catalog.current();
    for agent in nessa_types::agents::vendors::ids().filter(|agent| {
        nessa_types::agents::vendors::compiled(*agent)
            .expect("compiled")
            .launch
            .bundled
            .is_none()
    }) {
        let rules = snapshot.runtimes().agent(agent).unwrap();
        let band = rules.band(&BandAdapter::Direct).unwrap();
        let tested = band.max_tested_cli_version.to_string();
        let recorded = recorded_versions(agent.name());
        assert!(
            recorded
                .iter()
                .any(|text| rules.detection.version(text).as_ref()
                    == Some(&band.max_tested_cli_version)),
            "{} is tested up to {tested}, but its recordings name only {recorded:?}: record it again",
            agent.name()
        );
    }
}

#[test]
fn spec_runupd_023_an_update_never_leaves_what_nessa_supports() {
    let catalog = baseline().unwrap();
    let snapshot = catalog.current();
    let arguments = |agent, version: Option<&str>| {
        let rules = snapshot.runtimes().agent(agent).unwrap();
        let band = &rules.bands[0];
        let version = version.map(|version| CliVersion::parse(version).unwrap());
        rules
            .update_arguments(band, version.as_ref())
            .map(|arguments| arguments.join(" "))
    };
    let tested = snapshot.runtimes().agent(AgentId::OPENCODE).unwrap().bands[0]
        .max_tested_cli_version
        .to_string();
    assert_eq!(
        arguments(AgentId::KIRO, Some("2.36.0")).as_deref(),
        Some("update")
    );
    assert_eq!(arguments(AgentId::KIRO, None).as_deref(), Some("update"));
    assert_eq!(
        arguments(AgentId::OPENCODE, Some("1.0.0")),
        Some(format!("upgrade {tested}"))
    );
    assert_eq!(arguments(AgentId::OPENCODE, Some(&tested)), None);
    assert_eq!(arguments(AgentId::OPENCODE, Some("99.0.0")), None);
    assert_eq!(arguments(AgentId::OPENCODE, None), None);
}
