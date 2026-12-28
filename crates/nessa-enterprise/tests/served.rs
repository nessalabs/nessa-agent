mod common;

use async_trait::async_trait;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use common::*;
use nessa_auth::{
    domain::org_statement::OrgStatement, domain::org_statement::StatementBody,
    domain::org_statement::StatementKind, domain::org_statement::CLOCK_SKEW_MS,
    domain::org_statement::MAX_CALL_LIFE_MS,
};
use nessa_auth::{domain::OrganizationId, domain::PrincipalId};
use nessa_auth_pairing::adapters::pairing::NativeIdentity;
use nessa_auth_pairing::application::pairing::PrivateKeyMaterial;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_auth_pairing::{
    adapters::org_statement::seal, adapters::org_statement::SignerError,
    adapters::org_statement::StatementSigner,
};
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
                        accepted_by: person(1),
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
                    accepted_by: person(1),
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
        accepted_by: person(1),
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
        accepted_by: person(1),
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

fn newcomer_frame(
    invite_id: &str,
    keys: &OrgSigner,
    signer: &OrgSigner,
    nonce: Nonce,
) -> CheckedFrame {
    let org_c = org("org-c");
    let request = [0x43; 32];
    CheckedFrame {
        proof: seal_proof(ProofInput {
            signer,
            statement_org: &org_c,
            channel: CHANNEL_B,
            aud: AUDIENCE,
            request,
            intent: None,
            issued_at_ms: NOW,
            nonce,
        }),
        request,
        call: Call::Join {
            acceptance: Acceptance {
                invite: invite(invite_id),
                enterprise: enterprise("ent-e"),
                organization: org_c,
                current_enterprise: enterprise("solo-c"),
                keys: OrgKeys::new(vec![keys.key()]).unwrap(),
                origin: None,
                people: JoiningPeople::new(Vec::new()).unwrap(),
                accepted_by: person(1),
            },
        },
    }
}

#[tokio::test]
async fn spec_entorg_034_unknown_organization_joins_with_an_invite() {
    let world = World::joined_a().await;
    let inv_b = world.invite_for_b().await;
    let signer_c = OrgSigner::from_seed(30);
    let frame = newcomer_frame(inv_b.as_str(), &signer_c, &signer_c, NONCE_1);
    let checker = world.checker(FakeAdminSessions::default());
    let caller = checker.check(&CHANNEL_B, &frame, NOW).await.unwrap();
    assert_eq!(caller, Caller::Organization(org("org-c")));
    assert!(matches!(
        world.calls.answer(&caller, frame.call, NOW).await,
        Answer::Committed(_)
    ));
}

#[tokio::test]
async fn spec_entorg_034_spent_invite_leaves_no_audit() {
    let world = World::joined_a().await;
    let inv_b = world.invite_for_b().await;
    let signer = OrgSigner::from_seed(30);
    let checker = world.checker(FakeAdminSessions::default());
    let audited = || async { world.store.audit(&enterprise("ent-e")).await.unwrap().len() };
    let before = audited().await;
    let late = newcomer_frame(inv_b.as_str(), &signer, &signer, NONCE_1);
    let mut late = late;
    let expired_at = NOW + 60_000;
    late.proof = seal_proof(ProofInput {
        signer: &signer,
        statement_org: &org("org-c"),
        channel: CHANNEL_B,
        aud: AUDIENCE,
        request: late.request,
        intent: None,
        issued_at_ms: expired_at,
        nonce: NONCE_1,
    });
    assert_eq!(
        checker.check(&CHANNEL_B, &late, expired_at).await,
        Err(CallerRefused::Invite(Refusal::InviteExpired))
    );
    let used = newcomer_frame("invite-1", &signer, &signer, NONCE_2);
    assert_eq!(
        checker.check(&CHANNEL_B, &used, NOW).await,
        Err(CallerRefused::Invite(Refusal::InviteSpent))
    );
    assert_eq!(
        checker.check(&CHANNEL_B, &used, NOW).await,
        Err(CallerRefused::Invite(Refusal::InviteSpent)),
        "a spent invite's nonce is not kept"
    );
    assert_eq!(audited().await, before);
}

#[tokio::test]
async fn spec_entorg_034_unknown_organization_needs_an_invite_and_its_own_keys() {
    let world = World::joined_a().await;
    let inv_b = world.invite_for_b().await;
    let signer_c = OrgSigner::from_seed(30);
    let other = OrgSigner::from_seed(31);
    let checker = world.checker(FakeAdminSessions::default());
    let unknown_invite = newcomer_frame("inv-nobody", &signer_c, &signer_c, NONCE_1);
    let others_keys = newcomer_frame(inv_b.as_str(), &signer_c, &other, NONCE_2);
    let mut other_enterprise = newcomer_frame(inv_b.as_str(), &signer_c, &signer_c, NONCE_1);
    if let Call::Join { acceptance } = &mut other_enterprise.call {
        acceptance.enterprise = enterprise("solo-b");
    }
    let mut not_a_join = newcomer_frame(inv_b.as_str(), &signer_c, &signer_c, NONCE_1);
    not_a_join.call = Call::Leave {
        organization: org("org-c"),
    };
    for frame in [unknown_invite, others_keys, other_enterprise, not_a_join] {
        assert_eq!(
            checker.check(&CHANNEL_B, &frame, NOW).await,
            Err(CallerRefused::Unauthenticated)
        );
    }
}

