use super::{FactsError, TeamTurnFacts};
use crate::domain::ProfileId;
use nessa_agent_launch::protocol::{OriginKind, Payer, PayerKind, TurnAccounts};
use nessa_auth::domain::{GroupId, PrincipalId};
use nessa_deployment::application::Revision;
use nessa_protocol::agents::AgentId;
use nessa_protocol::conversation::domain::ConversationModelId;
use nessa_sdk::domain::agent_execution::executions::HostTurnFacts;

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
        agent: AgentId::Claude,
        model: ConversationModelId::new("claude-sonnet-4-5").unwrap(),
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
fn a_successor_reads_its_predecessors_facts_whatever_the_payer_would_be_now() {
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
    let wire = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../protocol/product/v1.json"),
    )
    .unwrap();
    let patterns: std::collections::BTreeSet<&str> = wire
        .lines()
        .filter_map(|line| line.trim().strip_prefix(r#""pattern": "^pf_"#))
        .collect();
    assert_eq!(
        patterns,
        std::collections::BTreeSet::from([r#"[a-z2-7]{10}$","#])
    );
}
