use nessa_sdk::domain::common::value_objects::TokenLimits;
use nessa_sdk::domain::common::value_objects::{
    Date,
    ImageMediaType::{self, Gif, Jpeg, Png},
    Url,
};
use nessa_sdk::domain::model_metadata::{
    aggregates::Catalog,
    entities::ModelMetadata,
    value_objects::ImageInputLimits,
    value_objects::ImageInputViolation,
    value_objects::Modalities,
    value_objects::ModelDescription,
    value_objects::ModelFeatures,
    value_objects::{EffortLevel, EffortLevels, OfferedEffortLevels},
    value_objects::{ModelKey, ModelProvider},
    MetadataError,
};

fn model(provider: ModelProvider, image: bool) -> ModelMetadata {
    model_that_reasons(provider, image, false)
}
fn model_that_reasons(provider: ModelProvider, image: bool, reasoning: bool) -> ModelMetadata {
    ModelMetadata::new(
        ModelKey::new(provider, "test-model".into()).unwrap(),
        ModelDescription::new(
            "Test model".into(),
            Date::new("2026-01".into()).unwrap(),
            Url::new("https://example.com/model").unwrap(),
        )
        .unwrap(),
        ModelFeatures::new(
            Modalities::new(true, image, false).unwrap(),
            Modalities::new(true, false, false).unwrap(),
            true,
            reasoning,
            false,
        ),
        TokenLimits::new(1000, 100).unwrap(),
    )
}
fn verified_on() -> Date {
    Date::new("2026-09-11".into()).unwrap()
}

/// Every provider's string form, named rather than derived from the enum.
///
/// These strings are a wire contract: a catalogue file on disk names its
/// provider with one of them, and a model already recorded against a
/// conversation is found again by it. Deriving the list from the enum would
/// make a renamed variant rename the contract silently, and the failure
/// would surface as a catalogue that no longer parses on somebody's machine.
#[test]
fn every_provider_round_trips_through_the_one_name_it_is_written_as() {
    for (provider, name) in [
        (
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
                .unwrap(),
            "openai",
        ),
        (
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "anthropic")
                .unwrap(),
            "anthropic",
        ),
        (
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "opencode")
                .unwrap(),
            "opencode",
        ),
        (
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "kiro").unwrap(),
            "kiro",
        ),
    ] {
        assert_eq!(provider.as_str(), name, "{provider:?}");
    }
    for agent in nessa_types::agents::AgentRegistry::compiled()
        .listed()
        .map(|entry| entry.descriptor())
    {
        let provider = ModelProvider::of(agent);
        assert_eq!(provider.as_str(), agent.catalog_provider, "{}", agent.name);
        assert_eq!(
            ModelProvider::listed(
                &nessa_types::agents::AgentRegistry::compiled(),
                agent.catalog_provider
            ),
            Ok(provider)
        );
    }
    // Opencode is the gateway, not the harness: a catalogue that named the
    // harness instead would be asking for a provider this domain has never
    // heard of, and must be told so rather than resolved to something near it.
    assert!(ModelProvider::listed(
        &nessa_types::agents::AgentRegistry::compiled(),
        "opencode-zen"
    )
    .is_err());
}

#[test]
fn model_identity_is_provider_scoped_and_preserves_exact_ids() {
    assert_ne!(
        model(
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
                .unwrap(),
            true
        )
        .key(),
        model(
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "anthropic")
                .unwrap(),
            true
        )
        .key()
    );
    for invalid in ["", " leading", "has space", "line\n", "control\0"] {
        assert!(
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), invalid)
                .is_err()
        );
        assert!(ModelKey::new(
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
                .unwrap(),
            invalid.into()
        )
        .is_err());
    }
    assert_ne!(
        ModelKey::new(
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
                .unwrap(),
            "Model".into()
        )
        .unwrap(),
        ModelKey::new(
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
                .unwrap(),
            "model".into()
        )
        .unwrap()
    );
}

#[test]
fn modality_sets_require_support_and_preserve_explicit_false_values() {
    assert!(Modalities::new(false, false, false).is_err());
    let audio = Modalities::new(false, false, true).unwrap();
    assert!(audio.audio());
    assert!(!audio.text());
    assert!(!audio.image());
    let features = ModelFeatures::new(audio, audio, false, false, false);
    assert!(!features.tool_use());
    assert!(!features.reasoning());
    assert!(!features.fast_mode());
    let features = ModelFeatures::new(audio, audio, false, true, true);
    assert!(features.reasoning());
    assert!(features.fast_mode());
}