#[tokio::test]
async fn spec_entorg_022_join_from_a_served_enterprise_refused() {
    let world = World::joined_a().await;
    let inv_b = world.invite_for_b().await;
    let checker = world.checker(FakeAdminSessions::default());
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
                accepted_by: person(1),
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
                    accepted_by: person(1),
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

    async fn leaving(&self) -> StoreRead<Vec<(EnterpriseId, OrganizationId, Milliseconds)>> {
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
                accepted_by: person(1),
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
                accepted_by: person(1),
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

struct TestPki {
    server_chain_pem: Vec<u8>,
    server_key_pem: Vec<u8>,
    server_root_spki: Digest,
}

fn generate_pki(server_dns: &str) -> TestPki {
    use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair};
    use rustls::pki_types::pem::PemObject;
    use rustls::pki_types::CertificateDer;

    let mut server_ca_params = CertificateParams::new(Vec::new()).unwrap();
    server_ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    server_ca_params
        .distinguished_name
        .push(DnType::CommonName, "Server CA");
    let server_ca_key = KeyPair::generate().unwrap();
    let server_ca_cert = server_ca_params.self_signed(&server_ca_key).unwrap();
    let server_ca_issuer = Issuer::from_params(&server_ca_params, &server_ca_key);

    let server_leaf_params = CertificateParams::new(vec![server_dns.to_owned()]).unwrap();
    let server_leaf_key = KeyPair::generate().unwrap();
    let server_leaf_cert = server_leaf_params
        .signed_by(&server_leaf_key, &server_ca_issuer)
        .unwrap();

    let server_chain = format!("{}\n{}", server_leaf_cert.pem(), server_ca_cert.pem());
    let server_root_der = CertificateDer::from_pem_slice(server_ca_cert.pem().as_bytes()).unwrap();
    let server_root_spki =
        nessa_enterprise::infrastructure::served::tls::spki_sha256(&server_root_der).unwrap();

    TestPki {
        server_chain_pem: server_chain.into_bytes(),
        server_key_pem: server_leaf_key.serialize_pem().into_bytes(),
        server_root_spki,
    }
}

type RawHandler = Arc<dyn Fn(Digest, String) -> (http::StatusCode, String) + Send + Sync>;

async fn spawn_mtls_server(
    pki: &TestPki,
    handler: RawHandler,
) -> (std::net::SocketAddr, tokio::task::JoinHandle<()>) {
    use http_body_util::{BodyExt, Full};
    use hyper::body::Bytes;
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper_util::rt::TokioIo;
    use tokio::net::TcpListener;
    use tokio_rustls::TlsAcceptor;

    let (accepting, _) = nessa_enterprise::infrastructure::served::tls::accepting_any_client(
        &pki.server_chain_pem,
        &pki.server_key_pem,
    )
    .unwrap();
    let acceptor = TlsAcceptor::from(accepting);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let handler = handler.clone();
            tokio::spawn(async move {
                let Ok(tls) = acceptor.accept(stream).await else {
                    return;
                };
                let Some(channel) = nessa_enterprise::infrastructure::served::tls::leaf_spki_sha256(
                    tls.get_ref().1,
                ) else {
                    return;
                };
                let service = service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                    let handler = handler.clone();
                    async move {
                        let body = req.into_body().collect().await.unwrap().to_bytes();
                        let text = String::from_utf8(body.to_vec()).unwrap_or_default();
                        let (status, reply) = handler(channel, text);
                        Ok::<_, hyper::Error>(
                            hyper::Response::builder()
                                .status(status)
                                .header(http::header::CONTENT_TYPE, "application/json")
                                .body(Full::new(Bytes::from(reply)))
                                .unwrap(),
                        )
                    }
                });
                let _ = http1::Builder::new()
                    .serve_connection(TokioIo::new(tls), service)
                    .await;
            });
        }
    });
    (addr, handle)
}

