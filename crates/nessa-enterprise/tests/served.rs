mod common;

use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use common::*;
use nessa_auth::adapters::org_statement::{seal, SignerError, StatementSigner};
use nessa_auth::adapters::pairing::NativeIdentity;
use nessa_auth::application::pairing::PrivateKeyMaterial;
use nessa_auth::domain::org_statement::{
    OrgStatement, StatementBody, StatementKind, CLOCK_SKEW_MS, MAX_CALL_LIFE_MS,
};
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_enterprise::application::{
    AdminChange, AdminSessions, Answer, AuthorityCalls, Call, Caller, CallerCheck, CallerRefused,
    CheckedFrame, EnterpriseIdSource, EnterpriseSigner, EnterpriseStore, ErrorCode, FrameProof,
    SessionRefused, StoreAnswer, StoreFacts, StoreRead, StoreUnavailable,
};
use nessa_enterprise::domain::{
    Acceptance, Actor, AuditEntry, Binding, CallerProof, Change, Digest, Directory, EnterpriseId,
    EnterpriseName, EnterpriseOfOne, EnterpriseRecord, IdentitySource, InviteId, JoiningPeople,
    Milliseconds, Nonce, Observed, OrgKeys, OrgName, OrgPolicy, OrgPublication, PersonId,
    PublicationParts, Refusal, Revision, Sharing, DEFAULT_MAX_AGE_MS,
};
use nessa_enterprise::infrastructure::caller_proof::{admin_intent, claim, request_digest};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::memory::MemoryAuthority;
use nessa_enterprise::infrastructure::served::caller::ServedCallerCheck;
use nessa_enterprise::infrastructure::signer::AuthoritySigner;
use nessa_enterprise::infrastructure::wire::decode_request;
use nessa_types::http_origin::HttpOrigin;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, LazyLock};
use zeroize::Zeroizing;

const NOW: u64 = 1_700_000_000_000;
const AUDIENCE: &str = "https://enterprise.example";
const OTHER_AUDIENCE: &str = "https://other-enterprise.example";
const CHANNEL_A: Digest = [0x11; 32];
const CHANNEL_B: Digest = [0x22; 32];
const NONCE_1: Nonce = [0x31; 16];
const NONCE_2: Nonce = [0x32; 16];

static SIGNER: LazyLock<Arc<AuthoritySigner>> =
    LazyLock::new(|| Arc::new(AuthoritySigner::ephemeral("ent-e").unwrap()));

struct OrgSigner(NativeIdentity);

impl OrgSigner {
    fn from_seed(seed: u8) -> Self {
        Self(NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([seed; 32]))).unwrap())
    }

    fn key(&self) -> DeviceKey {
        self.0.device_key()
    }
}

impl StatementSigner for OrgSigner {
    fn public_key(&self) -> DeviceKey {
        self.0.device_key()
    }

    fn sign(&self, kind: StatementKind, body: &[u8]) -> Result<[u8; 64], SignerError> {
        self.0
            .sign_org_statement(kind, body)
            .map_err(|_| SignerError::Unavailable)
    }
}

struct Counter {
    people: AtomicU8,
    invites: AtomicU8,
}

impl Counter {
    fn new() -> Self {
        Self {
            people: AtomicU8::new(1),
            invites: AtomicU8::new(1),
        }
    }
}

impl EnterpriseIdSource for Counter {
    fn person_id(&self) -> PersonId {
        person(100 + self.people.fetch_add(1, Ordering::SeqCst))
    }

    fn enterprise_id(&self) -> EnterpriseId {
        enterprise(&format!(
            "solo-{}",
            self.people.fetch_add(1, Ordering::SeqCst)
        ))
    }

    fn invite_id(&self) -> InviteId {
        invite(&format!(
            "invite-{}",
            self.invites.fetch_add(1, Ordering::SeqCst)
        ))
    }
}

struct FakeToken {
    source: IdentitySource,
    nonce: String,
    binding: Binding,
}

#[derive(Default)]
struct FakeAdminSessions {
    tokens: BTreeMap<String, FakeToken>,
}

impl FakeAdminSessions {
    fn allow(
        mut self,
        token: &str,
        source: IdentitySource,
        nonce: String,
        binding: Binding,
    ) -> Self {
        self.tokens.insert(
            token.to_owned(),
            FakeToken {
                source,
                nonce,
                binding,
            },
        );
        self
    }
}

#[async_trait]
impl AdminSessions for FakeAdminSessions {
    async fn verify(
        &self,
        source: &IdentitySource,
        token: &str,
        nonce: &str,
        _now_ms: u64,
    ) -> Result<Binding, SessionRefused> {
        let Some(entry) = self.tokens.get(token) else {
            return Err(SessionRefused::Invalid);
        };
        if &entry.source != source || entry.nonce != nonce {
            return Err(SessionRefused::Invalid);
        }
        Ok(entry.binding.clone())
    }
}

fn audience(origin: &str) -> HttpOrigin {
    HttpOrigin::parse(origin).unwrap()
}

