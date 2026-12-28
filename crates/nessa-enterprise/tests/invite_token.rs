mod common;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use common::*;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_deployment::Epoch;
use nessa_enterprise::application::{
    AdminChange, Answer, AuthorityCalls, Call, Caller, EnterpriseIdSource, EnterpriseSigner,
    EnterpriseStore, ErrorCode, StoreAnswer,
};
use nessa_enterprise::domain::{
    Acceptance, Actor, AuthorityAddress, AuthorityTlsRoots, Digest, Dropped, EnterpriseId,
    EnterpriseName, Fingerprint, InviteId, InviteRef, InviteToken, JoiningPeople, Milliseconds,
    OrgName, Refusal, Revision, ViewApplied, DEFAULT_MAX_AGE_MS, DIGEST_BYTES,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::memory::MemoryAuthority;
use nessa_enterprise::infrastructure::signer::{receive, AuthoritySigner};
use nessa_enterprise::infrastructure::wire::{
    decode_invite_token, decode_response, encode_invite_token, encode_response, Response,
    INVITE_TOKEN_PREFIX, MAX_INVITE_TOKEN_BYTES,
};
use nessa_types::http_origin::HttpOrigin;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

const NOW: u64 = 1_700_000_000_000;
const ORIGIN: &str = "https://authority.example";
const ROOT_1: Digest = [0x11; DIGEST_BYTES];
const ROOT_2: Digest = [0x22; DIGEST_BYTES];

struct Counter(AtomicU8, AtomicU8);

impl EnterpriseIdSource for Counter {
    fn enterprise_id(&self) -> EnterpriseId {
        enterprise(&format!("solo-{}", self.0.fetch_add(1, Ordering::SeqCst)))
    }

    fn invite_id(&self) -> InviteId {
        invite(&format!(
            "inv-secret-{}",
            self.1.fetch_add(1, Ordering::SeqCst)
        ))
    }
}

fn address(root: Digest) -> AuthorityAddress {
    AuthorityAddress::new(HttpOrigin::parse(ORIGIN).unwrap(), root)
}

fn sample_token(view_key: DeviceKey, root: Digest) -> InviteToken {
    InviteToken {
        enterprise: enterprise("ent-e"),
        enterprise_name: EnterpriseName::new("Acme").unwrap(),
        invite: invite("inv-secret-1"),
        organization_name: OrgName::new("Org Two").unwrap(),
        expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
        issued_at_ms: Milliseconds::new(NOW).unwrap(),
        authority: address(root),
        view_key,
    }
}

#[test]
fn spec_entorg_023_token_round_trip() {
    let token = sample_token(key(1), ROOT_1);
    let encoded = encode_invite_token(&token).unwrap();
    assert!(encoded.starts_with(INVITE_TOKEN_PREFIX));
    assert!(encoded.len() <= MAX_INVITE_TOKEN_BYTES);
    let decoded = decode_invite_token(&encoded).unwrap();
    assert_eq!(decoded, token);

    assert!(decode_invite_token(&encoded.replacen(INVITE_TOKEN_PREFIX, "OTHER.", 1)).is_err());
    assert!(decode_invite_token(&format!("{INVITE_TOKEN_PREFIX}!!!")).is_err());

    let payload = encoded.strip_prefix(INVITE_TOKEN_PREFIX).unwrap();
    let json = String::from_utf8(URL_SAFE_NO_PAD.decode(payload).unwrap()).unwrap();
    let extra = json.replacen("\"v\":1", "\"v\":1,\"extra\":true", 1);
    assert!(decode_invite_token(&format!(
        "{INVITE_TOKEN_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(extra)
    ))
    .is_err());

    let wrong_version = json.replacen("\"v\":1", "\"v\":2", 1);
    assert!(decode_invite_token(&format!(
        "{INVITE_TOKEN_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(wrong_version)
    ))
    .is_err());

    let dup_key = json.replacen("\"v\":1", "\"v\":1,\"v\":1", 1);
    assert!(decode_invite_token(&format!(
        "{INVITE_TOKEN_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(dup_key)
    ))
    .is_err());
}

#[tokio::test]
async fn spec_entorg_023_token_pins_its_key() {
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let store = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock));
    let signer = Arc::new(AuthoritySigner::ephemeral("ent-e").unwrap());
    let founder = person(1);
    let org_a = org("org-a");
    assert_eq!(
        store
            .found(served("ent-e", founder.clone(), "sub-1"), &Actor::Authority)
            .await,
        StoreAnswer::Committed(Revision::new(1).unwrap())
    );
    assert_eq!(
        store
            .found(of_one("solo-a", &org_a, 10), &Actor::Authority)
            .await,
        StoreAnswer::Committed(Revision::new(1).unwrap())
    );
    let calls = AuthorityCalls::new(
        store.clone(),
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(1), AtomicU8::new(1))),
        Arc::new(signer.clone()),
        address(ROOT_1),
    );
    let Answer::Invited { token, .. } = calls
        .answer(
            &Caller::Admin {
                person: founder,
                via: org_a.clone(),
                enterprise: enterprise("ent-e"),
            },
            Call::Admin {
                session: String::new(),
                expected: Revision::new(1).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org A").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
                },
            },
            NOW,
        )
        .await
    else {
        panic!("expected invited");
    };
    assert!(matches!(
        calls
            .answer(
                &Caller::Organization(org_a.clone()),
                Call::Join {
                    acceptance: Acceptance {
                        invite: token.invite.clone(),
                        enterprise: token.enterprise.clone(),
                        organization: org_a.clone(),
                        current_enterprise: enterprise("solo-a"),
                        keys: keys(10),
                        origin: None,
                        people: JoiningPeople::new(Vec::new()).unwrap(),
                        accepted_by: person(1),
                    },
                },
                NOW,
            )
            .await,
        Answer::Committed(_)
    ));
    let Answer::View(signed) = calls
        .answer(
            &Caller::Organization(org_a.clone()),
            Call::View {
                organization: org_a.clone(),
                after: None,
            },
            NOW,
        )
        .await
    else {
        panic!("expected view");
    };
    let pinned = token.pins(org_a);
    let received = receive(None, &signed, &pinned);
    assert!(matches!(received.view, ViewApplied::Applied(_)));
}