async fn spawn_real_authority_server(
    pki: &TestPki,
    checker: Arc<ServedCallerCheck>,
    calls: Arc<AuthorityCalls>,
    clock: Arc<TestClock>,
) -> (std::net::SocketAddr, tokio::task::JoinHandle<()>) {
    use http_body_util::{BodyExt, Full};
    use hyper::body::Bytes;
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper_util::rt::TokioIo;
    use nessa_enterprise::infrastructure::wire::{encode_response, Response};
    use tokio::net::TcpListener;
    use tokio_rustls::TlsAcceptor;

    let (accepting, _) = nessa_enterprise::infrastructure::served::tls::accepting_any_client(
        &pki.server_chain_pem,
        &pki.server_key_pem,
    )
    .unwrap();
    let acceptor = TlsAcceptor::from(accepting);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let checker = checker.clone();
            let calls = calls.clone();
            let clock = clock.clone();
            tokio::spawn(async move {
                let Ok(tls) = acceptor.accept(stream).await else {
                    return;
                };
                let Some(channel) = nessa_enterprise::infrastructure::served::tls::leaf_spki_sha256(
                    tls.get_ref().1,
                ) else {
                    return;
                };
                let service = service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                    let checker = checker.clone();
                    let calls = calls.clone();
                    let clock = clock.clone();
                    async move {
                        let body = req.into_body().collect().await.unwrap().to_bytes();
                        let text = String::from_utf8(body.to_vec()).unwrap_or_default();
                        let now_ms = nessa_auth::application::ports::Clock::unix_milliseconds(
                            clock.as_ref(),
                        );
                        let response = match decode_request(&text) {
                            Ok(decoded) => {
                                let answer =
                                    match checker.check(&channel, &decoded.frame, now_ms).await {
                                        Ok(caller) => {
                                            calls.answer(&caller, decoded.frame.call, now_ms).await
                                        }
                                        Err(CallerRefused::Unauthenticated) => Answer::Error {
                                            code: ErrorCode::Unauthenticated,
                                            message: "unauthenticated".to_owned(),
                                        },
                                        Err(CallerRefused::Invite(refusal)) => Answer::Error {
                                            code: ErrorCode::Refused(refusal),
                                            message: refusal.as_str().to_owned(),
                                        },
                                        Err(CallerRefused::SessionInvalid) => Answer::Error {
                                            code: ErrorCode::SessionInvalid,
                                            message: "session invalid".to_owned(),
                                        },
                                        Err(CallerRefused::Unavailable) => Answer::Error {
                                            code: ErrorCode::Unavailable,
                                            message: "unavailable".to_owned(),
                                        },
                                    };
                                Response {
                                    id: decoded.id,
                                    answer,
                                }
                            }
                            Err(_) => Response {
                                id: "0".to_owned(),
                                answer: Answer::Error {
                                    code: ErrorCode::Malformed,
                                    message: "malformed".to_owned(),
                                },
                            },
                        };
                        let encoded = encode_response(&response).unwrap().to_string();
                        Ok::<_, hyper::Error>(
                            hyper::Response::builder()
                                .status(http::StatusCode::OK)
                                .header(http::header::CONTENT_TYPE, "application/json")
                                .body(Full::new(Bytes::from(encoded)))
                                .unwrap(),
                        )
                    }
                });
                let _ = http1::Builder::new()
                    .serve_connection(TokioIo::new(tls), service)
                    .await;
            });
        }
    });
    (addr, handle)
}

fn served_client(
    addr: std::net::SocketAddr,
    signer: Arc<OrgSigner>,
    organization: OrganizationId,
    clock: Arc<TestClock>,
    root_pin: Digest,
) -> nessa_enterprise::infrastructure::served::client::ServedAuthority {
    let address = nessa_enterprise::domain::AuthorityAddress::new(audience(AUDIENCE), root_pin);
    let pins = nessa_enterprise::infrastructure::served::tls::TlsRootPins::single(root_pin);
    nessa_enterprise::infrastructure::served::client::ServedAuthority::new(
        address,
        pins,
        signer,
        organization,
        clock,
    )
    .with_connect_addr(addr)
}

#[tokio::test]
async fn spec_entorg_024_same_answers_as_in_process() {
    use nessa_enterprise::application::{
        apply_answer, bind_answer, feed_answer, ApplyAnswer, AuthorityApply, AuthorityFeed,
        FeedAnswer, OrgBindAnswer,
    };
    use nessa_enterprise::infrastructure::wire::{encode_response, Response};

    let pki = generate_pki("enterprise.example");
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let signer = Arc::new(OrgSigner::from_seed(10));

    let fixed_answer: Arc<std::sync::Mutex<Option<Answer>>> = Arc::new(std::sync::Mutex::new(None));
    let slot = fixed_answer.clone();
    let (addr, server) = spawn_mtls_server(
        &pki,
        Arc::new(move |_channel, text| {
            let req = decode_request(&text).unwrap();
            let answer = slot.lock().unwrap().clone().unwrap();
            let body = encode_response(&Response { id: req.id, answer })
                .unwrap()
                .to_string();
            (http::StatusCode::OK, body)
        }),
    )
    .await;

    let client = served_client(addr, signer, org("org-a"), clock, pki.server_root_spki);

    let cases = vec![
        Answer::Committed(Revision::new(2).unwrap()),
        Answer::Unchanged,
        Answer::Bound {
            person: person(1),
            revision: Revision::new(3).unwrap(),
        },
        Answer::NotModified,
        Answer::Error {
            code: ErrorCode::Refused(Refusal::NotPermitted),
            message: "forbidden".to_owned(),
        },
        Answer::Error {
            code: ErrorCode::Refused(Refusal::NotJoined),
            message: "not joined".to_owned(),
        },
        Answer::Error {
            code: ErrorCode::Unauthenticated,
            message: "unauthenticated".to_owned(),
        },
        Answer::Error {
            code: ErrorCode::Conflict,
            message: "conflict".to_owned(),
        },
        Answer::Error {
            code: ErrorCode::Busy,
            message: "busy".to_owned(),
        },
        Answer::Error {
            code: ErrorCode::UnknownEnterprise,
            message: "unknown".to_owned(),
        },
        Answer::Error {
            code: ErrorCode::Unavailable,
            message: "unavailable".to_owned(),
        },
        Answer::Error {
            code: ErrorCode::Malformed,
            message: "malformed".to_owned(),
        },
    ];

    for answer in cases {
        *fixed_answer.lock().unwrap() = Some(answer.clone());
        let got_feed: FeedAnswer = client.view(&org("org-a"), None).await;
        assert_eq!(got_feed, feed_answer(answer.clone()));

        let got_apply: ApplyAnswer = client
            .apply(
                &org("org-a"),
                Change::Leave {
                    organization: org("org-a"),
                },
            )
            .await;
        assert_eq!(got_apply, apply_answer(answer.clone()));

        let got_bind: OrgBindAnswer = client
            .bind(&org("org-a"), binding("sub-1"), None, named("Alice"))
            .await;
        assert_eq!(got_bind, bind_answer(answer));
    }

    server.abort();
}