fn open_policy() -> OrgPolicy {
    OrgPolicy {
        directory: Directory::Listed,
        sharing_out: Sharing::On,
        sharing_in: Sharing::On,
    }
}

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn of_one_with_key(
    id: &str,
    organization: &OrganizationId,
    signer: &OrgSigner,
) -> EnterpriseRecord {
    EnterpriseRecord::of_one(EnterpriseOfOne {
        id: enterprise(id),
        name: EnterpriseName::new(organization.as_str()).unwrap(),
        identity: identity(),
        organization: organization.clone(),
        organization_name: OrgName::new(organization.as_str()).unwrap(),
        keys: OrgKeys::new(vec![signer.key()]).unwrap(),
        origin: None,
    })
}

struct ProofInput<'a> {
    signer: &'a OrgSigner,
    statement_org: &'a OrganizationId,
    channel: Digest,
    aud: &'a str,
    request: Digest,
    intent: Option<Digest>,
    issued_at_ms: u64,
    nonce: Nonce,
}

fn seal_proof(input: ProofInput<'_>) -> FrameProof {
    let proof = CallerProof::expected(
        Observed {
            channel: input.channel,
            audience: audience(input.aud),
            request: input.request,
            intent: input.intent,
        },
        input.statement_org.clone(),
        Milliseconds::new(input.issued_at_ms).unwrap(),
        input.nonce,
    );
    let statement = OrgStatement::new(
        input.statement_org.clone(),
        input.signer.key(),
        input.issued_at_ms,
        input.issued_at_ms + MAX_CALL_LIFE_MS,
        StatementBody::EnterpriseCall {
            claim: claim(&proof),
        },
    )
    .unwrap();
    FrameProof {
        statement: seal(&statement, input.signer).unwrap(),
        nonce: input.nonce,
    }
}

fn raw_digest(value: &Value) -> Digest {
    request_digest(value)
}

fn calls_for(store: Arc<MemoryAuthority>) -> AuthorityCalls {
    let signer: Arc<dyn EnterpriseSigner> = Arc::new(SIGNER.clone());
    AuthorityCalls::new(
        store.clone(),
        store,
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter::new()),
        signer,
        nessa_enterprise::domain::AuthorityAddress::new(audience(AUDIENCE), [0xAA; 32]),
    )
}

struct World {
    store: Arc<MemoryAuthority>,
    calls: AuthorityCalls,
    founder: PersonId,
    org_a: OrganizationId,
    signer_a: OrgSigner,
    org_b: OrganizationId,
    signer_b: OrgSigner,
}

impl World {
    async fn joined_a() -> Self {
        let clock = Arc::new(TestClock::default());
        clock.set(NOW);
        let store = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock));
        let calls = calls_for(store.clone());
        let founder = person(1);
        let org_a = org("org-a");
        let signer_a = OrgSigner::from_seed(10);
        let org_b = org("org-b");
        let signer_b = OrgSigner::from_seed(20);

        for record in [
            served("ent-e", founder.clone(), "founder-sub"),
            of_one_with_key("solo-a", &org_a, &signer_a),
            of_one_with_key("solo-b", &org_b, &signer_b),
        ] {
            let revision = record.revision();
            assert_eq!(
                store.found(record, &Actor::Authority).await,
                StoreAnswer::Committed(revision)
            );
        }

        let inv_ans = calls
            .answer(
                &Caller::Admin {
                    person: founder.clone(),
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
            .await;
        assert!(matches!(inv_ans, Answer::Invited { .. }));

        let join_ans = calls
            .answer(
                &Caller::Organization(org_a.clone()),
                Call::Join {
                    acceptance: Acceptance {
                        invite: invite("invite-1"),
                        enterprise: enterprise("ent-e"),
                        organization: org_a.clone(),
                        current_enterprise: enterprise("solo-a"),
                        keys: OrgKeys::new(vec![signer_a.key()]).unwrap(),
                        origin: None,
                        people: JoiningPeople::new(Vec::new()).unwrap(),
                    },
                },
                NOW,
            )
            .await;
        assert!(matches!(join_ans, Answer::Committed(_)));

        let pub_a = OrgPublication::new(PublicationParts {
            organization: org_a.clone(),
            revision: 1,
            policy: None,
            members: [founder.clone()].into_iter().collect(),
            admins: [founder.clone()].into_iter().collect(),
            teams: BTreeMap::new(),
            team_members: BTreeMap::new(),
            needs: BTreeSet::new(),
            keys: OrgKeys::new(vec![signer_a.key()]).unwrap(),
            origin: None,
        })
        .unwrap();
        let pub_ans = calls
            .answer(
                &Caller::Organization(org_a.clone()),
                Call::Publish { publication: pub_a },
                NOW,
            )
            .await;
        assert!(matches!(pub_ans, Answer::Committed(_)));

        Self {
            store,
            calls,
            founder,
            org_a,
            signer_a,
            org_b,
            signer_b,
        }
    }

    async fn invite_for_b(&self) -> InviteId {
        let record = self
            .store
            .read(&enterprise("ent-e"))
            .await
            .unwrap()
            .unwrap();
        let rev = record.revision();
        let ans = self
            .calls
            .answer(
                &Caller::Admin {
                    person: self.founder.clone(),
                    via: self.org_a.clone(),
                    enterprise: enterprise("ent-e"),
                },
                Call::Admin {
                    session: String::new(),
                    expected: rev,
                    change: AdminChange::Invite {
                        organization_name: OrgName::new("Org B").unwrap(),
                        expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
                    },
                },
                NOW,
            )
            .await;
        assert!(matches!(ans, Answer::Invited { .. }));
        invite("invite-2")
    }

    fn checker(&self, sessions: FakeAdminSessions) -> ServedCallerCheck {
        ServedCallerCheck::for_term(audience(AUDIENCE), self.store.clone(), Arc::new(sessions))
    }
}

