use super::{adds, listed, private_namespace, recorded, service, write_override};
use nessa_agent_launch::spec::EgressProvider;
use nessa_catalog::application::{CatalogChangeCause, CatalogReader, CatalogService};
use nessa_catalog::infrastructure::{PriceFiles, StampRefused, TurnPriceStamps};
use nessa_sdk::application::agent_execution::providers::ApprovalMode;
use nessa_sdk::application::dto::ModelMetadataDto;
use nessa_sdk::application::model_catalog::ModelChoices;
use nessa_sdk::domain::common::value_objects::ImageMediaType;
use nessa_sdk::infrastructure::acp::vendors::discovery::read_model_choices;
use nessa_sdk::infrastructure::acp::vendors::{approval_modes, with_image_defaults};
use nessa_sdk::infrastructure::model_metadata_json::CatalogDocument;
use nessa_types::agents::{AgentId, AgentRegistry};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

fn session(rows: Value) -> Value {
    json!({"models":null,"configOptions":[{"category":"model","id":"model","type":"select","options":rows}]})
}

#[test]
fn spec_catalog_016_advertised_choices() {
    let options = session(json!([
        {"value":"default","name":"Default"},
        {"value":"fable","name":"Fable 5.2"},
        {"value":"haiku","name":"Haiku 5.5"},
        {"value":"same","name":"A"},{"value":"same","name":"B"},
        {"value":"bad id","name":"Other"},{"value":"x","name":"x".repeat(257)}
    ]));
    let result = read_model_choices(AgentId::CLAUDE, &options, true, None).unwrap();
    let models = result.models();
    assert_eq!(models.len(), 2);
    assert_eq!(models[0].model_id, "fable");
    assert_eq!(models[0].display_name, "Fable 5.2");
    assert_eq!(models[1].model_id, "haiku");
    assert!(models
        .iter()
        .all(|m| !m.input.image && m.image_input.is_none()));
    let duplicate =
        json!({"configOptions":[options["configOptions"][0],options["configOptions"][0]]});
    assert!(read_model_choices(AgentId::CLAUDE, &duplicate, true, None).is_none());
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
fn spec_catalog_018_claude_aliases_hide_nothing() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    let aliases = read_model_choices(
        AgentId::CLAUDE,
        &session(json!([{"value":"fable","name":"Fable 5.2"}])),
        true,
        None,
    )
    .unwrap();
    assert!(!aliases.is_whole_list());
    service
        .replace_choices(AgentId::CLAUDE, Some(aliases))
        .unwrap();
    assert!(service
        .catalog()
        .current()
        .offered("anthropic", "claude-opus-5"));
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
        [ApprovalMode::Ask]
    );
}

#[test]
fn spec_catalog_017_an_alias_can_change_without_rewriting_history() {
    let ns = private_namespace();
    let service = service(ns.path(), recorded());
    let agent = AgentId::CLAUDE;
    let advertised = |id: &str, label: &str| {
        read_model_choices(
            agent,
            &session(json!([{"value":id,"name":label}])),
            true,
            None,
        )
        .unwrap()
    };
    let first = advertised("fable", "Fable 5.2");
    assert!(service
        .replace_choices(AgentId::CODEX, Some(first.clone()))
        .is_err());
    service.replace_choices(agent, Some(first)).unwrap();
    let held = service.catalog().current();
    let exact = "claude-fable-5-2[1m]";
    service
        .replace_choices(agent, Some(advertised(exact, "Fable 5.2")))
        .unwrap();
    let current = service.catalog().current();
    assert!(held.models().select("anthropic", "fable").is_ok());
    assert!(current.models().select("anthropic", "fable").is_err());
    assert_eq!(
        current
            .models()
            .select("anthropic", exact)
            .unwrap()
            .model_id,
        exact
    );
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