#[tokio::test]
async fn spec_entorg_024_transport_down_unreachable() {
    use nessa_enterprise::application::{
        ApplyAnswer, AuthorityApply, AuthorityFeed, FeedAnswer, JoinAnswer, JoinTarget,
        OrgBindAnswer,
    };

    let pki = generate_pki("enterprise.example");
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let closed_addr = listener.local_addr().unwrap();
    drop(listener);

    let client = served_client(
        closed_addr,
        Arc::new(OrgSigner::from_seed(10)),
        org("org-a"),
        clock,
        pki.server_root_spki,
    );
    assert_eq!(
        client.view(&org("org-a"), None).await,
        FeedAnswer::Unreachable
    );
    assert_eq!(
        client
            .apply(
                &org("org-a"),
                Change::Leave {
                    organization: org("org-a"),
                },
            )
            .await,
        ApplyAnswer::Unreachable
    );
    assert_eq!(
        client
            .bind(&org("org-a"), binding("sub-1"), None, named("Alice"))
            .await,
        OrgBindAnswer::Unreachable
    );
    assert_eq!(
        client
            .join(Acceptance {
                invite: invite("inv-1"),
                enterprise: enterprise("ent-e"),
                organization: org("org-a"),
                current_enterprise: enterprise("solo-a"),
                keys: OrgKeys::new(vec![OrgSigner::from_seed(10).key()]).unwrap(),
                origin: None,
                people: JoiningPeople::new(Vec::new()).unwrap(),
                accepted_by: person(1),
            })
            .await,
        JoinAnswer::Unreachable
    );
}

struct AlwaysConflictStore(Arc<MemoryAuthority>);

#[async_trait]
impl EnterpriseStore for AlwaysConflictStore {
    async fn found(&self, record: EnterpriseRecord, actor: &Actor) -> StoreAnswer {
        self.0.found(record, actor).await
    }

    async fn read(&self, id: &EnterpriseId) -> StoreRead<Option<EnterpriseRecord>> {
        self.0.read(id).await
    }

    async fn holder_of(&self, org: &OrganizationId) -> StoreRead<Option<EnterpriseId>> {
        self.0.holder_of(org).await
    }

    async fn apply(
        &self,
        _id: &EnterpriseId,
        _expected: Revision,
        _change: &Change,
        _facts: StoreFacts<'_>,
    ) -> StoreAnswer {
        StoreAnswer::Conflict
    }

    async fn audit(&self, id: &EnterpriseId) -> StoreRead<Vec<AuditEntry>> {
        self.0.audit(id).await
    }

    async fn record_at(
        &self,
        id: &EnterpriseId,
        revision: Revision,
    ) -> StoreRead<Option<EnterpriseRecord>> {
        self.0.record_at(id, revision).await
    }

    async fn leaving(&self) -> StoreRead<Vec<(EnterpriseId, OrganizationId, Milliseconds)>> {
        self.0.leaving().await
    }
}

#[tokio::test]
async fn spec_entorg_024_busy_after_retries() {
    use nessa_enterprise::application::{ApplyAnswer, AuthorityApply};

    let pki = generate_pki("enterprise.example");
    let world = World::joined_a().await;
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let conflicting: Arc<dyn EnterpriseStore> = Arc::new(AlwaysConflictStore(world.store.clone()));
    let checker = Arc::new(ServedCallerCheck::for_term(
        audience(AUDIENCE),
        conflicting.clone(),
        Arc::new(FakeAdminSessions::default()),
    ));
    let calls = Arc::new(AuthorityCalls::new(
        conflicting,
        world.store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter::new()),
        Arc::new(SIGNER.clone()),
        nessa_enterprise::domain::AuthorityAddress::new(audience(AUDIENCE), pki.server_root_spki),
    ));
    let (addr, server) = spawn_real_authority_server(&pki, checker, calls, clock.clone()).await;
    let client = served_client(
        addr,
        Arc::new(world.signer_a),
        world.org_a.clone(),
        clock,
        pki.server_root_spki,
    );
    let answer = client
        .apply(
            &world.org_a,
            Change::Leave {
                organization: world.org_a.clone(),
            },
        )
        .await;
    assert_eq!(answer, ApplyAnswer::Busy);
    server.abort();
}