#[test]
fn catalog_owns_the_uniqueness_boundary_and_requires_complete_verification_date() {
    assert!(matches!(
        Catalog::new(verified_on(), vec![]),
        Err(MetadataError::EmptyCatalog)
    ));
    assert!(matches!(
        Catalog::new(
            verified_on(),
            vec![
                model(
                    ModelProvider::listed(
                        &nessa_types::agents::AgentRegistry::compiled(),
                        "openai"
                    )
                    .unwrap(),
                    true
                ),
                model(
                    ModelProvider::listed(
                        &nessa_types::agents::AgentRegistry::compiled(),
                        "openai"
                    )
                    .unwrap(),
                    false
                )
            ]
        ),
        Err(MetadataError::Duplicate(_))
    ));
    assert!(Catalog::new(
        Date::new("2026-09".into()).unwrap(),
        vec![model(
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
                .unwrap(),
            true
        )]
    )
    .is_err());
    let catalog = Catalog::new(
        verified_on(),
        vec![
            model(
                ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
                    .unwrap(),
                true,
            ),
            model(
                ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "anthropic")
                    .unwrap(),
                false,
            ),
        ],
    )
    .unwrap();
    assert!(catalog
        .find(
            model(
                ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
                    .unwrap(),
                false
            )
            .key()
        )
        .unwrap()
        .features()
        .input()
        .image());
    assert!(!catalog
        .find(
            model(
                ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "anthropic")
                    .unwrap(),
                true
            )
            .key()
        )
        .unwrap()
        .features()
        .input()
        .image());
    assert!(catalog
        .find(
            &ModelKey::new(
                ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
                    .unwrap(),
                "missing".into()
            )
            .unwrap()
        )
        .is_none());
}

#[test]
fn descriptions_require_a_name_source_and_valid_date_without_inventing_precision() {
    assert!(ModelDescription::new(
        " ".into(),
        verified_on(),
        Url::new("https://example.com").unwrap()
    )
    .is_err());
    assert!(ModelDescription::new(
        "Model".into(),
        verified_on(),
        Url::new("http://example.com").unwrap()
    )
    .is_err());
    for invalid in [
        "2026-02-29",
        "1900-02-29",
        "2026-13",
        "0000-01",
        "2026-04-31",
    ] {
        assert!(Date::new(invalid.into()).is_err());
    }
    for valid in ["2000-02-29", "2024-02-29", "2026-06", "2026-09-11"] {
        assert_eq!(Date::new(valid.into()).unwrap().as_str(), valid);
    }
}

#[test]
fn separate_catalogs_keep_independent_model_facts() {
    let first = Catalog::new(
        verified_on(),
        vec![model(
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
                .unwrap(),
            true,
        )],
    )
    .unwrap();
    let second = Catalog::new(
        verified_on(),
        vec![model(
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
                .unwrap(),
            false,
        )],
    )
    .unwrap();
    assert!(first.models()[0].features().input().image());
    assert!(!second.models()[0].features().input().image());
}

#[test]
fn catalog_keeps_its_verification_date_and_reports_domain_failures() {
    let catalog = Catalog::new(
        verified_on(),
        vec![model(
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
                .unwrap(),
            false,
        )],
    )
    .unwrap();
    assert_eq!(catalog.verified_on(), &verified_on());
    let invalid_date = MetadataError::from(Date::new("2026-02-30".into()).unwrap_err());
    let invalid_url = MetadataError::from(Url::new("relative").unwrap_err());
    let cases = [
        (
            Modalities::new(false, false, false).unwrap_err(),
            "modalities: must support at least one modality",
        ),
        (
            MetadataError::from(TokenLimits::new(0, 1).unwrap_err()),
            "maximum context window: must be positive",
        ),
        (
            invalid_date,
            "expected a valid calendar date in YYYY-MM or YYYY-MM-DD format",
        ),
        (
            invalid_url,
            "invalid absolute URL: relative URL without a base",
        ),
        (
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "unknown")
                .unwrap_err(),
            "unsupported model provider: unknown",
        ),
        (
            Catalog::new(verified_on(), vec![]).unwrap_err(),
            "a model catalog must contain at least one model",
        ),
        (
            Catalog::new(
                verified_on(),
                vec![
                    model(
                        ModelProvider::listed(
                            &nessa_types::agents::AgentRegistry::compiled(),
                            "openai",
                        )
                        .unwrap(),
                        true,
                    ),
                    model(
                        ModelProvider::listed(
                            &nessa_types::agents::AgentRegistry::compiled(),
                            "openai",
                        )
                        .unwrap(),
                        false,
                    ),
                ],
            )
            .unwrap_err(),
            "duplicate model: openai/test-model",
        ),
    ];
    for (error, message) in cases {
        assert_eq!(error.to_string(), message);
    }
}