#[tokio::test]
async fn spec_entorg_023_first_view_other_key_dropped() {
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let store = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock));
    let signer_a = Arc::new(AuthoritySigner::ephemeral("ent-a").unwrap());
    let signer_b = Arc::new(AuthoritySigner::ephemeral("ent-b").unwrap());
    let founder = person(1);
    let org_a = org("org-a");
    store
        .found(served("ent-e", founder.clone(), "sub-1"), &Actor::Authority)
        .await;
    store
        .found(of_one("solo-a", &org_a, 10), &Actor::Authority)
        .await;
    let calls = AuthorityCalls::new(
        store.clone(),
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(1), AtomicU8::new(1))),
        Arc::new(signer_b.clone()),
        address(ROOT_1),
    );
    let Answer::Invited { token, .. } = calls
        .answer(
            &Caller::Admin {
                person: founder,
                via: org_a.clone(),
                enterprise: enterprise("ent-e"),
            },
            Call::Admin {
                session: String::new(),
                expected: Revision::new(1).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org A").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
                },
            },
            NOW,
        )
        .await
    else {
        panic!("expected invited");
    };
    calls
        .answer(
            &Caller::Organization(org_a.clone()),
            Call::Join {
                acceptance: Acceptance {
                    invite: token.invite.clone(),
                    enterprise: token.enterprise.clone(),
                    organization: org_a.clone(),
                    current_enterprise: enterprise("solo-a"),
                    keys: keys(10),
                    origin: None,
                    people: JoiningPeople::new(Vec::new()).unwrap(),
                    accepted_by: person(1),
                },
            },
            NOW,
        )
        .await;
    let Answer::View(signed_by_b) = calls
        .answer(
            &Caller::Organization(org_a.clone()),
            Call::View {
                organization: org_a.clone(),
                after: None,
            },
            NOW,
        )
        .await
    else {
        panic!("expected view");
    };
    let pinned_to_a = sample_token(signer_a.current_key().await.unwrap(), ROOT_1).pins(org_a);
    let received = receive(None, &signed_by_b, &pinned_to_a);
    assert_eq!(received.view, ViewApplied::Dropped(Dropped::UnknownKey));
}