struct VanishingHolderStore(Arc<MemoryAuthority>);

#[async_trait]
impl EnterpriseStore for VanishingHolderStore {
    async fn found(&self, record: EnterpriseRecord, actor: &Actor) -> StoreAnswer {
        self.0.found(record, actor).await
    }

    async fn read(&self, id: &EnterpriseId) -> StoreRead<Option<EnterpriseRecord>> {
        self.0.read(id).await
    }

    async fn holder_of(&self, org: &OrganizationId) -> StoreRead<Option<EnterpriseId>> {
        self.0.holder_of(org).await
    }

    async fn apply(
        &self,
        _id: &EnterpriseId,
        _expected: Revision,
        _change: &Change,
        _facts: StoreFacts<'_>,
    ) -> StoreAnswer {
        StoreAnswer::UnknownEnterprise
    }

    async fn audit(&self, id: &EnterpriseId) -> StoreRead<Vec<AuditEntry>> {
        self.0.audit(id).await
    }

    async fn record_at(
        &self,
        id: &EnterpriseId,
        revision: Revision,
    ) -> StoreRead<Option<EnterpriseRecord>> {
        self.0.record_at(id, revision).await
    }

    async fn leaving(&self) -> StoreRead<Vec<(EnterpriseId, OrganizationId, Milliseconds)>> {
        self.0.leaving().await
    }
}

#[tokio::test]
async fn spec_entorg_024_holder_gone_after_lookup_unreachable() {
    use nessa_enterprise::application::{ApplyAnswer, AuthorityApply};

    let pki = generate_pki("enterprise.example");
    let world = World::joined_a().await;
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let vanishing: Arc<dyn EnterpriseStore> = Arc::new(VanishingHolderStore(world.store.clone()));
    let checker = Arc::new(ServedCallerCheck::for_term(
        audience(AUDIENCE),
        vanishing.clone(),
        Arc::new(FakeAdminSessions::default()),
    ));
    let calls = Arc::new(AuthorityCalls::new(
        vanishing,
        world.store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter::new()),
        Arc::new(SIGNER.clone()),
        nessa_enterprise::domain::AuthorityAddress::new(audience(AUDIENCE), pki.server_root_spki),
    ));
    let (addr, server) = spawn_real_authority_server(&pki, checker, calls, clock.clone()).await;
    let client = served_client(
        addr,
        Arc::new(world.signer_a),
        world.org_a.clone(),
        clock,
        pki.server_root_spki,
    );
    let answer = client
        .apply(
            &world.org_a,
            Change::Leave {
                organization: world.org_a.clone(),
            },
        )
        .await;
    assert_eq!(answer, ApplyAnswer::Unreachable);
    server.abort();
}

#[tokio::test]
async fn spec_entorg_024_malformed_answer_unreachable() {
    use nessa_enterprise::application::{AuthorityFeed, FeedAnswer};

    let pki = generate_pki("enterprise.example");
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let (addr, server) = spawn_mtls_server(
        &pki,
        Arc::new(|_channel, _text| (http::StatusCode::OK, "{not valid json".to_owned())),
    )
    .await;
    let client = served_client(
        addr,
        Arc::new(OrgSigner::from_seed(10)),
        org("org-a"),
        clock,
        pki.server_root_spki,
    );
    assert_eq!(
        client.view(&org("org-a"), None).await,
        FeedAnswer::Unreachable
    );
    server.abort();
}

#[tokio::test]
async fn spec_entorg_024_unauthenticated_refused() {
    use nessa_enterprise::application::{
        ApplyAnswer, AuthorityApply, AuthorityFeed, FeedAnswer, OrgBindAnswer,
    };

    let pki = generate_pki("enterprise.example");
    let world = World::joined_a().await;
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let checker = Arc::new(ServedCallerCheck::for_term(
        audience(AUDIENCE),
        world.store.clone(),
        Arc::new(FakeAdminSessions::default()),
    ));
    let calls = Arc::new(AuthorityCalls::new(
        world.store.clone(),
        world.store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter::new()),
        Arc::new(SIGNER.clone()),
        nessa_enterprise::domain::AuthorityAddress::new(audience(AUDIENCE), pki.server_root_spki),
    ));
    let (addr, server) = spawn_real_authority_server(&pki, checker, calls, clock.clone()).await;

    let wrong_signer = Arc::new(OrgSigner::from_seed(99));
    let client = served_client(
        addr,
        wrong_signer,
        world.org_a.clone(),
        clock,
        pki.server_root_spki,
    );
    assert_eq!(
        client
            .apply(
                &world.org_a,
                Change::Leave {
                    organization: world.org_a.clone(),
                },
            )
            .await,
        ApplyAnswer::Refused(Refusal::NotPermitted)
    );
    assert_eq!(
        client
            .bind(&world.org_a, binding("sub-x"), None, named("Bob"))
            .await,
        OrgBindAnswer::Refused(Refusal::NotPermitted)
    );
    assert_eq!(
        client.view(&world.org_a, None).await,
        FeedAnswer::Unreachable
    );
    server.abort();
}