#[test]
fn model_description_preserves_human_and_provider_metadata() {
    let model = model(
        ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "anthropic")
            .unwrap(),
        true,
    );
    assert_eq!(model.description().display_name(), "Test model");
    assert_eq!(
        model.description().knowledge_cutoff().unwrap().as_str(),
        "2026-01"
    );
    assert_eq!(
        model.description().documentation_url().as_str(),
        "https://example.com/model"
    );
    assert_eq!(model.key().provider().as_str(), "anthropic");
}

#[test]
fn provider_names_parse_into_the_closed_provider_set() {
    assert_eq!(
        ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai")
            .unwrap()
            .as_str(),
        "openai"
    );
    assert_eq!(
        ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "anthropic")
            .unwrap()
            .as_str(),
        "anthropic"
    );
    assert_eq!(
        ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "gemini")
            .unwrap()
            .as_str(),
        "gemini"
    );
    assert!(
        ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "mistral").is_err()
    );
}

#[test]
fn image_input_limits_are_positive_consistent_and_derive_what_is_worth_sending() {
    let limits = ImageInputLimits::new(vec![Jpeg, Png], 5_000_000, 8000, 2000, 2576).unwrap();
    assert_eq!(limits.media_types(), [Jpeg, Png]);
    assert_eq!(limits.max_encoded_bytes(), 5_000_000);
    // Base64 turns three bytes into four characters.
    assert_eq!(limits.max_raw_bytes(), 3_750_000);
    assert_eq!(limits.max_edge_px(), 8000);
    // All the model sees, but never past the many-image ceiling a long
    // conversation reaches.
    assert_eq!(limits.target_long_edge_px(), 2000);
    let standard = ImageInputLimits::new(vec![Png], 5_000_000, 8000, 2000, 1568).unwrap();
    assert_eq!(standard.target_long_edge_px(), 1568);

    for invalid in [
        ImageInputLimits::new(vec![], 4, 1, 1, 1),
        ImageInputLimits::new(vec![Png, Jpeg, Png], 4, 1, 1, 1),
        ImageInputLimits::new(vec![Png], 0, 1, 1, 1),
        // Fewer than one base64 group would admit no byte at all.
        ImageInputLimits::new(vec![Png], 1, 1, 1, 1),
        ImageInputLimits::new(vec![Png], 3, 1, 1, 1),
        ImageInputLimits::new(vec![Png], 4, 0, 1, 1),
        ImageInputLimits::new(vec![Png], 4, 1, 0, 1),
        ImageInputLimits::new(vec![Png], 4, 1, 1, 0),
        ImageInputLimits::new(vec![Png], 4, 100, 101, 100),
        ImageInputLimits::new(vec![Png], 4, 100, 100, 101),
    ] {
        assert!(
            matches!(
                invalid,
                Err(MetadataError::Invalid {
                    field: "image input",
                    ..
                })
            ),
            "{invalid:?}"
        );
    }
}

#[test]
fn the_smallest_image_limit_still_admits_an_image() {
    let smallest = ImageInputLimits::new(vec![Png], ImageInputLimits::MIN_ENCODED_BYTES, 1, 1, 1);
    assert_eq!(smallest.unwrap().max_raw_bytes(), 3);
}

#[test]
fn an_image_is_checked_against_the_models_encodings_and_byte_limit() {
    // Eight base64 characters carry six bytes.
    let limits = ImageInputLimits::new(vec![Png, Jpeg], 8, 1, 1, 1).unwrap();
    assert_eq!(limits.check(Png, 6), Ok(()));
    assert_eq!(limits.check(Jpeg, 1), Ok(()));
    assert_eq!(
        limits.check(Png, 7),
        Err(ImageInputViolation::TooLarge {
            size: 7,
            max_bytes: 6
        })
    );
    // The encoding is named first: a smaller GIF would be refused as well.
    assert_eq!(
        limits.check(Gif, 7),
        Err(ImageInputViolation::MediaType(Gif))
    );
    // Each says which limit, in words a person can act on.
    assert_eq!(
        limits.check(Gif, 1).unwrap_err().to_string(),
        "the model does not accept image/gif"
    );
    assert_eq!(
        limits.check(Png, 7).unwrap_err().to_string(),
        "an image of 7 bytes exceeds the model's 6"
    );
}