#[tokio::test]
async fn spec_entorg_023_token_after_rotation_followed() {
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let store = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock));
    let signer = Arc::new(AuthoritySigner::ephemeral("ent-e").unwrap());
    let founder = person(1);
    let org_a = org("org-a");
    store
        .found(served("ent-e", founder.clone(), "sub-1"), &Actor::Authority)
        .await;
    store
        .found(of_one("solo-a", &org_a, 10), &Actor::Authority)
        .await;
    let calls = AuthorityCalls::new(
        store.clone(),
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(1), AtomicU8::new(1))),
        Arc::new(signer.clone()),
        address(ROOT_1),
    );
    let Answer::Invited { token, .. } = calls
        .answer(
            &Caller::Admin {
                person: founder,
                via: org_a.clone(),
                enterprise: enterprise("ent-e"),
            },
            Call::Admin {
                session: String::new(),
                expected: Revision::new(1).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org A").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
                },
            },
            NOW,
        )
        .await
    else {
        panic!("expected invited");
    };
    let old_key = token.view_key;
    assert!(signer
        .rotate(Epoch::new(1).unwrap(), &old_key)
        .unwrap()
        .is_some());
    assert_ne!(signer.current_key().await.unwrap(), old_key);

    calls
        .answer(
            &Caller::Organization(org_a.clone()),
            Call::Join {
                acceptance: Acceptance {
                    invite: token.invite.clone(),
                    enterprise: token.enterprise.clone(),
                    organization: org_a.clone(),
                    current_enterprise: enterprise("solo-a"),
                    keys: keys(10),
                    origin: None,
                    people: JoiningPeople::new(Vec::new()).unwrap(),
                    accepted_by: person(1),
                },
            },
            NOW,
        )
        .await;
    let Answer::View(signed) = calls
        .answer(
            &Caller::Organization(org_a.clone()),
            Call::View {
                organization: org_a.clone(),
                after: None,
            },
            NOW,
        )
        .await
    else {
        panic!("expected view");
    };
    let pinned = token.pins(org_a);
    let received = receive(None, &signed, &pinned);
    assert!(matches!(received.view, ViewApplied::Applied(_)));
    assert_eq!(received.rotated.len(), 1);
    assert_eq!(received.rotated[0].from, old_key);
    assert_eq!(received.rotated[0].to, signer.current_key().await.unwrap());
}

#[tokio::test]
async fn spec_entorg_023_invite_answer_carries_token() {
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let store = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock));
    let signer = Arc::new(AuthoritySigner::ephemeral("ent-e").unwrap());
    let founder = person(1);
    let org_a = org("org-a");
    store
        .found(served("ent-e", founder.clone(), "sub-1"), &Actor::Authority)
        .await;
    let calls = AuthorityCalls::new(
        store.clone(),
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(1), AtomicU8::new(1))),
        Arc::new(signer.clone()),
        address(ROOT_1),
    );
    let admin = Caller::Admin {
        person: founder,
        via: org_a,
        enterprise: enterprise("ent-e"),
    };
    let answer = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(1).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org Two").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
                },
            },
            NOW,
        )
        .await;
    let Answer::Invited {
        revision,
        invite: invite_ref,
        token,
    } = answer.clone()
    else {
        panic!("expected invited, got {answer:?}");
    };
    assert_eq!(revision, Revision::new(2).unwrap());
    assert_eq!(token.invite_ref(), invite_ref);
    assert_eq!(token.authority, address(ROOT_1));
    assert_eq!(token.view_key, signer.current_key().await.unwrap());
    assert_eq!(token.enterprise_name.as_str(), "Acme");

    let wire = encode_response(&Response {
        id: "1".to_owned(),
        answer: answer.clone(),
    })
    .unwrap();
    let round_tripped = decode_response(&wire.to_string()).unwrap();
    assert_eq!(round_tripped.answer, answer);

    let unknown_ref = InviteRef::of(&invite("does-not-exist"));
    let unknown_withdraw = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(2).unwrap(),
                change: AdminChange::WithdrawInvite {
                    invite: unknown_ref,
                },
            },
            NOW,
        )
        .await;
    assert!(matches!(
        unknown_withdraw,
        Answer::Error {
            code: ErrorCode::Refused(Refusal::UnknownInvite),
            ..
        }
    ));

    let withdrawn = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(2).unwrap(),
                change: AdminChange::WithdrawInvite { invite: invite_ref },
            },
            NOW,
        )
        .await;
    assert_eq!(withdrawn, Answer::Committed(Revision::new(3).unwrap()));
}