#[tokio::test]
async fn spec_entorg_024_pinned_from_invite() {
    use nessa_enterprise::application::{AuthorityFeed, FeedAnswer};
    use nessa_enterprise::domain::{InviteToken, ViewApplied};
    use nessa_enterprise::infrastructure::signer::receive;

    let pki = generate_pki("enterprise.example");
    let world = World::joined_a().await;
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let address =
        nessa_enterprise::domain::AuthorityAddress::new(audience(AUDIENCE), pki.server_root_spki);
    let checker = Arc::new(ServedCallerCheck::for_term(
        audience(AUDIENCE),
        world.store.clone(),
        Arc::new(FakeAdminSessions::default()),
    ));
    let calls = Arc::new(AuthorityCalls::new(
        world.store.clone(),
        world.store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter::new()),
        Arc::new(SIGNER.clone()),
        address.clone(),
    ));
    let (addr, server) = spawn_real_authority_server(&pki, checker, calls, clock.clone()).await;

    let token = InviteToken {
        enterprise: enterprise("ent-e"),
        enterprise_name: EnterpriseName::new("Acme").unwrap(),
        invite: invite("inv-pinned"),
        organization_name: OrgName::new("Org A").unwrap(),
        expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
        issued_at_ms: Milliseconds::new(NOW).unwrap(),
        authority: address,
        view_key: SIGNER.current_key().await.unwrap(),
    };
    let pins = nessa_enterprise::infrastructure::served::tls::TlsRootPins::single(
        *token.authority.tls_root_sha256(),
    );
    let client = nessa_enterprise::infrastructure::served::client::ServedAuthority::new(
        token.authority.clone(),
        pins,
        Arc::new(world.signer_a),
        world.org_a.clone(),
        clock,
    )
    .with_connect_addr(addr);

    let FeedAnswer::View(signed) = client.view(&world.org_a, None).await else {
        panic!("expected signed view");
    };
    let pinned_keys = token.pins(world.org_a.clone());
    let received = receive(None, &signed, &pinned_keys);
    assert!(matches!(received.view, ViewApplied::Applied(_)));
    assert!(signed
        .view
        .authority_tls_roots()
        .contains(&pki.server_root_spki));
    server.abort();
}

#[tokio::test]
async fn spec_entorg_024_wrong_tls_root_unreachable() {
    use nessa_enterprise::application::{AuthorityFeed, FeedAnswer};

    let pki = generate_pki("enterprise.example");
    let other_pki = generate_pki("enterprise.example");
    assert_ne!(pki.server_root_spki, other_pki.server_root_spki);

    let world = World::joined_a().await;
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let checker = Arc::new(ServedCallerCheck::for_term(
        audience(AUDIENCE),
        world.store.clone(),
        Arc::new(FakeAdminSessions::default()),
    ));
    let calls = Arc::new(AuthorityCalls::new(
        world.store.clone(),
        world.store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter::new()),
        Arc::new(SIGNER.clone()),
        nessa_enterprise::domain::AuthorityAddress::new(audience(AUDIENCE), pki.server_root_spki),
    ));
    let (addr, server) = spawn_real_authority_server(&pki, checker, calls, clock.clone()).await;

    let client = served_client(
        addr,
        Arc::new(world.signer_a),
        world.org_a.clone(),
        clock,
        other_pki.server_root_spki,
    );
    assert_eq!(
        client.view(&world.org_a, None).await,
        FeedAnswer::Unreachable
    );
    server.abort();
}