#[test]
fn image_limits_require_the_image_input_modality() {
    let limits = ImageInputLimits::new(vec![ImageMediaType::Png], 4, 1, 1, 1).unwrap();
    let sees_images = model(
        ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "anthropic")
            .unwrap(),
        true,
    );
    assert_eq!(sees_images.image_input(), None);
    let recorded = sees_images.with_image_input(limits.clone()).unwrap();
    assert_eq!(recorded.image_input(), Some(&limits));
    assert!(matches!(
        model(
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "anthropic")
                .unwrap(),
            false
        )
        .with_image_input(limits),
        Err(MetadataError::Invalid {
            field: "image input",
            ..
        })
    ));
}

fn level(name: &str) -> EffortLevel {
    EffortLevel::new(name.into()).unwrap()
}

#[test]
fn effort_level_names_are_held_to_the_alphabet_providers_write_them_in() {
    for valid in ["low", "xhigh", "max", "none", "level-2", "extra_high", "a"] {
        assert_eq!(level(valid).as_str(), valid);
    }
    let longest = "a".repeat(EffortLevel::MAX_LEN);
    assert_eq!(level(&longest).as_str(), longest);
    for invalid in [
        String::new(),
        "a".repeat(EffortLevel::MAX_LEN + 1),
        "High".into(),
        "2high".into(),
        "-low".into(),
        "x high".into(),
        "low\n".into(),
        "haut\u{e9}".into(),
    ] {
        assert!(
            matches!(
                EffortLevel::new(invalid.clone()),
                Err(MetadataError::Invalid {
                    field: "reasoning effort",
                    ..
                })
            ),
            "{invalid:?}"
        );
    }
}

#[test]
fn effort_levels_keep_the_providers_order_and_refuse_none_or_a_repeat() {
    let levels = EffortLevels::new(vec![level("none"), level("max"), level("low")]).unwrap();
    // The provider's order, not any sorting of the names.
    assert_eq!(
        levels
            .levels()
            .iter()
            .map(EffortLevel::as_str)
            .collect::<Vec<_>>(),
        ["none", "max", "low"]
    );
    for invalid in [
        EffortLevels::new(vec![]),
        EffortLevels::new(vec![level("low"), level("high"), level("low")]),
    ] {
        assert!(
            matches!(
                invalid,
                Err(MetadataError::Invalid {
                    field: "reasoning effort",
                    ..
                })
            ),
            "{invalid:?}"
        );
    }
}

#[test]
fn effort_levels_require_reasoning() {
    let levels = EffortLevels::new(vec![level("low"), level("high")]).unwrap();
    let reasons = model_that_reasons(
        ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "anthropic")
            .unwrap(),
        false,
        true,
    );
    assert_eq!(reasons.effort_levels(), None);
    let recorded = reasons.with_effort_levels(levels.clone()).unwrap();
    assert_eq!(recorded.effort_levels(), Some(&levels));
    assert!(matches!(
        model(
            ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "anthropic")
                .unwrap(),
            false
        )
        .with_effort_levels(levels),
        Err(MetadataError::Invalid {
            field: "reasoning effort",
            ..
        })
    ));
}

#[test]
fn a_model_lists_at_most_sixteen_levels() {
    let named = |count: usize| {
        (0..count)
            .map(|index| level(&format!("level-{index}")))
            .collect::<Vec<_>>()
    };
    assert_eq!(EffortLevels::MAX_LEVELS, 16);
    assert_eq!(
        EffortLevels::new(named(EffortLevels::MAX_LEVELS))
            .unwrap()
            .levels()
            .len(),
        16
    );
    let refused = EffortLevels::new(named(EffortLevels::MAX_LEVELS + 1)).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "reasoning effort: must list at most 16 levels"
    );
    // A repeat is still found at the far end of the longest list.
    let mut repeated = named(EffortLevels::MAX_LEVELS - 1);
    repeated.push(level("level-0"));
    assert_eq!(
        EffortLevels::new(repeated).unwrap_err().to_string(),
        "reasoning effort: levels must not repeat"
    );
}

fn names(levels: &EffortLevels) -> Vec<&str> {
    levels.levels().iter().map(EffortLevel::as_str).collect()
}

fn catalogue(listed: &[&str]) -> EffortLevels {
    EffortLevels::new(listed.iter().map(|name| level(name)).collect()).unwrap()
}

