use super::{adds, listed, private_namespace, recorded, service, write_override};
use nessa_acp::vendors::discovery::read_model_choices;
use nessa_acp::vendors::{approval_modes, with_image_defaults};
use nessa_agent_domain::common::value_objects::ImageMediaType;
use nessa_agent_launch::spec::EgressProvider;
use nessa_agent_ports::agent_execution::providers::ApprovalMode;
use nessa_agent_ports::dto::ModelMetadataDto;
use nessa_agent_ports::model_catalog::ModelChoices;
use nessa_agent_ports::model_metadata_json::CatalogDocument;
use nessa_catalog::application::{CatalogChangeCause, CatalogReader, CatalogService};
use nessa_catalog::infrastructure::{PriceFiles, StampRefused, TurnPriceStamps};
use nessa_types::agents::{AgentId, AgentRegistry};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

fn session(rows: Value) -> Value {
    json!({"models":null,"configOptions":[{"category":"model","id":"model","type":"select","options":rows}]})
}

fn claude_list(rows: Value) -> Value {
    json!(rows
        .as_array()
        .unwrap()
        .iter()
        .map(|row| json!({
            "value":row[0],"resolvedModel":row[1],
            "supportedEffortLevels":["low","medium","high","xhigh","max"],
            "supportsFastMode":row[2]
        }))
        .collect::<Vec<_>>())
}

#[test]
fn spec_catalog_016_advertised_choices() {
    let options = session(json!([
        {"value":"default","name":"Default"},
        {"value":"fable","name":"Fable 5.9"},
        {"value":"opus[1m]","name":"Opus 5.9"},
        {"value":"again","name":"Opus 5.9 again"},
        {"value":"haiku","name":"Haiku 5.9"},
        {"value":"elsewhere","name":"Opus 5.9"},
        {"value":"same","name":"A"},{"value":"same","name":"B"},
        {"value":"bad","name":"Other"},{"value":"long","name":"x".repeat(257)}
    ]));
    let native = claude_list(json!([
        ["default", "claude-opus-5-9", false],
        ["fable", "claude-fable-5-9", true],
        ["opus[1m]", "claude-opus-5-9[1m]", false],
        ["again", "claude-opus-5-9", false],
        ["elsewhere", "us.anthropic.claude-opus-5-9", false],
        ["same", "claude-same", false],
        ["bad", "claude-bad id", false],
        ["long", "claude-long", false]
    ]));
    let result = read_model_choices(AgentId::CLAUDE, &options, true, Some(&native)).unwrap();
    let listed: Vec<_> = result
        .models()
        .iter()
        .map(|m| (m.model_id.as_str(), m.display_name.as_str(), m.fast_mode))
        .collect();
    assert_eq!(
        listed,
        [
            ("claude-fable-5-9", "Claude Fable 5.9", true),
            ("claude-opus-5-9", "Claude Opus 5.9", false),
        ]
    );
    assert!(result.models().iter().all(|m| {
        !m.input.image
            && m.image_input.is_none()
            && m.reasoning.as_ref().unwrap().effort_levels
                == ["low", "medium", "high", "xhigh", "max"]
    }));
    let duplicate =
        json!({"configOptions":[options["configOptions"][0],options["configOptions"][0]]});
    assert!(read_model_choices(AgentId::CLAUDE, &duplicate, true, Some(&native)).is_none());
}

#[test]
fn spec_catalog_037_claude_choices_need_the_exact_id() {
    let rows = session(json!([{"value":"fable","name":"Fable 5.9"}]));
    for native in [
        None,
        Some(json!(null)),
        Some(json!([{"value":"fable"}])),
        Some(json!([{"value":"opus","resolvedModel":"claude-opus-5-9"}])),
    ] {
        let choices = read_model_choices(AgentId::CLAUDE, &rows, true, native.as_ref()).unwrap();
        assert!(choices.models().is_empty(), "{native:?}");
    }
    let malformed = json!([{"value":"fable","resolvedModel":"claude-fable-5-9",
        "supportedEffortLevels":["high","high"]}]);
    let choices = read_model_choices(AgentId::CLAUDE, &rows, true, Some(&malformed)).unwrap();
    assert_eq!(choices.models()[0].reasoning, None);
}