fn view_frame(
    id: &str,
    org_id: &OrganizationId,
    signer: &OrgSigner,
    aud: &str,
    nonce: Nonce,
) -> CheckedFrame {
    let raw = json!({
        "id": id,
        "method": "enterprise.view",
        "params": { "organization": org_id.as_str() }
    });
    let request = raw_digest(&raw);
    CheckedFrame {
        proof: seal_proof(ProofInput {
            signer,
            statement_org: org_id,
            channel: CHANNEL_A,
            aud,
            request,
            intent: None,
            issued_at_ms: NOW,
            nonce,
        }),
        request,
        call: Call::View {
            organization: org_id.clone(),
            after: None,
        },
    }
}

#[tokio::test]
async fn spec_entorg_022_no_proof_refused() {
    let raw = json!({
        "id": "req-1",
        "method": "enterprise.view",
        "params": { "organization": "org-a" }
    })
    .to_string();
    assert!(decode_request(&raw).is_err());

    let world = World::joined_a().await;
    let checker = world.checker(FakeAdminSessions::default());
    let frame = CheckedFrame {
        proof: FrameProof {
            statement: String::new(),
            nonce: NONCE_1,
        },
        request: [0x01; 32],
        call: Call::View {
            organization: world.org_a.clone(),
            after: None,
        },
    };
    assert_eq!(
        checker.check(&CHANNEL_A, &frame, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );
}

#[tokio::test]
async fn spec_entorg_022_proof_for_another_request_refused() {
    let world = World::joined_a().await;
    let checker = world.checker(FakeAdminSessions::default());
    let mut frame = view_frame("req-1", &world.org_a, &world.signer_a, AUDIENCE, NONCE_1);
    frame.request = raw_digest(&json!({
        "id": "req-2",
        "method": "enterprise.leave",
        "params": { "organization": "org-a" }
    }));
    frame.call = Call::Leave {
        organization: world.org_a.clone(),
    };
    assert_eq!(
        checker.check(&CHANNEL_A, &frame, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );
}

#[tokio::test]
async fn spec_entorg_022_proof_on_another_channel_refused() {
    let world = World::joined_a().await;
    let checker = world.checker(FakeAdminSessions::default());
    let frame = view_frame("req-1", &world.org_a, &world.signer_a, AUDIENCE, NONCE_1);
    assert_eq!(
        checker.check(&CHANNEL_B, &frame, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );
}

#[tokio::test]
async fn spec_entorg_022_proof_for_another_authority_refused() {
    let world = World::joined_a().await;
    let checker = world.checker(FakeAdminSessions::default());
    let frame = view_frame(
        "req-1",
        &world.org_a,
        &world.signer_a,
        OTHER_AUDIENCE,
        NONCE_1,
    );
    assert_eq!(
        checker.check(&CHANNEL_A, &frame, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );
}

#[tokio::test]
async fn spec_entorg_022_proof_expired_refused() {
    let world = World::joined_a().await;
    let checker = world.checker(FakeAdminSessions::default());
    let frame = view_frame("req-1", &world.org_a, &world.signer_a, AUDIENCE, NONCE_1);
    let expired_at = NOW + MAX_CALL_LIFE_MS + CLOCK_SKEW_MS + 1;
    assert_eq!(
        checker.check(&CHANNEL_A, &frame, expired_at).await,
        Err(CallerRefused::Unauthenticated)
    );
}

#[tokio::test]
async fn spec_entorg_022_proof_unknown_key_refused() {
    let world = World::joined_a().await;
    let checker = world.checker(FakeAdminSessions::default());
    let rogue = OrgSigner::from_seed(99);
    let frame = view_frame("req-1", &world.org_a, &rogue, AUDIENCE, NONCE_1);
    assert_eq!(
        checker.check(&CHANNEL_A, &frame, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );
}

#[tokio::test]
async fn spec_entorg_022_statement_for_another_org_refused() {
    let world = World::joined_a().await;
    let checker = world.checker(FakeAdminSessions::default());
    let forged_as_a = view_frame("req-1", &world.org_a, &world.signer_b, AUDIENCE, NONCE_1);
    assert_eq!(
        checker.check(&CHANNEL_A, &forged_as_a, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );

    let inv_b = world.invite_for_b().await;
    let join_b = world
        .calls
        .answer(
            &Caller::Organization(world.org_b.clone()),
            Call::Join {
                acceptance: Acceptance {
                    invite: inv_b,
                    enterprise: enterprise("ent-e"),
                    organization: world.org_b.clone(),
                    current_enterprise: enterprise("solo-b"),
                    keys: OrgKeys::new(vec![world.signer_b.key()]).unwrap(),
                    origin: None,
                    people: JoiningPeople::new(Vec::new()).unwrap(),
                },
            },
            NOW,
        )
        .await;
    assert!(matches!(join_b, Answer::Committed(_)));

    let leave_a_as_b = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &world.signer_b,
            statement_org: &world.org_b,
            channel: CHANNEL_A,
            aud: AUDIENCE,
            request: [0x55; 32],
            intent: None,
            issued_at_ms: NOW,
            nonce: NONCE_2,
        }),
        request: [0x55; 32],
        call: Call::Leave {
            organization: world.org_a.clone(),
        },
    };
    let caller = checker.check(&CHANNEL_A, &leave_a_as_b, NOW).await.unwrap();
    assert_eq!(caller, Caller::Organization(world.org_b.clone()));
    let ans = world.calls.answer(&caller, leave_a_as_b.call, NOW).await;
    assert!(matches!(
        ans,
        Answer::Error {
            code: ErrorCode::Refused(Refusal::NotPermitted),
            ..
        }
    ));
}

#[tokio::test]
async fn spec_entorg_022_nonce_replayed_refused() {
    let world = World::joined_a().await;
    let checker = world.checker(FakeAdminSessions::default());
    let frame = view_frame("req-1", &world.org_a, &world.signer_a, AUDIENCE, NONCE_1);
    assert_eq!(
        checker.check(&CHANNEL_A, &frame, NOW).await,
        Ok(Caller::Organization(world.org_a.clone()))
    );
    assert_eq!(
        checker.check(&CHANNEL_A, &frame, NOW + 1_000).await,
        Err(CallerRefused::Unauthenticated)
    );
    let fresh = view_frame("req-2", &world.org_a, &world.signer_a, AUDIENCE, NONCE_2);
    assert_eq!(
        checker.check(&CHANNEL_A, &fresh, NOW + 1_000).await,
        Ok(Caller::Organization(world.org_a.clone()))
    );
}

#[tokio::test]
async fn spec_entorg_022_join_signed_by_held_of_one_key() {
    let world = World::joined_a().await;
    let inv_b = world.invite_for_b().await;
    let new_key_b = OrgSigner::from_seed(21);
    let acceptance = Acceptance {
        invite: inv_b,
        enterprise: enterprise("ent-e"),
        organization: world.org_b.clone(),
        current_enterprise: enterprise("solo-b"),
        keys: OrgKeys::new(vec![new_key_b.key()]).unwrap(),
        origin: None,
        people: JoiningPeople::new(Vec::new()).unwrap(),
    };
    let request = [0x41; 32];
    let frame = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &world.signer_b,
            statement_org: &world.org_b,
            channel: CHANNEL_B,
            aud: AUDIENCE,
            request,
            intent: None,
            issued_at_ms: NOW,
            nonce: NONCE_1,
        }),
        request,
        call: Call::Join { acceptance },
    };
    let checker = world.checker(FakeAdminSessions::default());
    let caller = checker.check(&CHANNEL_B, &frame, NOW).await.unwrap();
    assert_eq!(caller, Caller::Organization(world.org_b.clone()));
    let ans = world.calls.answer(&caller, frame.call, NOW).await;
    assert!(matches!(ans, Answer::Committed(_)));
}