#[test]
fn spec_entorg_023_fingerprint_changes_with_key_or_root() {
    let base = sample_token(key(1), ROOT_1);
    let other_key = sample_token(key(2), ROOT_1);
    let other_root = sample_token(key(1), ROOT_2);
    let mut other_enterprise = base.clone();
    other_enterprise.enterprise = enterprise("ent-other");

    let fp_base = base.fingerprint();
    let fp_key = other_key.fingerprint();
    let fp_root = other_root.fingerprint();
    let fp_ent = other_enterprise.fingerprint();

    assert_ne!(fp_base, fp_key);
    assert_ne!(fp_base, fp_root);
    assert_ne!(fp_base, fp_ent);
    assert_ne!(fp_key, fp_root);
    assert_eq!(Fingerprint::parse(fp_base.as_str()).unwrap(), fp_base);
    assert!(Fingerprint::parse("not-a-fingerprint").is_err());
    assert!(Fingerprint::parse("0123-4567-89AB-CDEL").is_err());
}

#[tokio::test]
async fn spec_entorg_023_tls_root_followed_from_view() {
    assert!(AuthorityTlsRoots::new(Vec::new()).is_err());
    assert!(AuthorityTlsRoots::new(vec![ROOT_1, ROOT_1]).is_err());
    assert!(AuthorityTlsRoots::new(vec![ROOT_1, ROOT_2, [0x33; DIGEST_BYTES]]).is_err());

    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let store = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock));
    let signer = Arc::new(AuthoritySigner::ephemeral("ent-e").unwrap());
    let founder = person(1);
    let org_a = org("org-a");
    store
        .found(served("ent-e", founder.clone(), "sub-1"), &Actor::Authority)
        .await;
    store
        .found(of_one("solo-a", &org_a, 10), &Actor::Authority)
        .await;
    let calls = AuthorityCalls::new(
        store.clone(),
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(1), AtomicU8::new(1))),
        Arc::new(signer.clone()),
        address(ROOT_1),
    )
    .with_next_tls_root(ROOT_2)
    .unwrap();
    let admin = Caller::Admin {
        person: founder,
        via: org_a.clone(),
        enterprise: enterprise("ent-e"),
    };
    let Answer::Invited { token: token_a, .. } = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(1).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org A").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
                },
            },
            NOW,
        )
        .await
    else {
        panic!("expected invited");
    };
    calls
        .answer(
            &Caller::Organization(org_a.clone()),
            Call::Join {
                acceptance: Acceptance {
                    invite: token_a.invite.clone(),
                    enterprise: token_a.enterprise.clone(),
                    organization: org_a.clone(),
                    current_enterprise: enterprise("solo-a"),
                    keys: keys(10),
                    origin: None,
                    people: JoiningPeople::new(Vec::new()).unwrap(),
                    accepted_by: person(1),
                },
            },
            NOW,
        )
        .await;
    let Answer::Invited {
        invite: open_ref,
        token: token_b,
        ..
    } = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(3).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org B").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
                },
            },
            NOW,
        )
        .await
    else {
        panic!("expected invited");
    };
    let Answer::View(signed) = calls
        .answer(
            &Caller::Organization(org_a.clone()),
            Call::View {
                organization: org_a.clone(),
                after: None,
            },
            NOW,
        )
        .await
    else {
        panic!("expected view");
    };
    let pinned = token_a.pins(org_a);
    let ViewApplied::Applied(view) = receive(None, &signed, &pinned).view else {
        panic!("expected view applied");
    };
    assert_eq!(view.authority_tls_roots().as_slice(), &[ROOT_1, ROOT_2]);
    assert!(view.authority_tls_roots().contains(&ROOT_1));
    assert!(view.authority_tls_roots().contains(&ROOT_2));
    assert_eq!(view.invites().len(), 1);
    assert_eq!(view.invites()[0].invite, open_ref);
    assert_ne!(view.invites()[0].invite.as_str(), token_b.invite.as_str());
}