#[test]
fn spec_catalog_037_a_new_claude_model_joins_the_list_once() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    let anthropic = |service: &CatalogService| -> Vec<ModelMetadataDto> {
        let models = service.catalog().current().models().models();
        models
            .into_iter()
            .filter(|m| m.provider == "anthropic")
            .collect()
    };
    let compiled = anthropic(&service);
    let rows = session(json!([
        {"value":"opus","name":"Opus 5.9"},{"value":"fable","name":"Fable 5.2"}
    ]));
    let native = claude_list(json!([
        ["opus", "claude-opus-5-9", false],
        ["fable", "claude-fable-5-2", true]
    ]));
    service
        .replace_choices(
            AgentId::CLAUDE,
            read_model_choices(AgentId::CLAUDE, &rows, true, Some(&native)),
        )
        .unwrap();
    let now = anthropic(&service);
    assert_eq!(now[..compiled.len()], compiled);
    let added: Vec<_> = now[compiled.len()..]
        .iter()
        .map(|m| (m.model_id.as_str(), m.display_name.as_str()))
        .collect();
    assert_eq!(added, [("claude-opus-5-9", "Claude Opus 5.9")]);
    let current = service.catalog().current();
    assert!(now
        .iter()
        .all(|m| current.offered("anthropic", &m.model_id)));
    assert!(current
        .members()
        .configured_models()
        .select("anthropic", "claude-opus-5-9")
        .is_err());
    assert_eq!(
        approval_modes(AgentId::CLAUDE, "claude-opus-5-9")
            .iter()
            .map(|choice| choice.id)
            .collect::<Vec<_>>(),
        [ApprovalMode::Ask, ApprovalMode::Full]
    );
}

fn codex(id: &str, images: bool, native: Option<&Value>) -> ModelChoices {
    read_model_choices(
        AgentId::CODEX,
        &session(json!([{"value":id,"name":"New choice"}])),
        images,
        native,
    )
    .unwrap()
}

#[test]
fn spec_catalog_016_modality_evidence() {
    let native = json!({"data":[{"model":"new","inputModalities":["text","image"]},{"model":"text","inputModalities":["text"]}]});
    for (id, images, reply, expected) in [
        ("new", true, Some(&native), true),
        ("new", false, Some(&native), false),
        ("new", true, None, false),
        ("text", true, Some(&native), false),
        ("missing", true, Some(&native), false),
    ] {
        let result = codex(id, images, reply);
        let row = &result.models()[0];
        assert_eq!(row.input.image, expected);
        assert_eq!(
            (row.max_context_window_tokens, row.max_output_tokens),
            (200_000, 64_000)
        );
        assert!(!row.fast_mode && row.reasoning.is_none());
    }
}

fn codex_list(ids: &[&str]) -> ModelChoices {
    let rows: Vec<Value> = ids.iter().map(|id| json!({"value":id,"name":id})).collect();
    read_model_choices(AgentId::CODEX, &session(json!(rows)), true, None).unwrap()
}

fn compiled_openai(service: &CatalogService) -> Vec<String> {
    service
        .catalog()
        .current()
        .members()
        .configured_models()
        .models()
        .into_iter()
        .filter(|m| m.provider == "openai")
        .map(|m| m.model_id)
        .collect()
}

#[test]
fn spec_catalog_018_the_picker_hides_what_codex_does_not_offer() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    let offered = |id: &str| service.catalog().current().offered("openai", id);
    let compiled = compiled_openai(&service);
    assert!(compiled.iter().any(|id| id == "gpt-6-astra"));

    service
        .replace_choices(AgentId::CODEX, Some(codex_list(&["gpt-5.6-terra", "new"])))
        .unwrap();
    assert!(!offered("gpt-6-astra") && offered("gpt-5.6-terra") && offered("new"));
    assert!(service
        .catalog()
        .current()
        .models()
        .select("openai", "gpt-6-astra")
        .is_ok());
    assert!(service
        .catalog()
        .current()
        .offered("anthropic", "claude-opus-5"));

    write_override(ns.path(), &adds("added"));
    service.refresh().unwrap();
    assert!(offered("added") && !offered("gpt-6-astra"));

    service
        .replace_choices(AgentId::CODEX, Some(codex_list(&[])))
        .unwrap();
    assert!(offered("gpt-6-astra"));

    service
        .replace_choices(AgentId::CODEX, Some(codex_list(&["gpt-5.6-terra"])))
        .unwrap();
    assert!(!offered("gpt-6-astra"));
    service.replace_choices(AgentId::CODEX, None).unwrap();
    assert!(compiled.iter().all(|id| offered(id)));
}