#[tokio::test]
async fn spec_entorg_022_join_signed_by_acceptance_key_refused() {
    let world = World::joined_a().await;
    let inv_b = world.invite_for_b().await;
    let rogue = OrgSigner::from_seed(99);
    let acceptance = Acceptance {
        invite: inv_b,
        enterprise: enterprise("ent-e"),
        organization: world.org_b.clone(),
        current_enterprise: enterprise("solo-b"),
        keys: OrgKeys::new(vec![rogue.key()]).unwrap(),
        origin: None,
        people: JoiningPeople::new(Vec::new()).unwrap(),
    };
    let request = [0x42; 32];
    let frame = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &rogue,
            statement_org: &world.org_b,
            channel: CHANNEL_B,
            aud: AUDIENCE,
            request,
            intent: None,
            issued_at_ms: NOW,
            nonce: NONCE_1,
        }),
        request,
        call: Call::Join { acceptance },
    };
    let checker = world.checker(FakeAdminSessions::default());
    assert_eq!(
        checker.check(&CHANNEL_B, &frame, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );
}

#[tokio::test]
async fn spec_entorg_022_join_without_held_of_one_refused() {
    let world = World::joined_a().await;
    let inv_b = world.invite_for_b().await;
    let org_c = org("org-c");
    let signer_c = OrgSigner::from_seed(30);
    let request = [0x43; 32];
    let unheld_frame = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &signer_c,
            statement_org: &org_c,
            channel: CHANNEL_B,
            aud: AUDIENCE,
            request,
            intent: None,
            issued_at_ms: NOW,
            nonce: NONCE_1,
        }),
        request,
        call: Call::Join {
            acceptance: Acceptance {
                invite: inv_b.clone(),
                enterprise: enterprise("ent-e"),
                organization: org_c,
                current_enterprise: enterprise("solo-c"),
                keys: OrgKeys::new(vec![signer_c.key()]).unwrap(),
                origin: None,
                people: JoiningPeople::new(Vec::new()).unwrap(),
            },
        },
    };
    let checker = world.checker(FakeAdminSessions::default());
    assert_eq!(
        checker.check(&CHANNEL_B, &unheld_frame, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );

    let already_served_frame = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &world.signer_a,
            statement_org: &world.org_a,
            channel: CHANNEL_A,
            aud: AUDIENCE,
            request: [0x44; 32],
            intent: None,
            issued_at_ms: NOW,
            nonce: NONCE_2,
        }),
        request: [0x44; 32],
        call: Call::Join {
            acceptance: Acceptance {
                invite: inv_b,
                enterprise: enterprise("ent-e"),
                organization: world.org_a.clone(),
                current_enterprise: enterprise("ent-e"),
                keys: OrgKeys::new(vec![world.signer_a.key()]).unwrap(),
                origin: None,
                people: JoiningPeople::new(Vec::new()).unwrap(),
            },
        },
    };
    assert_eq!(
        checker.check(&CHANNEL_A, &already_served_frame, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );
}