#[tokio::test]
async fn spec_entorg_024_join_port_mapping() {
    use nessa_enterprise::application::{JoinAnswer, JoinTarget};
    use nessa_enterprise::infrastructure::wire::{encode_response, Response};

    let pki = generate_pki("enterprise.example");
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let signer = Arc::new(OrgSigner::from_seed(20));

    let fixed_answer: Arc<std::sync::Mutex<Option<Answer>>> = Arc::new(std::sync::Mutex::new(None));
    let slot = fixed_answer.clone();
    let (addr, server) = spawn_mtls_server(
        &pki,
        Arc::new(move |_channel, text| {
            let req = decode_request(&text).unwrap();
            let answer = slot.lock().unwrap().clone().unwrap();
            let body = encode_response(&Response { id: req.id, answer })
                .unwrap()
                .to_string();
            (http::StatusCode::OK, body)
        }),
    )
    .await;

    let client = served_client(
        addr,
        signer.clone(),
        org("org-b"),
        clock,
        pki.server_root_spki,
    );
    let acceptance = Acceptance {
        invite: invite("inv-join"),
        enterprise: enterprise("ent-e"),
        organization: org("org-b"),
        current_enterprise: enterprise("solo-b"),
        keys: OrgKeys::new(vec![signer.key()]).unwrap(),
        origin: None,
        people: JoiningPeople::new(Vec::new()).unwrap(),
        accepted_by: person(1),
    };

    let cases: Vec<(Answer, JoinAnswer)> = vec![
        (
            Answer::Committed(Revision::new(4).unwrap()),
            JoinAnswer::Joined {
                enterprise: enterprise("ent-e"),
                revision: Revision::new(4).unwrap(),
            },
        ),
        (
            Answer::Error {
                code: ErrorCode::Refused(Refusal::OrganizationNotFree),
                message: "already joined".to_owned(),
            },
            JoinAnswer::Refused(Refusal::OrganizationNotFree),
        ),
        (
            Answer::Error {
                code: ErrorCode::Unauthenticated,
                message: "bad proof".to_owned(),
            },
            JoinAnswer::Refused(Refusal::NotPermitted),
        ),
        (
            Answer::Error {
                code: ErrorCode::UnknownEnterprise,
                message: "not served".to_owned(),
            },
            JoinAnswer::Refused(Refusal::AcceptanceStale),
        ),
        (
            Answer::Error {
                code: ErrorCode::Busy,
                message: "busy".to_owned(),
            },
            JoinAnswer::Busy,
        ),
        (
            Answer::Error {
                code: ErrorCode::Unavailable,
                message: "down".to_owned(),
            },
            JoinAnswer::Unreachable,
        ),
    ];

    for (wire_answer, expected) in cases {
        *fixed_answer.lock().unwrap() = Some(wire_answer);
        assert_eq!(client.join(acceptance.clone()).await, expected);
    }
    server.abort();
}

#[tokio::test]
async fn served_client_edge_cases_non_200_wrong_id_wrong_host_and_org_mismatch() {
    use nessa_enterprise::application::{
        ApplyAnswer, AuthorityApply, AuthorityFeed, FeedAnswer, JoinAnswer, OrgBindAnswer,
    };
    use nessa_enterprise::domain::ShareSubject;
    use nessa_enterprise::infrastructure::wire::{encode_response, Response};

    let pki = generate_pki("enterprise.example");
    let wrong_host_pki = generate_pki("other.example");
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let signer = Arc::new(OrgSigner::from_seed(10));

    let (status_addr, status_srv) = spawn_mtls_server(
        &pki,
        Arc::new(|_channel, _text| (http::StatusCode::INTERNAL_SERVER_ERROR, "{}".to_owned())),
    )
    .await;
    let status_client = served_client(
        status_addr,
        signer.clone(),
        org("org-a"),
        clock.clone(),
        pki.server_root_spki,
    );
    assert_eq!(
        status_client.view(&org("org-a"), None).await,
        FeedAnswer::Unreachable
    );
    status_srv.abort();

    let (id_addr, id_srv) = spawn_mtls_server(
        &pki,
        Arc::new(|_channel, _text| {
            let body = encode_response(&Response {
                id: "wrong-id".to_owned(),
                answer: Answer::NotModified,
            })
            .unwrap()
            .to_string();
            (http::StatusCode::OK, body)
        }),
    )
    .await;
    let id_client = served_client(
        id_addr,
        signer.clone(),
        org("org-a"),
        clock.clone(),
        pki.server_root_spki,
    );
    assert_eq!(
        id_client.view(&org("org-a"), None).await,
        FeedAnswer::Unreachable
    );
    id_srv.abort();

    let (host_addr, host_srv) = spawn_mtls_server(
        &wrong_host_pki,
        Arc::new(|_channel, _text| (http::StatusCode::OK, "{}".to_owned())),
    )
    .await;
    let host_client = served_client(
        host_addr,
        signer.clone(),
        org("org-a"),
        clock.clone(),
        wrong_host_pki.server_root_spki,
    );
    assert_eq!(
        host_client.view(&org("org-a"), None).await,
        FeedAnswer::Unreachable
    );
    host_srv.abort();

    assert_eq!(
        host_client
            .apply(
                &org("org-b"),
                Change::Leave {
                    organization: org("org-b"),
                },
            )
            .await,
        ApplyAnswer::Refused(Refusal::NotPermitted)
    );
    assert_eq!(
        host_client
            .bind(&org("org-b"), binding("sub-1"), None, named("Alice"))
            .await,
        OrgBindAnswer::Refused(Refusal::NotPermitted)
    );
    assert_eq!(
        host_client
            .apply(
                &org("org-a"),
                Change::Offer {
                    resource_org: org("org-b"),
                    subject: ShareSubject::Person(person(1)),
                    offer_revision: Revision::new(1).unwrap(),
                },
            )
            .await,
        ApplyAnswer::Refused(Refusal::NotPermitted)
    );
    assert_eq!(
        nessa_enterprise::application::join_answer(
            enterprise("ent-e"),
            Answer::Error {
                code: ErrorCode::Conflict,
                message: "conflict".to_owned(),
            },
        ),
        JoinAnswer::Unreachable
    );
}