#[test]
fn spec_catalog_018_a_dropped_row_hides_nothing() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    for rows in [
        json!([{"value":"gpt-5.6-terra","name":"Terra"},{"value":"gpt-6-astra","name":" "}]),
        json!([
            {"value":"gpt-5.6-terra","name":"Terra"},
            {"value":"gpt-6-astra","name":"Astra"},
            {"value":"gpt-6-astra","name":"Astra"}
        ]),
    ] {
        let choices = read_model_choices(AgentId::CODEX, &session(rows), true, None).unwrap();
        assert!(!choices.is_whole_list());
        service
            .replace_choices(AgentId::CODEX, Some(choices))
            .unwrap();
        assert!(service.catalog().current().offered("openai", "gpt-6-astra"));
    }
}

#[test]
fn spec_catalog_034_a_custom_provider_offers_only_its_own_ids() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    let compiled = compiled_openai(&service);
    let bedrock = json!({"models":null,"configOptions":[{"category":"model","id":"model","type":"select",
        "currentValue":"global.openai.gpt-6.2-astra","options":[
        {"value":"global.openai.gpt-6.2-astra","name":"global.openai.gpt-6.2-astra"},
        {"value":"global.openai.gpt-6-astra","name":"GPT-6-Astra"},
        {"value":"us.openai.gpt-6-astra","name":"GPT-6-Astra"}
    ]}]});
    let choices = read_model_choices(AgentId::CODEX, &bedrock, true, None).unwrap();
    assert_eq!(choices.current(), Some("global.openai.gpt-6.2-astra"));
    service
        .replace_choices(AgentId::CODEX, Some(choices))
        .unwrap();
    let current = service.catalog().current();
    assert!(compiled
        .iter()
        .filter(|id| *id != "gpt-6-astra")
        .all(|id| !current.offered("openai", id)));
    assert!(current.offered("openai", "global.openai.gpt-6.2-astra"));
    assert!(current
        .models()
        .select("openai", "global.openai.gpt-6.2-astra")
        .is_ok());
    assert_eq!(
        current.account_default(AgentId::CODEX),
        Some("global.openai.gpt-6.2-astra")
    );
    assert_eq!(current.account_default(AgentId::CLAUDE), None);

    let unlisted = json!({"models":null,"configOptions":[{"category":"model","id":"model","type":"select",
        "currentValue":"elsewhere","options":[{"value":"global.openai.gpt-6-astra","name":"GPT-6-Astra"}]}]});
    let choices = read_model_choices(AgentId::CODEX, &unlisted, true, None).unwrap();
    assert_eq!(choices.current(), None);
    service
        .replace_choices(AgentId::CODEX, Some(choices))
        .unwrap();
    assert_eq!(
        service.catalog().current().account_default(AgentId::CODEX),
        None
    );
}

#[test]
fn spec_catalog_035_a_provider_id_offers_its_catalog_model() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    let bedrock = json!({"models":null,"configOptions":[{"category":"model","id":"model","type":"select",
        "currentValue":"us.openai.gpt-6-astra","options":[
        {"value":"us.openai.gpt-6-astra","name":"GPT-6-Astra (US)"},
        {"value":"global.openai.gpt-6-astra","name":"GPT-6-Astra (Global)"},
        {"value":"us.openai.gpt-5.6-luna","name":"GPT-5.6 Luna (US)"}
    ]}]});
    let choices = read_model_choices(AgentId::CODEX, &bedrock, true, None).unwrap();
    service
        .replace_choices(AgentId::CODEX, Some(choices))
        .unwrap();
    let current = service.catalog().current();
    assert!(current.offered("openai", "gpt-6-astra"));
    assert!(current.offered("openai", "gpt-5.6-luna"));
    assert!(!current.offered("openai", "gpt-5.6-sol"));
    assert_eq!(
        current.served_ids("openai"),
        BTreeMap::from([
            (
                "gpt-5.6-luna".to_owned(),
                "us.openai.gpt-5.6-luna".to_owned()
            ),
            (
                "gpt-6-astra".to_owned(),
                "global.openai.gpt-6-astra".to_owned()
            ),
        ])
    );
    assert!(current.served_ids("anthropic").is_empty());
    let ids: Vec<_> = current
        .models()
        .models()
        .into_iter()
        .filter(|m| m.provider == "openai")
        .map(|m| m.model_id)
        .collect();
    assert!(!ids.iter().any(|id| id.contains(".openai.")), "{ids:?}");
    assert_eq!(current.account_default(AgentId::CODEX), Some("gpt-6-astra"));
    assert_eq!(
        current
            .models()
            .select("openai", "gpt-6-astra")
            .unwrap()
            .display_name,
        "GPT-6 Astra"
    );
}