#[tokio::test]
async fn spec_entorg_022_admin_token_for_other_change_refused() {
    let world = World::joined_a().await;
    let record = world
        .store
        .read(&enterprise("ent-e"))
        .await
        .unwrap()
        .unwrap();
    let rev = record.revision();
    let change_a = AdminChange::SetPolicy {
        policy: open_policy(),
    };
    let change_b = AdminChange::Rename {
        person: world.founder.clone(),
        display_name: named("New Founder"),
    };
    let intent_a = admin_intent(&enterprise("ent-e"), &audience(AUDIENCE), &change_a, rev);
    let intent_b = admin_intent(&enterprise("ent-e"), &audience(AUDIENCE), &change_b, rev);
    let sessions = FakeAdminSessions::default().allow(
        "tok-for-a",
        identity(),
        b64(&intent_a),
        binding("founder-sub"),
    );
    let checker = world.checker(sessions);

    let wrong_change = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &world.signer_a,
            statement_org: &world.org_a,
            channel: CHANNEL_A,
            aud: AUDIENCE,
            request: [0x51; 32],
            intent: Some(intent_b),
            issued_at_ms: NOW,
            nonce: NONCE_1,
        }),
        request: [0x51; 32],
        call: Call::Admin {
            session: "tok-for-a".to_owned(),
            expected: rev,
            change: change_b,
        },
    };
    assert_eq!(
        checker.check(&CHANNEL_A, &wrong_change, NOW).await,
        Err(CallerRefused::SessionInvalid)
    );

    let right_change = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &world.signer_a,
            statement_org: &world.org_a,
            channel: CHANNEL_A,
            aud: AUDIENCE,
            request: [0x52; 32],
            intent: Some(intent_a),
            issued_at_ms: NOW,
            nonce: NONCE_2,
        }),
        request: [0x52; 32],
        call: Call::Admin {
            session: "tok-for-a".to_owned(),
            expected: rev,
            change: change_a,
        },
    };
    assert_eq!(
        checker.check(&CHANNEL_A, &right_change, NOW).await,
        Ok(Caller::Admin {
            person: world.founder.clone(),
            via: world.org_a.clone(),
            enterprise: enterprise("ent-e"),
        })
    );
}

#[tokio::test]
async fn spec_entorg_022_admin_session_other_issuer_refused() {
    let world = World::joined_a().await;
    let record = world
        .store
        .read(&enterprise("ent-e"))
        .await
        .unwrap()
        .unwrap();
    let rev = record.revision();
    let change = AdminChange::SetPolicy {
        policy: open_policy(),
    };
    let intent = admin_intent(&enterprise("ent-e"), &audience(AUDIENCE), &change, rev);
    let sessions = FakeAdminSessions::default().allow(
        "tok-other-issuer",
        foreign_identity(),
        b64(&intent),
        foreign_binding("founder-sub"),
    );
    let checker = world.checker(sessions);
    let frame = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &world.signer_a,
            statement_org: &world.org_a,
            channel: CHANNEL_A,
            aud: AUDIENCE,
            request: [0x61; 32],
            intent: Some(intent),
            issued_at_ms: NOW,
            nonce: NONCE_1,
        }),
        request: [0x61; 32],
        call: Call::Admin {
            session: "tok-other-issuer".to_owned(),
            expected: rev,
            change,
        },
    };
    assert_eq!(
        checker.check(&CHANNEL_A, &frame, NOW).await,
        Err(CallerRefused::SessionInvalid)
    );
}