#[test]
fn spec_entorg_023_out_of_bounds_token_refused() {
    let oversized = format!(
        "{INVITE_TOKEN_PREFIX}{}",
        "a".repeat(MAX_INVITE_TOKEN_BYTES)
    );
    assert!(oversized.len() > MAX_INVITE_TOKEN_BYTES);
    assert!(decode_invite_token(&oversized).is_err());

    let long_origin = format!("https://o1.example:{}8443", "0".repeat(2049 - 23));
    let bad_origin_json = serde_json::json!({
        "v": 1,
        "enterprise": "ent-e",
        "enterpriseName": "Acme",
        "invite": "inv-1",
        "organizationName": "Org Two",
        "expiresAtMs": 5000,
        "issuedAtMs": 1000,
        "authority": {
            "origin": long_origin,
            "tlsRootSha256": URL_SAFE_NO_PAD.encode(ROOT_1),
        },
        "viewKey": URL_SAFE_NO_PAD.encode(key(1).bytes()),
    })
    .to_string();
    assert!(decode_invite_token(&format!(
        "{INVITE_TOKEN_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(bad_origin_json)
    ))
    .is_err());

    let bad_name_json = serde_json::json!({
        "v": 1,
        "enterprise": "ent-e",
        "enterpriseName": "Acme",
        "invite": "inv-1",
        "organizationName": "x".repeat(65),
        "expiresAtMs": 5000,
        "issuedAtMs": 1000,
        "authority": {
            "origin": ORIGIN,
            "tlsRootSha256": URL_SAFE_NO_PAD.encode(ROOT_1),
        },
        "viewKey": URL_SAFE_NO_PAD.encode(key(1).bytes()),
    })
    .to_string();
    assert!(decode_invite_token(&format!(
        "{INVITE_TOKEN_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(bad_name_json)
    ))
    .is_err());
}

#[test]
fn invite_ref_parse_checks_length_alphabet_and_trailing_bits() {
    let valid = InviteRef::of(&invite("inv-parse-check"));
    assert_eq!(InviteRef::parse(valid.as_str()).unwrap(), valid);
    assert!(InviteRef::parse(&valid.as_str()[..25]).is_err());
    assert!(InviteRef::parse(format!("{}0", valid.as_str())).is_err());
    assert!(InviteRef::parse(valid.as_str().to_lowercase()).is_err());
    assert!(InviteRef::parse("IIIIIIIIIIIIIIIIIIIIIIIIII").is_err());
    let signer = AuthoritySigner::ephemeral("ent-e").unwrap();
    let view_key = signer.key().unwrap();
    for suffix in ['0', '4', '8', 'C', 'G', 'M', 'R', 'W'] {
        let matching_id = (0u32..)
            .map(|n| invite(&format!("inv-suffix-{n}")))
            .find(|id| InviteRef::of(id).as_str().ends_with(suffix))
            .unwrap();
        let invite_ref = InviteRef::of(&matching_id);
        assert_eq!(InviteRef::parse(invite_ref.as_str()).unwrap(), invite_ref);
        let mut token = sample_token(view_key, ROOT_1);
        token.invite = matching_id;
        let wire = encode_response(&Response {
            id: "1".to_owned(),
            answer: Answer::Invited {
                revision: Revision::new(2).unwrap(),
                invite: invite_ref.clone(),
                token: Box::new(token),
            },
        })
        .unwrap();
        let decoded = decode_response(&wire.to_string()).unwrap();
        assert!(matches!(
            decoded.answer,
            Answer::Invited { invite, .. } if invite == invite_ref
        ));
    }
    let prefix = &valid.as_str()[..25];
    for bad in ['1', 'K', 'O', 'S', 'Z'] {
        let candidate = format!("{prefix}{bad}");
        assert!(InviteRef::parse(&candidate).is_err(), "{candidate}");
    }
}

#[test]
fn decode_invite_token_refuses_padded_invalid_utf8_and_bad_lengths() {
    let padded = format!("{INVITE_TOKEN_PREFIX}YWJj=");
    assert!(decode_invite_token(&padded).is_err());

    let bad_utf8 = format!(
        "{INVITE_TOKEN_PREFIX}{}",
        URL_SAFE_NO_PAD.encode([0xff, 0xfe])
    );
    assert!(decode_invite_token(&bad_utf8).is_err());

    let short_root = serde_json::json!({
        "v": 1,
        "enterprise": "ent-e",
        "enterpriseName": "Acme",
        "invite": "inv-1",
        "organizationName": "Org Two",
        "expiresAtMs": 5000,
        "issuedAtMs": 1000,
        "authority": {
            "origin": ORIGIN,
            "tlsRootSha256": URL_SAFE_NO_PAD.encode([1u8; 31]),
        },
        "viewKey": URL_SAFE_NO_PAD.encode(key(1).bytes()),
    })
    .to_string();
    assert!(decode_invite_token(&format!(
        "{INVITE_TOKEN_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(short_root)
    ))
    .is_err());

    let short_key = serde_json::json!({
        "v": 1,
        "enterprise": "ent-e",
        "enterpriseName": "Acme",
        "invite": "inv-1",
        "organizationName": "Org Two",
        "expiresAtMs": 5000,
        "issuedAtMs": 1000,
        "authority": {
            "origin": ORIGIN,
            "tlsRootSha256": URL_SAFE_NO_PAD.encode(ROOT_1),
        },
        "viewKey": URL_SAFE_NO_PAD.encode([2u8; 31]),
    })
    .to_string();
    assert!(decode_invite_token(&format!(
        "{INVITE_TOKEN_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(short_key)
    ))
    .is_err());
}