#[test]
fn spec_catalog_034_the_account_model_is_kept_when_the_list_is_full() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    let rows: Vec<Value> = (0..256)
        .map(|n| json!({"value": format!("global.openai.model-{n:03}"), "name": format!("Model {n}")}))
        .collect();
    let last = "global.openai.model-255";
    let full = json!({"models":null,"configOptions":[{"category":"model","id":"model","type":"select",
        "currentValue":last,"options":rows}]});
    let choices = read_model_choices(AgentId::CODEX, &full, true, None).unwrap();
    assert_eq!(choices.current(), Some(last));
    service
        .replace_choices(AgentId::CODEX, Some(choices))
        .unwrap();
    let current = service.catalog().current();
    assert_eq!(current.account_default(AgentId::CODEX), Some(last));
    assert!(current.models().select("openai", last).is_ok());
    let openai = current
        .models()
        .models()
        .into_iter()
        .filter(|m| m.provider == "openai")
        .count();
    assert!(openai <= 256, "{openai}");
}

#[test]
fn spec_catalog_035_a_partial_list_still_sends_the_provider_id() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    let rows = json!([
        {"value":"us.openai.gpt-6-astra","name":"GPT-6-Astra (US)"},
        {"value":"global.openai.gpt-6-astra","name":"GPT-6-Astra (Global)"},
        {"value":"global.openai.gpt-5.6-sol","name":" "}
    ]);
    let choices = read_model_choices(AgentId::CODEX, &session(rows), true, None).unwrap();
    assert!(!choices.is_whole_list());
    service
        .replace_choices(AgentId::CODEX, Some(choices))
        .unwrap();
    let current = service.catalog().current();
    assert_eq!(
        current
            .served_ids("openai")
            .get("gpt-6-astra")
            .map(String::as_str),
        Some("global.openai.gpt-6-astra")
    );
    assert!(current.offered("openai", "gpt-5.6-sol"));
    assert!(current
        .models()
        .select("openai", "us.openai.gpt-6-astra")
        .is_err());
}

#[test]
fn spec_catalog_016_text_only_evidence_narrows_only_the_served_alias() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    let rows = json!([
        {"value":"us.openai.gpt-6-astra","name":"GPT-6-Astra (US)"},
        {"value":"global.openai.gpt-6-astra","name":"GPT-6-Astra (Global)"}
    ]);
    for (text_only, image) in [
        ("us.openai.gpt-6-astra", true),
        ("global.openai.gpt-6-astra", false),
    ] {
        let native = json!({"data":[{"model":text_only,"inputModalities":["text"]}]});
        let choices =
            read_model_choices(AgentId::CODEX, &session(rows.clone()), true, Some(&native))
                .unwrap();
        service
            .replace_choices(AgentId::CODEX, Some(choices))
            .unwrap();
        let current = service.catalog().current();
        let model = current.models().select("openai", "gpt-6-astra").unwrap();
        assert_eq!(model.input.image, image, "{text_only}");
    }
}

#[test]
fn spec_catalog_035_provider_ids_are_unique() {
    let catalog = |models: Value| {
        CatalogDocument::parse(
            json!({"verifiedOn":"2026-09-29","models":models})
                .to_string()
                .as_bytes(),
        )
        .unwrap()
        .catalog(Arc::new(AgentRegistry::compiled()))
    };
    let model = |id: &str, aliases: &[&str]| {
        json!({"provider":"openai","modelId":id,"displayName":id,
            "input":{"text":true,"image":false,"audio":false},
            "output":{"text":true,"image":false,"audio":false},
            "toolUse":true,"reasoning":null,"fastMode":false,
            "maxContextWindowTokens":1000,"maxOutputTokens":100,
            "knowledgeCutoff":"2026-01","documentationUrl":"https://example.com",
            "providerIds":aliases})
    };
    assert!(catalog(json!([model("a", &["x.a"]), model("b", &["x.b"])])).is_ok());
    assert!(catalog(json!([model("a", &["x"]), model("b", &["x"])])).is_err());
    assert!(catalog(json!([model("a", &["b"]), model("b", &[])])).is_err());
    assert!(catalog(json!([model("a", &["a"])])).is_err());
    assert!(catalog(json!([model("a", &["x", "x"])])).is_err());
    assert!(catalog(json!([model("a", &["has space"])])).is_err());
}