#[tokio::test]
async fn spec_entorg_022_admin_not_member_of_via_refused() {
    let world = World::joined_a().await;
    let inv_b = world.invite_for_b().await;
    let join_b = world
        .calls
        .answer(
            &Caller::Organization(world.org_b.clone()),
            Call::Join {
                acceptance: Acceptance {
                    invite: inv_b,
                    enterprise: enterprise("ent-e"),
                    organization: world.org_b.clone(),
                    current_enterprise: enterprise("solo-b"),
                    keys: OrgKeys::new(vec![world.signer_b.key()]).unwrap(),
                    origin: None,
                    people: JoiningPeople::new(Vec::new()).unwrap(),
                },
            },
            NOW,
        )
        .await;
    assert!(matches!(join_b, Answer::Committed(_)));

    let record = world
        .store
        .read(&enterprise("ent-e"))
        .await
        .unwrap()
        .unwrap();
    let rev = record.revision();
    let change = AdminChange::SetPolicy {
        policy: open_policy(),
    };
    let intent = admin_intent(&enterprise("ent-e"), &audience(AUDIENCE), &change, rev);
    let sessions = FakeAdminSessions::default().allow(
        "tok-founder",
        identity(),
        b64(&intent),
        binding("founder-sub"),
    );
    let checker = world.checker(sessions);
    let relayed_by_b = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &world.signer_b,
            statement_org: &world.org_b,
            channel: CHANNEL_B,
            aud: AUDIENCE,
            request: [0x71; 32],
            intent: Some(intent),
            issued_at_ms: NOW,
            nonce: NONCE_1,
        }),
        request: [0x71; 32],
        call: Call::Admin {
            session: "tok-founder".to_owned(),
            expected: rev,
            change,
        },
    };
    assert_eq!(
        checker.check(&CHANNEL_B, &relayed_by_b, NOW).await,
        Err(CallerRefused::SessionInvalid)
    );
}

#[tokio::test]
async fn spec_entorg_022_replayed_write_after_new_term_unchanged() {
    let world = World::joined_a().await;
    let pub_2 = OrgPublication::new(PublicationParts {
        organization: world.org_a.clone(),
        revision: 2,
        policy: None,
        members: [world.founder.clone()].into_iter().collect(),
        admins: [world.founder.clone()].into_iter().collect(),
        teams: BTreeMap::new(),
        team_members: BTreeMap::new(),
        needs: BTreeSet::new(),
        keys: OrgKeys::new(vec![world.signer_a.key()]).unwrap(),
        origin: None,
    })
    .unwrap();
    let request = [0x81; 32];
    let frame = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &world.signer_a,
            statement_org: &world.org_a,
            channel: CHANNEL_A,
            aud: AUDIENCE,
            request,
            intent: None,
            issued_at_ms: NOW,
            nonce: NONCE_1,
        }),
        request,
        call: Call::Publish { publication: pub_2 },
    };

    let term_1 = world.checker(FakeAdminSessions::default());
    let caller_1 = term_1.check(&CHANNEL_A, &frame, NOW).await.unwrap();
    let ans_1 = world.calls.answer(&caller_1, frame.call.clone(), NOW).await;
    let committed_rev = match ans_1 {
        Answer::Committed(revision) => revision,
        other => panic!("expected committed, got {other:?}"),
    };

    let term_2 = world.checker(FakeAdminSessions::default());
    let caller_2 = term_2.check(&CHANNEL_A, &frame, NOW + 5_000).await.unwrap();
    let ans_2 = world.calls.answer(&caller_2, frame.call, NOW + 5_000).await;
    assert_eq!(ans_2, Answer::Unchanged);
    let record = world
        .store
        .read(&enterprise("ent-e"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.revision(), committed_rev);
}

struct UnavailableStore;

#[async_trait]
impl EnterpriseStore for UnavailableStore {
    async fn found(&self, _record: EnterpriseRecord, _actor: &Actor) -> StoreAnswer {
        StoreAnswer::Unavailable
    }

    async fn read(&self, _enterprise: &EnterpriseId) -> StoreRead<Option<EnterpriseRecord>> {
        Err(StoreUnavailable)
    }

    async fn holder_of(&self, _organization: &OrganizationId) -> StoreRead<Option<EnterpriseId>> {
        Err(StoreUnavailable)
    }

    async fn apply(
        &self,
        _enterprise: &EnterpriseId,
        _expected: Revision,
        _change: &Change,
        _facts: StoreFacts<'_>,
    ) -> StoreAnswer {
        StoreAnswer::Unavailable
    }

