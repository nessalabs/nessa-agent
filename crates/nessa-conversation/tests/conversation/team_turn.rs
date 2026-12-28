use super::{FactsError, TeamTurnFacts};
use crate::domain::ProfileId;
use nessa_agent_domain::agent_execution::executions::HostTurnFacts;
use nessa_agent_launch::protocol::{OriginKind, Payer, PayerKind, TurnAccounts, TurnPrices};
use nessa_auth_ports::{domain::GroupId, domain::PrincipalId};
use nessa_deployment_core::Revision;
use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::AgentId;

const ORIGINS: [OriginKind; 9] = [
    OriginKind::Person,
    OriginKind::Grant,
    OriginKind::Agent,
    OriginKind::Resumed,
    OriginKind::Continued,
    OriginKind::Event,
    OriginKind::AutoPick,
    OriginKind::App,
    OriginKind::Internal,
];

fn facts(payer: Payer, origin_kind: OriginKind) -> TeamTurnFacts {
    TeamTurnFacts {
        owning_team: GroupId::new("g_red").unwrap(),
        payer,
        accounts: TurnAccounts {
            organization: "org_1".into(),
            team: Some("g_red".into()),
            person: "p_ada".into(),
        },
        initiator: PrincipalId::new("p_ada").unwrap(),
        origin_kind,
        profile: ProfileId::new("pf_abcdefg234").unwrap(),
        profile_revision: Revision::new(7),
        agent: AgentId::CLAUDE,
        model: ConversationModelId::new("claude-sonnet-4-5").unwrap(),
        prices: prices(),
    }
}

fn prices() -> TurnPrices {
    TurnPrices {
        digest: "ab".repeat(32),
    }
}

fn red() -> Payer {
    Payer {
        kind: PayerKind::Team,
        group: "g_red".into(),
        fallback: false,
    }
}

fn organization() -> Payer {
    Payer {
        kind: PayerKind::Organization,
        group: "g_root".into(),
        fallback: true,
    }
}

#[test]
fn every_fact_reads_back_from_its_encoding() {
    for origin in ORIGINS {
        for payer in [red(), organization()] {
            let written = facts(payer, origin);
            assert_eq!(
                TeamTurnFacts::decode(&written.encode().unwrap()),
                Ok(written)
            );
        }
    }
}

#[test]
fn spec_tturn_003_successor_keeps_its_facts() {
    let predecessor = facts(red(), OriginKind::Person);
    let carried = HostTurnFacts::new(predecessor.encode().unwrap().as_bytes().to_vec()).unwrap();
    let recomputed_after_the_key_left = facts(organization(), OriginKind::Resumed);
    let successor = TeamTurnFacts::decode(&carried).unwrap();
    assert_eq!(successor, predecessor);
    assert_eq!(successor.origin_kind, OriginKind::Person);
    assert_ne!(successor, recomputed_after_the_key_left);
}