#[test]
fn spec_catalog_038_an_older_claude_model_is_unlisted_and_still_runs() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    let mut rows = session(json!([
        {"value":"default","name":"Default"},{"value":"fable","name":"Fable 5.2"}
    ]));
    rows["configOptions"][0]["currentValue"] = json!("default");
    let native = claude_list(json!([
        ["default", "claude-fable-5-2", true],
        ["fable", "claude-fable-5-2", true]
    ]));
    let read = |native: Option<&Value>| read_model_choices(AgentId::CLAUDE, &rows, true, native);
    let state = |id: &str| {
        let current = service.catalog().current();
        (
            current.unlisted("anthropic", id),
            current.offered("anthropic", id),
            current.models().select("anthropic", id).is_ok(),
        )
    };
    service
        .replace_choices(AgentId::CLAUDE, read(Some(&native)))
        .unwrap();
    assert_eq!(state("claude-fable-5-2"), (false, true, true));
    assert_eq!(state("claude-fable-5-1"), (true, true, true));
    assert!(!service
        .catalog()
        .current()
        .unlisted("openai", "gpt-6-astra"));
    assert_eq!(
        service.catalog().current().account_default(AgentId::CLAUDE),
        Some("claude-fable-5-2")
    );

    for failed in [read(None), None] {
        service.replace_choices(AgentId::CLAUDE, failed).unwrap();
        assert_eq!(state("claude-fable-5-1"), (false, true, true));
    }
}

#[test]
fn spec_catalog_038_a_claude_row_without_an_id_unlists_nothing() {
    let rows = session(json!([
        {"value":"fable","name":"Fable 5.2"},{"value":"opus","name":"Opus 5.9"}
    ]));
    let native = claude_list(json!([["fable", "claude-fable-5-2", true]]));
    let choices = read_model_choices(AgentId::CLAUDE, &rows, true, Some(&native)).unwrap();
    assert_eq!(choices.models().len(), 1);
    assert!(!choices.is_lineup() && !choices.is_whole_list());
}

#[test]
fn spec_catalog_017_refresh_discovery() {
    let ns = private_namespace();
    let audit = recorded();
    let service = service(ns.path(), audit.clone());
    let before = service.catalog().current();
    let agent = AgentId::CODEX;
    let native = json!({"data":[{"model":"new","inputModalities":["text","image"]}]});
    let choices = codex("new", true, Some(&native));
    let mut changes = service.catalog().changes();
    let first = service
        .replace_choices(agent, Some(choices.clone()))
        .unwrap();
    let first = first.unwrap();
    assert_eq!(first, *changes.borrow_and_update());
    assert_eq!(
        service.replace_choices(agent, Some(choices.clone())),
        Ok(None)
    );
    let current = service.catalog().current();
    assert!(current
        .members()
        .configured_models()
        .select("openai", "new")
        .is_err());
    assert_eq!(current.prices().digest(), before.prices().digest());
    let stamps = TurnPriceStamps::new(
        Arc::new(service.catalog().clone()),
        PriceFiles::in_namespace(ns.path()),
    );
    assert!(matches!(
        stamps.stamp(EgressProvider::Openai, "new"),
        Err(StampRefused::ModelUnpriced)
    ));
    assert!(
        current
            .models()
            .select("openai", "new")
            .unwrap()
            .input
            .image
    );
    let record = audit.records.lock().unwrap().last().unwrap().clone();
    assert_eq!(record.cause, CatalogChangeCause::ModelDiscovery(agent));
    assert_eq!(record.agent, Some(agent));
    assert_eq!(record.snapshot_before, Some(before.id()));
    assert_eq!(record.snapshot_after, Some(first));
    write_override(ns.path(), &adds("new"));
    service.refresh().unwrap();
    let explicit = service.catalog().current();
    assert!(explicit.added_by_override("openai", "new"));
    assert!(explicit
        .members()
        .configured_models()
        .select("openai", "new")
        .is_ok());
    assert!(
        !explicit
            .models()
            .select("openai", "new")
            .unwrap()
            .input
            .image
    );
    assert_ne!(explicit.prices().digest(), before.prices().digest());
    service.replace_choices(agent, None).unwrap();
    assert!(listed(&service, "new"));
}