    async fn audit(&self, _enterprise: &EnterpriseId) -> StoreRead<Vec<AuditEntry>> {
        Err(StoreUnavailable)
    }

    async fn record_at(
        &self,
        _enterprise: &EnterpriseId,
        _revision: Revision,
    ) -> StoreRead<Option<EnterpriseRecord>> {
        Err(StoreUnavailable)
    }
}

struct UnavailableSessions;

#[async_trait]
impl AdminSessions for UnavailableSessions {
    async fn verify(
        &self,
        _source: &IdentitySource,
        _token: &str,
        _nonce: &str,
        _now_ms: u64,
    ) -> Result<Binding, SessionRefused> {
        Err(SessionRefused::Unavailable)
    }
}

#[tokio::test]
async fn envelope_kind_and_expiry_are_refused_before_store_read() {
    let checker = ServedCallerCheck::for_term(
        audience(AUDIENCE),
        Arc::new(UnavailableStore),
        Arc::new(FakeAdminSessions::default()),
    );
    let org_a = org("org-a");
    let signer_a = OrgSigner::from_seed(10);

    let guest_stmt = OrgStatement::new(
        org_a.clone(),
        signer_a.key(),
        NOW,
        NOW + 60_000,
        StatementBody::GuestSession {
            person: PrincipalId::new("user-1").unwrap(),
            guest_key: signer_a.key(),
            gateway_key: signer_a.key(),
            registry_revision: 1,
            groups: Vec::new(),
        },
    )
    .unwrap();
    let wrong_kind = CheckedFrame {
        proof: FrameProof {
            statement: seal(&guest_stmt, &signer_a).unwrap(),
            nonce: NONCE_1,
        },
        request: [0x91; 32],
        call: Call::View {
            organization: org_a.clone(),
            after: None,
        },
    };
    assert_eq!(
        checker.check(&CHANNEL_A, &wrong_kind, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );

    let expired = view_frame("req-1", &org_a, &signer_a, AUDIENCE, NONCE_1);
    let expired_at = NOW + MAX_CALL_LIFE_MS + CLOCK_SKEW_MS + 1;
    assert_eq!(
        checker.check(&CHANNEL_A, &expired, expired_at).await,
        Err(CallerRefused::Unauthenticated)
    );

    assert_eq!(
        checker.check(&CHANNEL_A, &expired, NOW).await,
        Err(CallerRefused::Unavailable)
    );
}

#[tokio::test]
async fn join_statement_org_and_current_enterprise_mismatch_refused() {
    let world = World::joined_a().await;
    let inv_b = world.invite_for_b().await;
    let checker = world.checker(FakeAdminSessions::default());

    let wrong_org = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &world.signer_b,
            statement_org: &world.org_b,
            channel: CHANNEL_B,
            aud: AUDIENCE,
            request: [0x92; 32],
            intent: None,
            issued_at_ms: NOW,
            nonce: NONCE_1,
        }),
        request: [0x92; 32],
        call: Call::Join {
            acceptance: Acceptance {
                invite: inv_b.clone(),
                enterprise: enterprise("ent-e"),
                organization: world.org_a.clone(),
                current_enterprise: enterprise("solo-b"),
                keys: OrgKeys::new(vec![world.signer_b.key()]).unwrap(),
                origin: None,
                people: JoiningPeople::new(Vec::new()).unwrap(),
            },
        },
    };
    assert_eq!(
        checker.check(&CHANNEL_B, &wrong_org, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );

    let wrong_current = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &world.signer_b,
            statement_org: &world.org_b,
            channel: CHANNEL_B,
            aud: AUDIENCE,
            request: [0x93; 32],
            intent: None,
            issued_at_ms: NOW,
            nonce: NONCE_2,
        }),
        request: [0x93; 32],
        call: Call::Join {
            acceptance: Acceptance {
                invite: inv_b,
                enterprise: enterprise("ent-e"),
                organization: world.org_b.clone(),
                current_enterprise: enterprise("solo-other"),
                keys: OrgKeys::new(vec![world.signer_b.key()]).unwrap(),
                origin: None,
                people: JoiningPeople::new(Vec::new()).unwrap(),
            },
        },
    };
    assert_eq!(
        checker.check(&CHANNEL_B, &wrong_current, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );
}