#[test]
fn an_agent_narrows_the_catalogues_levels_and_never_widens_them() {
    let gpt = catalogue(&["none", "low", "medium", "high", "xhigh", "max"]);
    // codex-acp 1.12 on gpt-5.6-sol: no `none`, and an `ultra` past `max`.
    let offered = gpt.offered_by(["low", "medium", "high", "xhigh", "max", "ultra"]);
    assert_eq!(
        names(&gpt.restricted_to(offered).unwrap()),
        ["low", "medium", "high", "xhigh", "max"]
    );
    // claude-agent-acp: its own `default` is not a catalogue level.
    let opus = catalogue(&["low", "medium", "high", "xhigh", "max"]);
    let offered = opus.offered_by(["default", "low", "medium", "high", "xhigh", "max"]);
    assert_eq!(names(&opus.restricted_to(offered).unwrap()), names(&opus));
}

#[test]
fn offered_levels_keep_the_catalogues_order_whatever_the_agents() {
    let levels = catalogue(&["low", "medium", "high"]);
    let offered = levels.offered_by(["high", "low"]);
    assert_eq!(
        names(&levels.restricted_to(offered).unwrap()),
        ["low", "high"]
    );
}

#[test]
fn no_advertised_option_or_no_match_offers_no_level() {
    let levels = catalogue(&["low", "high"]);
    for advertised in [&[][..], &["ultra", "default"][..], &["LOW"][..]] {
        let offered = levels.offered_by(advertised.iter().copied());
        assert!(offered.is_empty(), "{advertised:?}");
        assert_eq!(levels.restricted_to(offered), None, "{advertised:?}");
    }
    assert!(OfferedEffortLevels::default().is_empty());
    assert_eq!(levels.restricted_to(OfferedEffortLevels::default()), None);
}

#[test]
fn every_one_of_sixteen_levels_can_be_offered() {
    let listed: Vec<String> = (0..EffortLevels::MAX_LEVELS)
        .map(|index| format!("level-{index}"))
        .collect();
    let levels = catalogue(&listed.iter().map(String::as_str).collect::<Vec<_>>());
    let offered = levels.offered_by(listed.iter().map(String::as_str));
    assert_eq!(levels.restricted_to(offered).unwrap(), levels);
    assert!(levels.contains(&level("level-15")));
    assert!(!levels.contains(&level("level-16")));
}

fn openai_model(id: &str) -> ModelMetadata {
    let template = model(
        ModelProvider::listed(&nessa_types::agents::AgentRegistry::compiled(), "openai").unwrap(),
        false,
    );
    ModelMetadata::new(
        ModelKey::new(template.key().provider(), id.into()).unwrap(),
        template.description().clone(),
        template.features(),
        template.limits(),
    )
}

#[test]
fn provider_ids_are_kept_in_order_and_refused_when_they_break_a_rule() {
    let ids = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    let kept = openai_model("gpt-x")
        .with_provider_ids(ids(&["global.openai.gpt-x", "us.openai.gpt-x"]))
        .unwrap();
    assert_eq!(
        kept.provider_ids(),
        ids(&["global.openai.gpt-x", "us.openai.gpt-x"])
    );
    assert!(openai_model("gpt-x").provider_ids().is_empty());
    let too_many: Vec<String> = (0..17).map(|n| format!("alias-{n}")).collect();
    for (ids, reason) in [
        (too_many, "at most 16"),
        (ids(&[""]), "each must be 1 to 128 visible ASCII characters"),
        (
            vec!["a".repeat(129)],
            "each must be 1 to 128 visible ASCII characters",
        ),
        (
            ids(&["has space"]),
            "each must be 1 to 128 visible ASCII characters",
        ),
        (
            ids(&["gpt-x"]),
            "each must be unique and differ from the model ID",
        ),
        (
            ids(&["alias", "alias"]),
            "each must be unique and differ from the model ID",
        ),
    ] {
        assert_eq!(
            openai_model("gpt-x").with_provider_ids(ids).err(),
            Some(MetadataError::Invalid {
                field: "provider ids",
                reason,
            })
        );
    }
}

#[test]
fn a_catalog_refuses_a_provider_id_that_names_two_models_or_another_models_own_id() {
    let with = |id: &str, aliases: &[&str]| {
        openai_model(id)
            .with_provider_ids(aliases.iter().map(|alias| (*alias).to_owned()).collect())
            .unwrap()
    };
    assert!(Catalog::new(
        verified_on(),
        vec![
            with("gpt-x", &["global.gpt-x"]),
            with("gpt-y", &["global.gpt-y"])
        ]
    )
    .is_ok());
    for models in [
        vec![with("gpt-x", &["gpt-y"]), openai_model("gpt-y")],
        vec![with("gpt-x", &["shared"]), with("gpt-y", &["shared"])],
    ] {
        assert!(matches!(
            Catalog::new(verified_on(), models),
            Err(MetadataError::Invalid {
                field: "provider ids",
                ..
            })
        ));
    }
}