#[test]
fn spec_catalog_017_offline_fallback() {
    let ns = private_namespace();
    let audit = recorded();
    let service = service(ns.path(), audit.clone());
    let agent = AgentId::CODEX;
    let baseline = service.catalog().current();
    let update = |id| service.replace_choices(agent, Some(codex(id, true, None)));
    let compiled = compiled_openai(&service);
    let every: Vec<&str> = compiled.iter().map(String::as_str).collect();
    assert_eq!(
        service.replace_choices(agent, Some(codex_list(&every))),
        Ok(None)
    );
    assert!(baseline
        .members()
        .same_as(service.catalog().current().members()));
    let negative = json!({"data":[{"model":"gpt-6-astra","inputModalities":["text"]}]});
    service
        .replace_choices(agent, Some(codex("gpt-6-astra", true, Some(&negative))))
        .unwrap();
    assert!(
        !service
            .catalog()
            .current()
            .models()
            .select("openai", "gpt-6-astra")
            .unwrap()
            .input
            .image
    );
    assert!(
        service
            .catalog()
            .current()
            .members()
            .configured_models()
            .select("openai", "gpt-6-astra")
            .unwrap()
            .input
            .image
    );
    update("gpt-6-astra").unwrap();
    assert!(
        service
            .catalog()
            .current()
            .models()
            .select("openai", "gpt-6-astra")
            .unwrap()
            .input
            .image
    );
    *audit.failing.lock().unwrap() = true;
    assert!(update("first").is_err());
    assert!(!listed(&service, "first"));
    *audit.failing.lock().unwrap() = false;
    update("first").unwrap();
    update("second").unwrap();
    assert!(!listed(&service, "first") && listed(&service, "second"));
    *audit.failing.lock().unwrap() = true;
    assert!(service.replace_choices(agent, None).is_err());
    assert!(listed(&service, "second"));
    *audit.failing.lock().unwrap() = false;
    service.replace_choices(agent, None).unwrap();
    assert!(baseline
        .members()
        .same_as(service.catalog().current().members()));
}

#[test]
fn spec_catalog_010_discovered_images_use_the_same_binding_limits() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    let native = json!({"data":[{"model":"new","inputModalities":["text","image"]}]});
    let agent = AgentId::CODEX;
    service
        .replace_choices(agent, Some(codex("new", true, Some(&native))))
        .unwrap();
    let current = service.catalog().current();
    let row = current.models().select("openai", "new").unwrap();
    let model = ModelMetadataDto::into_metadata(row, current.agents()).unwrap();
    let model = with_image_defaults(agent, model).unwrap();
    let limits = model.image_input().unwrap();
    assert_eq!(
        limits.media_types(),
        &[ImageMediaType::Png, ImageMediaType::Jpeg]
    );
    assert_eq!(limits.max_encoded_bytes(), 5_000_000);
    assert_eq!(limits.target_long_edge_px(), 2048);
    assert_eq!(
        approval_modes(agent, "new")
            .iter()
            .map(|mode| mode.id)
            .collect::<Vec<_>>(),
        [ApprovalMode::Ask, ApprovalMode::Full]
    );
}

#[test]
fn spec_catalog_017_a_replaced_choice_leaves_a_held_snapshot_alone() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    let agent = AgentId::CLAUDE;
    let advertised = |id: &str| {
        read_model_choices(
            agent,
            &session(json!([{"value":"fable","name":"Fable"}])),
            true,
            Some(&claude_list(json!([["fable", id, true]]))),
        )
        .unwrap()
    };
    let first = advertised("claude-fable-5-8");
    assert!(service
        .replace_choices(AgentId::CODEX, Some(first.clone()))
        .is_err());
    service.replace_choices(agent, Some(first)).unwrap();
    let held = service.catalog().current();
    service
        .replace_choices(agent, Some(advertised("claude-fable-5-9")))
        .unwrap();
    let current = service.catalog().current();
    let has = |snapshot: &nessa_catalog::application::CatalogSnapshot, id: &str| {
        snapshot.models().select("anthropic", id).is_ok()
    };
    assert!(has(&held, "claude-fable-5-8") && !has(&held, "claude-fable-5-9"));
    assert!(!has(&current, "claude-fable-5-8") && has(&current, "claude-fable-5-9"));
    assert!(current
        .models()
        .select("anthropic", "claude-fable-5-1")
        .unwrap()
        .image_input
        .is_some());
    assert!(read_model_choices(AgentId::OPENCODE, &session(json!([])), true, None).is_none());
    assert!(
        read_model_choices(agent, &session(json!(vec![Value::Null; 257])), true, None).is_none()
    );
}