#[tokio::test]
async fn withdraw_invite_edge_cases_go_through_authority_rules() {
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let store = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock));
    let signer = Arc::new(AuthoritySigner::ephemeral("ent-e").unwrap());
    let founder = person(1);
    let outsider = person(2);
    let org_a = org("org-a");
    let org_b = org("org-b");
    store
        .found(served("ent-e", founder.clone(), "sub-1"), &Actor::Authority)
        .await;
    store
        .found(of_one("solo-a", &org_a, 10), &Actor::Authority)
        .await;
    let calls = AuthorityCalls::new(
        store.clone(),
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(1), AtomicU8::new(1))),
        Arc::new(signer),
        address(ROOT_1),
    );
    let admin = Caller::Admin {
        person: founder,
        via: org_a.clone(),
        enterprise: enterprise("ent-e"),
    };
    let Answer::Invited {
        invite: ref_one, ..
    } = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(1).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org One").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
                },
            },
            NOW,
        )
        .await
    else {
        panic!("expected invited");
    };
    let Answer::Invited {
        invite: ref_two,
        token: token_two,
        ..
    } = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(2).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org Two").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
                },
            },
            NOW,
        )
        .await
    else {
        panic!("expected invited");
    };
    let conflict = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(1).unwrap(),
                change: AdminChange::WithdrawInvite {
                    invite: ref_one.clone(),
                },
            },
            NOW,
        )
        .await;
    assert!(matches!(
        conflict,
        Answer::Error {
            code: ErrorCode::Conflict,
            ..
        }
    ));

    let non_admin = Caller::Admin {
        person: outsider,
        via: org_a.clone(),
        enterprise: enterprise("ent-e"),
    };
    let denied = calls
        .answer(
            &non_admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(3).unwrap(),
                change: AdminChange::WithdrawInvite {
                    invite: ref_one.clone(),
                },
            },
            NOW,
        )
        .await;
    assert!(matches!(
        denied,
        Answer::Error {
            code: ErrorCode::Refused(Refusal::NotPermitted),
            ..
        }
    ));

    let unknown_ent = calls
        .answer(
            &Caller::Admin {
                person: person(1),
                via: org_a.clone(),
                enterprise: enterprise("ent-missing"),
            },
            Call::Admin {
                session: String::new(),
                expected: Revision::new(1).unwrap(),
                change: AdminChange::WithdrawInvite {
                    invite: ref_one.clone(),
                },
            },
            NOW,
        )
        .await;
    assert!(matches!(
        unknown_ent,
        Answer::Error {
            code: ErrorCode::UnknownEnterprise,
            ..
        }
    ));

    let solo_withdraw = calls
        .answer(
            &Caller::Admin {
                person: person(1),
                via: org_a.clone(),
                enterprise: enterprise("solo-a"),
            },
            Call::Admin {
                session: String::new(),
                expected: Revision::new(1).unwrap(),
                change: AdminChange::WithdrawInvite {
                    invite: ref_one.clone(),
                },
            },
            NOW,
        )
        .await;
    assert!(matches!(
        solo_withdraw,
        Answer::Error {
            code: ErrorCode::Refused(Refusal::NotPermitted),
            ..
        }
    ));

    assert!(matches!(
        calls
            .answer(
                &admin,
                Call::Admin {
                    session: String::new(),
                    expected: Revision::new(3).unwrap(),
                    change: AdminChange::WithdrawInvite {
                        invite: ref_one.clone(),
                    },
                },
                NOW,
            )
            .await,
        Answer::Committed(_)
    ));
    let again = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(4).unwrap(),
                change: AdminChange::WithdrawInvite { invite: ref_one },
            },
            NOW,
        )
        .await;
    assert!(matches!(
        again,
        Answer::Error {
            code: ErrorCode::Refused(Refusal::UnknownInvite),
            ..
        }
    ));

    assert!(matches!(
        calls
            .answer(
                &Caller::Organization(org_a.clone()),
                Call::Join {
                    acceptance: Acceptance {
                        invite: token_two.invite.clone(),
                        enterprise: token_two.enterprise.clone(),
                        organization: org_a.clone(),
                        current_enterprise: enterprise("solo-a"),
                        keys: keys(10),
                        origin: None,
                        people: JoiningPeople::new(Vec::new()).unwrap(),
                        accepted_by: person(1),
                    },
                },
                NOW,
            )
            .await,
        Answer::Committed(_)
    ));
    let after_use = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(5).unwrap(),
                change: AdminChange::WithdrawInvite { invite: ref_two },
            },
            NOW,
        )
        .await;
    assert!(matches!(
        after_use,
        Answer::Error {
            code: ErrorCode::Refused(Refusal::UnknownInvite),
            ..
        }
    ));
    let _ = org_b;
}