#[test]
fn an_encoding_with_a_field_too_many_or_a_bad_id_is_refused() {
    let written = String::from_utf8(
        facts(red(), OriginKind::Person)
            .encode()
            .unwrap()
            .as_bytes()
            .to_vec(),
    )
    .unwrap();
    let extra = written.replacen('{', r#"{"steeredBy":"p_bob","#, 1);
    let bad_profile = written.replace("pf_abcdefg234", "pf_ABC");
    let old_version = written.replace(r#""v":1"#, r#""v":2"#);
    let no_payer = written.replacen(r#""group":"g_red""#, r#""group":"""#, 1);
    for (text, refusal) in [
        (no_payer, FactsError::Invalid("payer group")),
        (extra, FactsError::Unreadable),
        (bad_profile, FactsError::Invalid("profile id")),
        (old_version, FactsError::Unreadable),
        ("[]".to_owned(), FactsError::Unreadable),
    ] {
        let facts = HostTurnFacts::new(text.into_bytes()).unwrap();
        assert_eq!(TeamTurnFacts::decode(&facts), Err(refusal));
    }
}

#[test]
fn a_profile_id_is_pf_and_ten_base32_letters() {
    assert!(ProfileId::new("pf_abcdefg234").is_some());
    for refused in [
        "",
        "pf_abcdefg23",
        "pf_abcdefg2345",
        "px_abcdefg234",
        "pf_abcdefg238",
        "pf_ABCDEFG234",
    ] {
        assert_eq!(ProfileId::new(refused), None);
    }
}

#[test]
fn facts_that_name_no_person_or_do_not_fit_are_never_written() {
    let mut nobody = facts(red(), OriginKind::Person);
    nobody.accounts.person = String::new();
    assert_eq!(nobody.encode(), Err(FactsError::Invalid("person account")));
    let mut unpriced = facts(red(), OriginKind::Person);
    unpriced.prices.digest = "AB".repeat(32);
    assert_eq!(unpriced.encode(), Err(FactsError::Invalid("price digest")));
    let mut huge = facts(red(), OriginKind::Person);
    huge.accounts.person = "\u{1}".repeat(200);
    huge.accounts.organization = "\u{1}".repeat(200);
    huge.payer.group = "\u{1}".repeat(200);
    huge.accounts.team = Some("\u{1}".repeat(200));
    assert!(matches!(
        huge.encode(),
        Err(FactsError::TooLarge | FactsError::Invalid(_))
    ));
}

#[test]
fn the_profile_id_rule_is_the_product_wire_pattern() {
    fn collect(value: &serde_json::Value, out: &mut std::collections::BTreeSet<String>) {
        match value {
            serde_json::Value::Object(map) => {
                if let Some(pattern) = map.get("pattern").and_then(|v| v.as_str()) {
                    if let Some(rest) = pattern.strip_prefix("^pf_") {
                        out.insert(rest.to_owned());
                    }
                }
                for child in map.values() {
                    collect(child, out);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    collect(item, out);
                }
            }
            _ => {}
        }
    }
    let wire: serde_json::Value =
        serde_json::from_str(nessa_product_values::schema::V1_JSON).unwrap();
    let mut patterns = std::collections::BTreeSet::new();
    collect(&wire, &mut patterns);
    assert_eq!(
        patterns,
        std::collections::BTreeSet::from(["[a-z2-7]{10}$".to_owned()])
    );
}

fn start(owner: &str, agent: AgentId) -> super::TeamTurnStart {
    super::TeamTurnStart {
        profile: crate::application::agent_profiles::AgentProfile {
            id: ProfileId::new("pf_abcdefg234").unwrap(),
            owner: GroupId::new("g_root").unwrap(),
            name: crate::application::agent_profiles::ProfileName::new("Everyone").unwrap(),
            agent,
            model: ConversationModelId::new("the-model").unwrap(),
            approval_mode: nessa_session_view::domain::ConversationApprovalMode::Ask,
            connectors: Default::default(),
        },
        revision: Revision::new(4),
        owner: GroupId::new(owner).unwrap(),
        root: GroupId::new("g_root").unwrap(),
    }
}

fn keyed(
    keys: &[(&str, nessa_agent_launch::spec::EgressProvider)],
) -> crate::application::model_accounts::ModelAccounts {
    keys.iter().fold(
        crate::application::model_accounts::ModelAccounts::empty(),
        |accounts, (group, provider)| {
            accounts.apply(
                &crate::application::model_accounts::ModelAccountChange::KeySet {
                    group: GroupId::new(*group).unwrap(),
                    provider: *provider,
                },
            )
        },
    )
}

fn decided(
    start: &super::TeamTurnStart,
    accounts: &crate::application::model_accounts::ModelAccounts,
) -> Result<TeamTurnFacts, super::StartRefusal> {
    start.facts(
        start.profile.agent,
        &start.profile.model,
        accounts,
        super::TurnBy {
            organization: &nessa_auth_ports::domain::OrganizationId::new("org_1").unwrap(),
            initiator: &PrincipalId::new("p_ada").unwrap(),
            origin_kind: OriginKind::Person,
        },
        prices(),
    )
}

#[test]
fn spec_tturn_002_a_team_turn_is_paid_by_its_team_then_the_organization() {
    use nessa_agent_launch::spec::EgressProvider::{Anthropic, Openai};
    let claude = start("g_red", AgentId::CLAUDE);
    let codex = start("g_red", AgentId::CODEX);
    let both = keyed(&[
        ("g_red", Anthropic),
        ("g_root", Anthropic),
        ("g_root", Openai),
    ]);
    assert_eq!(decided(&claude, &both).unwrap().payer, red());
    assert_eq!(decided(&codex, &both).unwrap().payer, organization());
    assert_eq!(
        decided(&codex, &keyed(&[("g_red", Anthropic)])),
        Err(super::StartRefusal::ModelAccountMissing)
    );
    assert_eq!(
        decided(&claude, &keyed(&[("g_blue", Anthropic)])),
        Err(super::StartRefusal::ModelAccountMissing)
    );
}

#[test]
fn spec_tturn_002_the_facts_name_the_profile_the_owner_and_the_initiator() {
    use nessa_agent_launch::spec::EgressProvider::Anthropic;
    let team = decided(
        &start("g_red", AgentId::CLAUDE),
        &keyed(&[("g_red", Anthropic)]),
    )
    .unwrap();
    assert_eq!(team.owning_team.as_str(), "g_red");
    assert_eq!(
        team.accounts,
        TurnAccounts {
            organization: "org_1".into(),
            team: Some("g_red".into()),
            person: "p_ada".into(),
        }
    );
    assert_eq!(team.profile.as_str(), "pf_abcdefg234");
    assert_eq!(team.profile_revision, Revision::new(4));
    assert_eq!(team.agent, AgentId::CLAUDE);
    assert_eq!(team.model.as_str(), "the-model");
    assert_eq!(team.prices, prices());
    let session = ConversationModelId::new("the-session-model").unwrap();
    let earlier = start("g_red", AgentId::CLAUDE)
        .facts(
            AgentId::CODEX,
            &session,
            &keyed(&[("g_root", nessa_agent_launch::spec::EgressProvider::Openai)]),
            super::TurnBy {
                organization: &nessa_auth_ports::domain::OrganizationId::new("org_1").unwrap(),
                initiator: &PrincipalId::new("p_ada").unwrap(),
                origin_kind: OriginKind::Continued,
            },
            prices(),
        )
        .unwrap();
    assert_eq!((earlier.agent, earlier.model), (AgentId::CODEX, session));
    assert_eq!(earlier.payer, organization());
    assert_eq!(team.origin_kind, OriginKind::Person);
    let root = decided(
        &start("g_root", AgentId::CLAUDE),
        &keyed(&[("g_root", Anthropic)]),
    )
    .unwrap();
    assert_eq!(root.accounts.team, None);
    assert_eq!(
        root.payer,
        Payer {
            kind: PayerKind::Organization,
            group: "g_root".into(),
            fallback: false,
        }
    );
    assert_eq!(TeamTurnFacts::decode(&team.encode().unwrap()), Ok(team));
}

#[test]
fn spec_tturn_001_a_turn_starts_only_on_its_profiles_agent_and_model() {
    let claude = start("g_red", AgentId::CLAUDE);
    let model = ConversationModelId::new("the-model").unwrap();
    let other = ConversationModelId::new("another-model").unwrap();
    assert!(claude.runs(Some(AgentId::CLAUDE), &model));
    assert!(!claude.runs(Some(AgentId::CLAUDE), &other));
    assert!(!claude.runs(Some(AgentId::CODEX), &model));
    assert!(!claude.runs(None, &model));
}

#[test]
fn spec_catalog_008_a_turn_the_table_does_not_price_is_refused_as_an_unavailable_model() {
    use crate::application::ConversationError;
    assert!(matches!(
        ConversationError::from(super::StampRefusal::ModelUnpriced),
        ConversationError::ModelUnavailable
    ));
    assert!(matches!(
        ConversationError::from(super::StampRefusal::Unwritten),
        ConversationError::Unavailable
    ));
    assert!(matches!(
        ConversationError::from(super::StartRefusal::ModelAccountMissing),
        ConversationError::ModelAccountMissing
    ));
}

#[test]
fn spec_catalog_008_the_payer_is_checked_before_a_turn_is_priced() {
    use nessa_agent_launch::spec::EgressProvider::{Anthropic, Openai};
    let codex = start("g_red", AgentId::CODEX);
    assert_eq!(
        codex.paid(AgentId::CODEX, &keyed(&[("g_red", Anthropic)])),
        Err(super::StartRefusal::ModelAccountMissing)
    );
    assert_eq!(
        codex.paid(AgentId::CODEX, &keyed(&[("g_root", Openai)])),
        Ok(Openai)
    );
}