#[test]
fn spec_entorg_028_admin_relay_mapping_matches_contract() {
    use nessa_enterprise::application::{admin_relay_answer, AdminRelayAnswer};
    use nessa_enterprise::domain::{AuthorityAddress, InviteRef, InviteToken};

    let current = Revision::new(4).unwrap();
    let next = Revision::new(5).unwrap();
    let inv_id = invite("inv-map-1");
    let inv_ref = InviteRef::of(&inv_id);
    let token = Box::new(InviteToken {
        enterprise: enterprise("ent-e"),
        enterprise_name: EnterpriseName::new("Acme").unwrap(),
        invite: inv_id,
        organization_name: OrgName::new("Beta").unwrap(),
        expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
        issued_at_ms: Milliseconds::new(NOW).unwrap(),
        authority: AuthorityAddress::new(audience(AUDIENCE), [0x11; 32]),
        view_key: SIGNER.key().unwrap(),
    });

    assert_eq!(
        admin_relay_answer(Answer::Committed(next), current),
        AdminRelayAnswer::Committed(next)
    );
    assert_eq!(
        admin_relay_answer(Answer::Unchanged, current),
        AdminRelayAnswer::Committed(current)
    );
    assert_eq!(
        admin_relay_answer(
            Answer::Invited {
                revision: next,
                invite: inv_ref.clone(),
                token: token.clone(),
            },
            current,
        ),
        AdminRelayAnswer::Invited {
            revision: next,
            invite: inv_ref,
            token,
        }
    );
    assert_eq!(
        admin_relay_answer(
            Answer::Error {
                code: ErrorCode::Refused(Refusal::NotPermitted),
                message: "forbidden".to_owned(),
            },
            current,
        ),
        AdminRelayAnswer::Refused(Refusal::NotPermitted)
    );
    assert_eq!(
        admin_relay_answer(
            Answer::Error {
                code: ErrorCode::SessionInvalid,
                message: "session".to_owned(),
            },
            current,
        ),
        AdminRelayAnswer::SessionInvalid
    );
    assert_eq!(
        admin_relay_answer(
            Answer::Error {
                code: ErrorCode::Conflict,
                message: "conflict".to_owned(),
            },
            current,
        ),
        AdminRelayAnswer::Conflict
    );
    for code in [
        ErrorCode::Unauthenticated,
        ErrorCode::UnknownEnterprise,
        ErrorCode::Busy,
        ErrorCode::Unavailable,
        ErrorCode::Malformed,
    ] {
        assert_eq!(
            admin_relay_answer(
                Answer::Error {
                    code,
                    message: "err".to_owned(),
                },
                current,
            ),
            AdminRelayAnswer::Unavailable
        );
    }
    assert_eq!(
        admin_relay_answer(Answer::NotModified, current),
        AdminRelayAnswer::Unavailable
    );
}

#[tokio::test]
async fn spec_entorg_028_served_authority_relays_admin_over_mtls() {
    use nessa_enterprise::application::{AdminCaller, AdminRelayAnswer, AuthorityAdmin};

    let pki = generate_pki("enterprise.example");
    let world = World::joined_a().await;
    let clock = Arc::new(TestClock::default());
    clock.set(NOW);
    let rev = world
        .store
        .read(&enterprise("ent-e"))
        .await
        .unwrap()
        .unwrap()
        .revision();
    let change = AdminChange::Invite {
        organization_name: OrgName::new("Gamma").unwrap(),
        expires_at_ms: Milliseconds::new(NOW + 60_000).unwrap(),
    };
    let intent = admin_intent(&enterprise("ent-e"), &audience(AUDIENCE), &change, rev);
    let sessions = FakeAdminSessions::default().allow(
        "tok-admin-relay",
        identity(),
        b64(&intent),
        binding("founder-sub"),
    );
    let checker = Arc::new(ServedCallerCheck::for_term(
        audience(AUDIENCE),
        world.store.clone(),
        Arc::new(sessions),
    ));
    let (addr, server) =
        spawn_real_authority_server(&pki, checker, Arc::new(world.calls), clock.clone()).await;
    let client = served_client(
        addr,
        Arc::new(world.signer_a),
        world.org_a.clone(),
        clock,
        pki.server_root_spki,
    );

    assert_eq!(
        client
            .relay_admin(
                &enterprise("ent-e"),
                AdminCaller::Local(world.founder.clone()),
                rev,
                change.clone(),
            )
            .await,
        AdminRelayAnswer::SessionInvalid
    );

    let answer = client
        .relay_admin(
            &enterprise("ent-e"),
            AdminCaller::Token("tok-admin-relay"),
            rev,
            change,
        )
        .await;
    match answer {
        AdminRelayAnswer::Invited {
            revision,
            invite,
            token,
        } => {
            assert_eq!(revision, rev.next().unwrap());
            assert_eq!(
                invite,
                nessa_enterprise::domain::InviteRef::of(&token.invite)
            );
            assert_eq!(token.organization_name.as_str(), "Gamma");
        }
        other => panic!("expected Invited, got {other:?}"),
    }

    server.abort();
}