#[tokio::test]
async fn view_invites_excludes_expired_used_withdrawn_and_sorts_open_by_ref() {
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let store = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock.clone()));
    let signer = Arc::new(AuthoritySigner::ephemeral("ent-e").unwrap());
    let founder = person(1);
    let org_a = org("org-a");
    store
        .found(served("ent-e", founder.clone(), "sub-1"), &Actor::Authority)
        .await;
    store
        .found(of_one("solo-a", &org_a, 10), &Actor::Authority)
        .await;
    let calls = AuthorityCalls::new(
        store.clone(),
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(1), AtomicU8::new(1))),
        Arc::new(signer),
        address(ROOT_1),
    );
    let admin = Caller::Admin {
        person: founder,
        via: org_a.clone(),
        enterprise: enterprise("ent-e"),
    };
    let Answer::Invited {
        token: token_join, ..
    } = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(1).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org Join").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
                },
            },
            NOW,
        )
        .await
    else {
        panic!("expected invited");
    };
    let Answer::Invited {
        invite: ref_withdraw,
        ..
    } = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(2).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org Withdraw").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
                },
            },
            NOW,
        )
        .await
    else {
        panic!("expected invited");
    };
    let _ = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(3).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org Expire").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 10_000).unwrap(),
                },
            },
            NOW,
        )
        .await;
    let Answer::Invited {
        invite: ref_open_1, ..
    } = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(4).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org Open 1").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 120_000).unwrap(),
                },
            },
            NOW,
        )
        .await
    else {
        panic!("expected invited");
    };
    let Answer::Invited {
        invite: ref_open_2, ..
    } = calls
        .answer(
            &admin,
            Call::Admin {
                session: String::new(),
                expected: Revision::new(5).unwrap(),
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org Open 2").unwrap(),
                    expires_at_ms: Milliseconds::new(NOW + 120_000).unwrap(),
                },
            },
            NOW,
        )
        .await
    else {
        panic!("expected invited");
    };
    assert!(matches!(
        calls
            .answer(
                &admin,
                Call::Admin {
                    session: String::new(),
                    expected: Revision::new(6).unwrap(),
                    change: AdminChange::WithdrawInvite {
                        invite: ref_withdraw,
                    },
                },
                NOW,
            )
            .await,
        Answer::Committed(_)
    ));
    assert!(matches!(
        calls
            .answer(
                &Caller::Organization(org_a.clone()),
                Call::Join {
                    acceptance: Acceptance {
                        invite: token_join.invite.clone(),
                        enterprise: token_join.enterprise.clone(),
                        organization: org_a.clone(),
                        current_enterprise: enterprise("solo-a"),
                        keys: keys(10),
                        origin: None,
                        people: JoiningPeople::new(Vec::new()).unwrap(),
                        accepted_by: person(1),
                    },
                },
                NOW,
            )
            .await,
        Answer::Committed(_)
    ));
    clock.set(NOW + 20_000);
    let Answer::View(signed) = calls
        .answer(
            &Caller::Organization(org_a.clone()),
            Call::View {
                organization: org_a.clone(),
                after: None,
            },
            NOW + 20_000,
        )
        .await
    else {
        panic!("expected view");
    };
    let mut expected_refs = vec![ref_open_1, ref_open_2];
    expected_refs.sort();
    let actual_refs: Vec<InviteRef> = signed
        .view
        .invites()
        .iter()
        .map(|entry| entry.invite.clone())
        .collect();
    assert_eq!(actual_refs, expected_refs);
}