#[tokio::test]
async fn suspended_admin_member_refused_and_session_verifier_unavailable_reported() {
    let world = World::joined_a().await;
    let bound = world
        .calls
        .answer(
            &Caller::Organization(world.org_a.clone()),
            Call::Bind {
                binding: binding("second-admin"),
                email: None,
                display_name: named("Second Admin"),
            },
            NOW,
        )
        .await;
    let second = match bound {
        Answer::Bound { person, .. } => person,
        other => panic!("expected bound, got {other:?}"),
    };
    let pub_2 = OrgPublication::new(PublicationParts {
        organization: world.org_a.clone(),
        revision: 2,
        policy: None,
        members: [world.founder.clone(), second.clone()]
            .into_iter()
            .collect(),
        admins: [world.founder.clone()].into_iter().collect(),
        teams: BTreeMap::new(),
        team_members: BTreeMap::new(),
        needs: BTreeSet::new(),
        keys: OrgKeys::new(vec![world.signer_a.key()]).unwrap(),
        origin: None,
    })
    .unwrap();
    assert!(matches!(
        world
            .calls
            .answer(
                &Caller::Organization(world.org_a.clone()),
                Call::Publish { publication: pub_2 },
                NOW,
            )
            .await,
        Answer::Committed(_)
    ));
    let rev = world
        .store
        .read(&enterprise("ent-e"))
        .await
        .unwrap()
        .unwrap()
        .revision();
    assert!(matches!(
        world
            .calls
            .answer(
                &Caller::Admin {
                    person: world.founder.clone(),
                    via: world.org_a.clone(),
                    enterprise: enterprise("ent-e"),
                },
                Call::Admin {
                    session: String::new(),
                    expected: rev,
                    change: AdminChange::Suspend {
                        person: second.clone(),
                    },
                },
                NOW,
            )
            .await,
        Answer::Committed(_)
    ));

    let rev = world
        .store
        .read(&enterprise("ent-e"))
        .await
        .unwrap()
        .unwrap()
        .revision();
    let change = AdminChange::SetPolicy {
        policy: open_policy(),
    };
    let intent = admin_intent(&enterprise("ent-e"), &audience(AUDIENCE), &change, rev);
    let sessions = FakeAdminSessions::default().allow(
        "tok-suspended",
        identity(),
        b64(&intent),
        binding("second-admin"),
    );
    let checker = world.checker(sessions);
    let suspended_frame = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &world.signer_a,
            statement_org: &world.org_a,
            channel: CHANNEL_A,
            aud: AUDIENCE,
            request: [0x94; 32],
            intent: Some(intent),
            issued_at_ms: NOW,
            nonce: NONCE_1,
        }),
        request: [0x94; 32],
        call: Call::Admin {
            session: "tok-suspended".to_owned(),
            expected: rev,
            change: change.clone(),
        },
    };
    assert_eq!(
        checker.check(&CHANNEL_A, &suspended_frame, NOW).await,
        Err(CallerRefused::SessionInvalid)
    );

    let unavailable_checker = ServedCallerCheck::for_term(
        audience(AUDIENCE),
        world.store.clone(),
        Arc::new(UnavailableSessions),
    );
    let unavailable_frame = CheckedFrame {
        proof: seal_proof(ProofInput {
            signer: &world.signer_a,
            statement_org: &world.org_a,
            channel: CHANNEL_A,
            aud: AUDIENCE,
            request: [0x95; 32],
            intent: Some(intent),
            issued_at_ms: NOW,
            nonce: NONCE_2,
        }),
        request: [0x95; 32],
        call: Call::Admin {
            session: "tok-any".to_owned(),
            expected: rev,
            change,
        },
    };
    assert_eq!(
        unavailable_checker
            .check(&CHANNEL_A, &unavailable_frame, NOW)
            .await,
        Err(CallerRefused::Unavailable)
    );
}

#[tokio::test]
async fn shorter_lived_duplicate_nonce_preserves_original_expiry() {
    let world = World::joined_a().await;
    let checker = world.checker(FakeAdminSessions::default());
    let original = view_frame("req-1", &world.org_a, &world.signer_a, AUDIENCE, NONCE_1);
    assert_eq!(
        checker.check(&CHANNEL_A, &original, NOW).await,
        Ok(Caller::Organization(world.org_a.clone()))
    );

    let short_raw = json!({
        "id": "req-short",
        "method": "enterprise.view",
        "params": { "organization": world.org_a.as_str() }
    });
    let short_digest = raw_digest(&short_raw);
    let short_proof = CallerProof::expected(
        Observed {
            channel: CHANNEL_A,
            audience: audience(AUDIENCE),
            request: short_digest,
            intent: None,
        },
        world.org_a.clone(),
        Milliseconds::new(NOW).unwrap(),
        NONCE_1,
    );
    let short_stmt = OrgStatement::new(
        world.org_a.clone(),
        world.signer_a.key(),
        NOW,
        NOW + 1_000,
        StatementBody::EnterpriseCall {
            claim: claim(&short_proof),
        },
    )
    .unwrap();
    let short_frame = CheckedFrame {
        proof: FrameProof {
            statement: seal(&short_stmt, &world.signer_a).unwrap(),
            nonce: NONCE_1,
        },
        request: short_digest,
        call: Call::View {
            organization: world.org_a.clone(),
            after: None,
        },
    };
    assert_eq!(
        checker.check(&CHANNEL_A, &short_frame, NOW).await,
        Err(CallerRefused::Unauthenticated)
    );

    let past_short_drop = NOW + 1_000 + CLOCK_SKEW_MS + 1;
    assert_eq!(
        checker.check(&CHANNEL_A, &original, past_short_drop).await,
        Err(CallerRefused::Unauthenticated)
    );
}
