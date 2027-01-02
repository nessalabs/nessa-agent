use super::groups::{call, code, registry, session};
use nessa_auth::domain::MembershipRole;
use serde_json::json;

async fn members(
    state: &super::state::ProductRouteState,
    session: &nessa_auth::application::session::AuthenticatedSession,
) -> (u64, serde_json::Value) {
    let listed = call(state, session, "groups.list", json!({}))
        .await
        .unwrap();
    let root = listed["items"][0]["groupId"].as_str().unwrap().to_owned();
    let read = call(
        state,
        session,
        "groups.listMembers",
        json!({"groupId": root}),
    )
    .await
    .unwrap();
    (read["revision"].as_u64().unwrap(), read["items"].clone())
}

#[tokio::test]
async fn an_admin_renames_anyone_at_the_revision_they_read() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session(MembershipRole::Admin, registry(&directory)).await;
    let (revision, _) = members(&state, &session).await;
    let renamed = call(
        &state,
        &session,
        "people.rename",
        json!({"ifRevision": revision, "principalId": "reader", "displayName": "Grace Hopper"}),
    )
    .await
    .unwrap();
    assert_eq!(renamed, json!({"revision": revision + 1}));
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "people.rename",
                json!({"ifRevision": revision, "principalId": "principal", "displayName": "Ada L"}),
            )
            .await
        ),
        "revision_moved"
    );
    call(
        &state,
        &session,
        "people.rename",
        json!({"ifRevision": revision + 1, "principalId": "principal", "displayName": "Ada L"}),
    )
    .await
    .expect("an admin renames themselves");
    let (_, listed) = members(&state, &session).await;
    let names: Vec<_> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|member| member["displayName"].clone())
        .collect();
    assert_eq!(names, vec![json!("Ada L"), json!("Grace Hopper")]);
    for (params, refused) in [
        (
            json!({"ifRevision": revision + 2, "principalId": "reader", "displayName": " Grace"}),
            "invalid_request",
        ),
        (
            json!({"ifRevision": revision + 2, "principalId": "reader", "displayName": ""}),
            "invalid_request",
        ),
        (
            json!({"ifRevision": revision + 2, "principalId": "reader", "displayName": "a".repeat(65)}),
            "invalid_request",
        ),
        (
            json!({"ifRevision": revision + 2, "principalId": "nobody", "displayName": "Ghost"}),
            "person_not_found",
        ),
    ] {
        assert_eq!(
            code(call(&state, &session, "people.rename", params.clone()).await),
            refused,
            "{params}"
        );
    }
}

#[tokio::test]
async fn a_member_is_forbidden_to_rename_anyone_themselves_included() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session(MembershipRole::Member, registry(&directory)).await;
    assert_eq!(
        crate::product::method_list::action_for_method("people.rename"),
        Some("organization.manage")
    );
    for person in ["principal", "reader"] {
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "people.rename",
                    json!({"ifRevision": 1, "principalId": person, "displayName": "Me"}),
                )
                .await
            ),
            "not_allowed",
            "{person}"
        );
    }
}

#[tokio::test]
async fn spec_entorg_035_a_member_is_refused_the_waiting_invite() {
    let method = "enterprise.getWaitingInvite";
    assert_eq!(
        crate::product::method_list::action_for_method(method),
        Some("organization.manage")
    );
    for (role, answer) in [
        (MembershipRole::Member, "not_allowed"),
        (MembershipRole::Admin, "not_supported"),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let (state, session) = session(role, registry(&directory)).await;
        let said = code(call(&state, &session, method, json!(null)).await);
        assert_eq!(said, answer, "{role:?}");
    }
}

mod hosted {
    use super::super::groups::{call, code, registry, session_without_areas, with_people_area};
    use super::super::socket::{close_reason, current_identity};
    use super::super::state::ProductRouteState;
    use nessa_auth::application::directory_feed::{
        ApplyOutcome, DirectoryMember, DirectorySnapshot, FeedCursor, SnapshotKind,
    };
    use nessa_auth::application::hosted_people::{
        HostedPeopleError, InviteId, InviteRequest, MemberManagement, ProviderInvite,
        INVITE_ID_PATTERN, MAX_INVITE_ID_BYTES,
    };
    use nessa_auth::application::identity_verifier::{
        Admission, Admitted, ExternalIdentity, ExternalMembers, ExternalProfile, ExternalRole,
        HostedCredentials, IdentityVerifier, ListingNudge, MembershipSource, PresentedToken,
        SignInDescriptor,
    };
    use nessa_auth::application::managed_people::ManagedPeople;
    use nessa_auth::application::ports::{
        AccessError, AccessReader, CredentialEvidence, PortFuture,
    };
    use nessa_auth::application::session::{AuthenticateSession, AuthenticatedSession};
    use nessa_auth::domain::MembershipRole;
    use nessa_auth_adapters::local::{PeopleStore, RegistryFile, SignInStore};
    use nessa_gateway_people::Roster;
    use nessa_product_values::shapes::ConnectionCloseReason;
    use serde_json::{json, Value};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    const NOW: u64 = 100;
    const FOURTEEN_DAYS: u64 = 14 * 24 * 60 * 60;
    const ROSTER_METHODS: [&str; 6] = [
        "invites.create",
        "invites.list",
        "invites.revoke",
        "people.remove",
        "people.restore",
        "people.setRole",
    ];

    fn well_formed(method: &str) -> Value {
        match method {
            "invites.create" => json!({"email": "grace@example.com", "role": "member"}),
            "invites.list" => json!({}),
            "invites.revoke" => json!({"inviteId": "inv_1"}),
            "people.remove" => json!({"principalId": "reader"}),
            _ => json!({"principalId": "reader", "role": "member"}),
        }
    }

    async fn under(
        source: Option<MembershipSource>,
        role: MembershipRole,
        directory: &tempfile::TempDir,
    ) -> (ProductRouteState, AuthenticatedSession, Arc<RegistryFile>) {
        let store = registry(directory);
        let (state, session) = session_without_areas(role, store.clone()).await;
        let roster = source.map(|source| Roster {
            people: Arc::new(PeopleStore::new(Arc::clone(&store))),
            source,
            epoch: 1,
        });
        (
            with_people_area(
                state,
                Arc::new(nessa_auth_adapters::local::GroupStore::new(Arc::clone(
                    &store,
                ))),
                roster,
            ),
            session,
            store,
        )
    }

    struct Provider;

    impl IdentityVerifier for Provider {
        fn verify<'a>(
            &'a self,
            token: &'a CredentialEvidence,
            _now: u64,
        ) -> PortFuture<'a, ExternalIdentity> {
            Box::pin(async move {
                let subject = String::from_utf8(token.expose_bytes().to_vec())
                    .map_err(|_| AccessError::InvalidCredential)?;
                Ok(ExternalIdentity {
                    issuer: "https://id.example".into(),
                    profile: ExternalProfile {
                        display_name: None,
                        email: Some(format!("{subject}@example.com")),
                    },
                    subject,
                    organization: "acme".into(),
                    role: ExternalRole::Admin,
                    issued_at: NOW,
                    expires_at: NOW + 1_000,
                })
            })
        }

        fn descriptor(&self) -> SignInDescriptor {
            SignInDescriptor {
                issuer: "https://id.example".into(),
                client_id: "client".into(),
                audience: "gateway".into(),
                scopes: vec!["openid".into(), "email".into()],
                authorize_parameters: vec![],
                presented_token: PresentedToken::IdToken,
            }
        }
    }

    fn served_by(state: &ProductRouteState, store: &Arc<RegistryFile>) -> ProductRouteState {
        let mut real = state.clone();
        real.access = Arc::new(SignInStore::new(Arc::clone(store)));
        real
    }

    async fn sign_in(
        state: &ProductRouteState,
        store: &Arc<RegistryFile>,
        subject: &str,
    ) -> Result<AuthenticatedSession, AccessError> {
        let hosted = HostedCredentials {
            identity: Arc::new(Provider),
            members: Arc::new(PeopleStore::new(Arc::clone(store))),
            clock: state.clock.clone(),
            epoch: 1,
            source: MembershipSource::Roster,
            nudge: None,
            caught_up: Arc::new(AtomicBool::new(true)),
            enterprise: std::sync::RwLock::new(None),
            client_id: String::new(),
        };
        AuthenticateSession {
            policy: state.policy.as_ref(),
            verifier: &hosted,
            access: &SignInStore::new(Arc::clone(store)),
            clock: state.clock.as_ref(),
        }
        .execute(
            &CredentialEvidence::new(subject.as_bytes().to_vec()).unwrap(),
            state.audience(),
        )
        .await
    }

    #[tokio::test]
    async fn membership_names_the_source_and_is_absent_without_an_identity_provider() {
        for (source, wire) in [
            (MembershipSource::Feed, "feed"),
            (MembershipSource::Listing, "listing"),
            (MembershipSource::Roster, "roster"),
            (MembershipSource::Token, "token"),
        ] {
            let directory = tempfile::tempdir().unwrap();
            let (state, session, _) = under(Some(source), MembershipRole::Admin, &directory).await;
            assert_eq!(
                call(
                    &state,
                    &session,
                    "organization.getMembershipSource",
                    json!({})
                )
                .await,
                Ok(json!({"source": wire, "managed": source == MembershipSource::Roster}))
            );
        }
        let directory = tempfile::tempdir().unwrap();
        let (state, session, _) = under(None, MembershipRole::Admin, &directory).await;
        assert_eq!(
            call(
                &state,
                &session,
                "organization.getMembershipSource",
                json!({})
            )
            .await,
            Ok(json!({"managed": false}))
        );
    }

    #[derive(Default)]
    struct Pool {
        invited: Mutex<Vec<ProviderInvite>>,
        calls: Mutex<Vec<String>>,
        refusal: Mutex<Option<HostedPeopleError>>,
    }

    impl Pool {
        fn called(&self, call: String) -> Result<(), HostedPeopleError> {
            self.calls.lock().unwrap().push(call);
            match *self.refusal.lock().unwrap() {
                Some(refusal) => Err(refusal),
                None => Ok(()),
            }
        }
    }

    fn role_text(role: ExternalRole) -> &'static str {
        match role {
            ExternalRole::Admin => "admin",
            ExternalRole::Member => "member",
        }
    }

    impl MemberManagement for Pool {
        fn issuer(&self) -> &str {
            "https://id.example"
        }

        fn invite<'a>(
            &'a self,
            request: &'a InviteRequest,
        ) -> PortFuture<'a, String, HostedPeopleError> {
            Box::pin(async move {
                self.called(format!("invite {}", request.email.as_str()))?;
                let mut invited = self.invited.lock().unwrap();
                let subject = format!("pool-{}", invited.len() + 1);
                invited.push(ProviderInvite {
                    subject: subject.clone(),
                    email: request.email.clone(),
                    role: request.role,
                    display_name: request.display_name.clone(),
                    at: NOW,
                });
                Ok(subject)
            })
        }

        fn invited(&self) -> PortFuture<'_, Vec<ProviderInvite>, HostedPeopleError> {
            Box::pin(async move {
                self.called("invited".into())?;
                Ok(self.invited.lock().unwrap().clone())
            })
        }

        fn withdraw<'a>(&'a self, subject: &'a str) -> PortFuture<'a, (), HostedPeopleError> {
            Box::pin(async move { self.called(format!("withdraw {subject}")) })
        }

        fn remove<'a>(&'a self, subject: &'a str) -> PortFuture<'a, (), HostedPeopleError> {
            Box::pin(async move { self.called(format!("remove {subject}")) })
        }

        fn restore<'a>(
            &'a self,
            subject: &'a str,
            role: ExternalRole,
        ) -> PortFuture<'a, (), HostedPeopleError> {
            Box::pin(async move { self.called(format!("restore {subject} {}", role_text(role))) })
        }

        fn set_role<'a>(
            &'a self,
            subject: &'a str,
            role: ExternalRole,
        ) -> PortFuture<'a, (), HostedPeopleError> {
            Box::pin(async move { self.called(format!("setRole {subject} {}", role_text(role))) })
        }
    }

    #[derive(Default)]
    struct Nudged(AtomicUsize);

    impl ListingNudge for Nudged {
        fn nudge(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    async fn under_a_managed_listing(
        directory: &tempfile::TempDir,
    ) -> (
        ProductRouteState,
        AuthenticatedSession,
        Arc<RegistryFile>,
        Arc<Pool>,
        Arc<Nudged>,
    ) {
        let store = registry(directory);
        let (state, session) = session_without_areas(MembershipRole::Admin, store.clone()).await;
        let pool = Arc::new(Pool::default());
        let nudged = Arc::new(Nudged::default());
        let roster = Roster {
            people: Arc::new(ManagedPeople {
                provider: pool.clone(),
                requests: Arc::new(PeopleStore::new(Arc::clone(&store))),
                nudge: nudged.clone(),
            }),
            source: MembershipSource::Listing,
            epoch: 1,
        };
        let state = with_people_area(
            state,
            Arc::new(nessa_auth_adapters::local::GroupStore::new(Arc::clone(
                &store,
            ))),
            Some(roster),
        );
        (state, session, store, pool, nudged)
    }

    async fn listed(store: &Arc<RegistryFile>, subject: &str) -> String {
        let people = PeopleStore::new(Arc::clone(store));
        let snapshot = DirectorySnapshot {
            issuer: "https://id.example".into(),
            organization: "acme".into(),
            kind: SnapshotKind::Listing,
            members: vec![DirectoryMember {
                subject: subject.into(),
                role: ExternalRole::Member,
                profile: ExternalProfile::default(),
            }],
            cursor: Some(FeedCursor::listing("one").unwrap()),
            taken_at: NOW,
        };
        assert_eq!(
            people.resync(None, &snapshot, 1).await,
            Ok(ApplyOutcome::Applied)
        );
        let identity = Provider
            .verify(
                &CredentialEvidence::new(subject.as_bytes().to_vec()).unwrap(),
                NOW,
            )
            .await
            .unwrap();
        let admission = Admission {
            epoch: 1,
            source: MembershipSource::Listing,
            at: NOW,
            enterprise_person: None,
        };
        let audience = nessa_auth::domain::AudienceId::new("gateway").unwrap();
        let Admitted::Credential(credential) = people
            .admit(&identity, &audience, &admission)
            .await
            .unwrap()
        else {
            panic!("the list shows this person");
        };
        AccessReader::read(&SignInStore::new(Arc::clone(store)), &credential)
            .await
            .unwrap()
            .membership
            .principal_id()
            .as_str()
            .to_owned()
    }

    #[tokio::test]
    async fn spec_idp_006_a_managed_listing_sends_every_method_to_the_provider() {
        let directory = tempfile::tempdir().unwrap();
        let (state, session, store, pool, nudged) = under_a_managed_listing(&directory).await;
        assert_eq!(
            call(
                &state,
                &session,
                "organization.getMembershipSource",
                json!({})
            )
            .await,
            Ok(json!({"source": "listing", "managed": true}))
        );
        let person = listed(&store, "sub-grace").await;
        assert_eq!(
            call(
                &state,
                &session,
                "invites.create",
                json!({"email": "Ned@Example.com", "role": "admin", "displayName": "Ned"})
            )
            .await,
            Ok(json!({"inviteId": "sub_pool-1"}))
        );
        assert_eq!(
            call(&state, &session, "invites.list", json!({})).await,
            Ok(json!({"items": [{
                "inviteId": "sub_pool-1",
                "email": "ned@example.com",
                "role": "admin",
                "displayName": "Ned",
                "invitedAtSeconds": NOW,
            }]}))
        );
        for (method, params) in [
            ("invites.revoke", json!({"inviteId": "sub_pool-1"})),
            (
                "people.setRole",
                json!({"principalId": person, "role": "admin"}),
            ),
            ("people.remove", json!({"principalId": person})),
            (
                "people.restore",
                json!({"principalId": person, "role": "member"}),
            ),
        ] {
            assert_eq!(
                call(&state, &session, method, params).await,
                Ok(json!({})),
                "{method}"
            );
        }
        assert_eq!(
            *pool.calls.lock().unwrap(),
            [
                "invite ned@example.com",
                "invited",
                "withdraw pool-1",
                "setRole sub-grace admin",
                "remove sub-grace",
                "restore sub-grace member",
            ]
        );
        assert_eq!(nudged.0.load(Ordering::SeqCst), 5);
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "invites.revoke",
                    json!({"inviteId": "inv_1"})
                )
                .await
            ),
            "invite_not_found"
        );
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "people.remove",
                    json!({"principalId": "reader"})
                )
                .await
            ),
            "person_not_found"
        );
        assert_eq!(pool.calls.lock().unwrap().len(), 6);
    }

    #[tokio::test]
    async fn spec_idp_006_each_provider_refusal_has_its_wire_code() {
        let directory = tempfile::tempdir().unwrap();
        let (state, session, store, pool, _) = under_a_managed_listing(&directory).await;
        let person = listed(&store, "sub-grace").await;
        let invite = ("invites.create", well_formed("invites.create"));
        let withdraw = ("invites.revoke", json!({"inviteId": "sub_sub-grace"}));
        let remove = ("people.remove", json!({ "principalId": person }));
        for ((method, params), refusal, wire) in [
            (&invite, HostedPeopleError::Invalid, "invalid_request"),
            (
                &invite,
                HostedPeopleError::Conflict,
                "person_standing_conflict",
            ),
            (&invite, HostedPeopleError::Capacity, "person_limit_reached"),
            (&invite, HostedPeopleError::Unavailable, "unavailable"),
            (
                &invite,
                HostedPeopleError::ManagedByProvider,
                "membership_managed_by_provider",
            ),
            (&withdraw, HostedPeopleError::NotFound, "invite_not_found"),
            (&remove, HostedPeopleError::NotFound, "person_not_found"),
            (&remove, HostedPeopleError::LastAdmin, "person_last_admin"),
        ] {
            *pool.refusal.lock().unwrap() = Some(refusal);
            assert_eq!(
                code(call(&state, &session, method, params.clone()).await),
                wire,
                "{method} {refusal:?}"
            );
        }
    }

    #[tokio::test]
    async fn spec_idp_006_provider_invites_page_by_their_subject() {
        let directory = tempfile::tempdir().unwrap();
        let (state, session, _, _, _) = under_a_managed_listing(&directory).await;
        for number in 1..=34 {
            call(
                &state,
                &session,
                "invites.create",
                json!({"email": format!("person{number}@example.com"), "role": "member"}),
            )
            .await
            .unwrap();
        }
        let ids = |page: &Value| -> Vec<String> {
            page["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|invite| invite["inviteId"].as_str().unwrap().to_owned())
                .collect()
        };
        let first = call(&state, &session, "invites.list", json!({}))
            .await
            .unwrap();
        let mut every: Vec<String> = (1..=34)
            .map(|number| format!("sub_pool-{number}"))
            .collect();
        every.sort();
        assert_eq!(ids(&first), every[..32]);
        assert_eq!(first["next"], every[31]);
        let second = call(
            &state,
            &session,
            "invites.list",
            json!({"after": first["next"]}),
        )
        .await
        .unwrap();
        assert_eq!(ids(&second), every[32..]);
        assert_eq!(second.get("next"), None);
    }

    #[test]
    fn spec_idp_006_the_schema_carries_the_invite_id_the_registry_parses() {
        let schema: Value =
            serde_json::from_str(nessa_contract_people::schema::SCHEMA_JSON).unwrap();
        let sites = [
            ("PersonInvite", "inviteId"),
            ("InvitesCreateResult", "inviteId"),
            ("InvitesRevokeParams", "inviteId"),
            ("InvitesListParams", "after"),
            ("InvitesListResult", "next"),
        ];
        for (shape, field) in sites {
            let site = &schema["$defs"][shape]["properties"][field];
            assert_eq!(site["pattern"], INVITE_ID_PATTERN, "{shape}.{field}");
            assert_eq!(site["maxLength"], MAX_INVITE_ID_BYTES, "{shape}.{field}");
        }
        for (id, parses) in [
            ("inv_1", true),
            ("inv_01", false),
            ("sub_3f1c-9a", true),
            ("sub_a.b:c_d", true),
            ("sub_", false),
            ("sub_a b", false),
            ("sub_a/b", false),
            ("user_1", false),
        ] {
            assert_eq!(InviteId::parse(id).is_some(), parses, "{id}");
        }
        assert!(InviteId::parse(&format!("sub_{}", "a".repeat(128))).is_some());
        assert!(InviteId::parse(&format!("sub_{}", "a".repeat(129))).is_none());
    }

    #[tokio::test]
    async fn a_member_is_forbidden_every_hosted_people_method() {
        let directory = tempfile::tempdir().unwrap();
        let (state, session, _) = under(
            Some(MembershipSource::Roster),
            MembershipRole::Member,
            &directory,
        )
        .await;
        for method in ["organization.getMembershipSource"]
            .into_iter()
            .chain(ROSTER_METHODS)
        {
            assert_eq!(
                crate::product::method_list::action_for_method(method),
                Some("organization.manage"),
                "{method}"
            );
            assert_eq!(
                code(call(&state, &session, method, well_formed(method)).await),
                "not_allowed",
                "{method}"
            );
        }
    }

    #[tokio::test]
    async fn every_roster_method_is_refused_where_the_provider_manages_membership() {
        for source in [
            Some(MembershipSource::Feed),
            Some(MembershipSource::Listing),
            Some(MembershipSource::Token),
            None,
        ] {
            let directory = tempfile::tempdir().unwrap();
            let (state, session, _) = under(source, MembershipRole::Admin, &directory).await;
            for method in ROSTER_METHODS {
                assert_eq!(
                    code(call(&state, &session, method, well_formed(method)).await),
                    "membership_managed_by_provider",
                    "{source:?} {method}"
                );
            }
        }
    }

    #[tokio::test]
    async fn an_admin_invites_lists_and_withdraws_on_the_roster() {
        let directory = tempfile::tempdir().unwrap();
        let (state, session, _) = under(
            Some(MembershipSource::Roster),
            MembershipRole::Admin,
            &directory,
        )
        .await;
        assert_eq!(
            call(&state, &session, "invites.list", json!({})).await,
            Ok(json!({"items": []}))
        );
        let invited = call(
            &state,
            &session,
            "invites.create",
            json!({"email": " Grace@Example.COM ", "role": "admin", "displayName": "Grace Hopper"}),
        )
        .await
        .unwrap();
        assert_eq!(invited, json!({"inviteId": "inv_1"}));
        let plain = call(
            &state,
            &session,
            "invites.create",
            json!({"email": "linus@example.com", "role": "member"}),
        )
        .await
        .unwrap();
        assert_eq!(plain, json!({"inviteId": "inv_2"}));
        assert_eq!(
            call(&state, &session, "invites.list", json!({})).await,
            Ok(json!({"items": [
                {
                    "inviteId": "inv_1",
                    "email": "grace@example.com",
                    "role": "admin",
                    "displayName": "Grace Hopper",
                    "invitedBy": "principal",
                    "invitedAtSeconds": NOW,
                    "expiresAtSeconds": NOW + FOURTEEN_DAYS,
                },
                {
                    "inviteId": "inv_2",
                    "email": "linus@example.com",
                    "role": "member",
                    "invitedBy": "principal",
                    "invitedAtSeconds": NOW,
                    "expiresAtSeconds": NOW + FOURTEEN_DAYS,
                },
            ]}))
        );
        for malformed in [
            json!({"email": "grace", "role": "member"}),
            json!({"email": "a b@example.com", "role": "member"}),
            json!({"email": "grace@example.com", "role": "owner"}),
            json!({"email": "grace@example.com"}),
            json!({"email": "grace@example.com", "role": "member", "displayName": " Grace"}),
            json!({"email": "grace@example.com", "role": "member", "extra": true}),
        ] {
            assert_eq!(
                code(call(&state, &session, "invites.create", malformed.clone()).await),
                "invalid_request",
                "{malformed}"
            );
        }
        assert_eq!(
            call(
                &state,
                &session,
                "invites.revoke",
                json!({"inviteId": "inv_1"})
            )
            .await,
            Ok(json!({}))
        );
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "invites.revoke",
                    json!({"inviteId": "inv_1"})
                )
                .await
            ),
            "invite_not_found"
        );
        for malformed in ["1", "inv_01", "inv_", "invite"] {
            assert_eq!(
                code(
                    call(
                        &state,
                        &session,
                        "invites.revoke",
                        json!({"inviteId": malformed})
                    )
                    .await
                ),
                "invalid_request",
                "{malformed}"
            );
        }
        let left = call(&state, &session, "invites.list", json!({}))
            .await
            .unwrap();
        assert_eq!(left["items"].as_array().unwrap().len(), 1);
        assert_eq!(left["items"][0]["inviteId"], "inv_2");
    }

    #[tokio::test]
    async fn waiting_invites_are_read_a_page_at_a_time_in_the_order_they_were_made() {
        let directory = tempfile::tempdir().unwrap();
        let (state, session, _) = under(
            Some(MembershipSource::Roster),
            MembershipRole::Admin,
            &directory,
        )
        .await;
        for number in 1..=34 {
            call(
                &state,
                &session,
                "invites.create",
                json!({"email": format!("person{number}@example.com"), "role": "member"}),
            )
            .await
            .unwrap();
        }
        call(
            &state,
            &session,
            "invites.revoke",
            json!({"inviteId": "inv_32"}),
        )
        .await
        .unwrap();
        let ids = |page: &Value| -> Vec<String> {
            page["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|invite| invite["inviteId"].as_str().unwrap().to_owned())
                .collect()
        };
        let first = call(&state, &session, "invites.list", json!({}))
            .await
            .unwrap();
        let expected: Vec<String> = (1..=33)
            .filter(|number| *number != 32)
            .map(|number| format!("inv_{number}"))
            .collect();
        assert_eq!(ids(&first), expected);
        assert_eq!(first["next"], "inv_33");
        let second = call(
            &state,
            &session,
            "invites.list",
            json!({"after": first["next"]}),
        )
        .await
        .unwrap();
        assert_eq!(second, {
            let mut last = call(&state, &session, "invites.list", json!({"after": "inv_32"}))
                .await
                .unwrap();
            last["items"].as_array_mut().unwrap().remove(0);
            last
        });
        assert_eq!(ids(&second), ["inv_34"]);
        assert_eq!(second.get("next"), None);
        for malformed in [
            json!({"after": "33"}),
            json!({"after": 33}),
            json!({"limit": 1}),
        ] {
            assert_eq!(
                code(call(&state, &session, "invites.list", malformed.clone()).await),
                "invalid_request",
                "{malformed}"
            );
        }
    }

    #[tokio::test]
    async fn spec_idp_010_removing_a_person_ends_their_session_but_never_the_only_admins() {
        let directory = tempfile::tempdir().unwrap();
        let (state, session, store) = under(
            Some(MembershipSource::Roster),
            MembershipRole::Admin,
            &directory,
        )
        .await;
        let real = served_by(&state, &store);
        assert!(sign_in(&state, &store, "grace").await.is_err());
        call(
            &state,
            &session,
            "invites.create",
            json!({"email": "grace@example.com", "role": "member"}),
        )
        .await
        .unwrap();
        let grace = sign_in(&state, &store, "grace").await.unwrap();
        let person = grace.context().principal_id().as_str().to_owned();
        assert!(current_identity(&real, &grace).await.is_ok());
        assert_eq!(
            call(&state, &session, "invites.list", json!({})).await,
            Ok(json!({"items": []}))
        );

        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "people.restore",
                    json!({"principalId": person, "role": "member"})
                )
                .await
            ),
            "person_standing_conflict"
        );
        assert_eq!(
            call(
                &state,
                &session,
                "people.setRole",
                json!({"principalId": person, "role": "admin"})
            )
            .await,
            Ok(json!({}))
        );
        assert!(current_identity(&real, &grace).await.is_ok());

        for (method, asks) in [
            ("people.remove", json!({"principalId": person})),
            (
                "people.setRole",
                json!({"principalId": person, "role": "member"}),
            ),
        ] {
            assert_eq!(
                code(call(&state, &session, method, asks).await),
                "person_last_admin",
                "{method} of the only admin"
            );
        }
        assert!(current_identity(&real, &grace).await.is_ok());
        call(
            &state,
            &session,
            "invites.create",
            json!({"email": "ada@example.com", "role": "admin"}),
        )
        .await
        .unwrap();
        sign_in(&state, &store, "ada").await.unwrap();

        assert_eq!(
            call(
                &state,
                &session,
                "people.remove",
                json!({"principalId": person})
            )
            .await,
            Ok(json!({}))
        );
        let lost = current_identity(&real, &grace).await.err().unwrap();
        assert_eq!(close_reason(lost), ConnectionCloseReason::AuthorizationLost);
        assert!(sign_in(&state, &store, "grace").await.is_err());
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "people.setRole",
                    json!({"principalId": person, "role": "member"})
                )
                .await
            ),
            "person_standing_conflict"
        );

        assert_eq!(
            call(
                &state,
                &session,
                "people.restore",
                json!({"principalId": person, "role": "member"})
            )
            .await,
            Ok(json!({}))
        );
        let back = sign_in(&state, &store, "grace").await.unwrap();
        assert_eq!(back.context().principal_id().as_str(), person);
        assert!(current_identity(&real, &back).await.is_ok());

        for method in ["people.remove", "people.restore", "people.setRole"] {
            assert_eq!(
                code(
                    call(
                        &state,
                        &session,
                        method,
                        json!({"principalId": "nobody", "role": "member"})
                    )
                    .await
                ),
                if method == "people.remove" {
                    "invalid_request"
                } else {
                    "person_not_found"
                },
                "{method}"
            );
        }
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "people.remove",
                    json!({"principalId": "nobody"})
                )
                .await
            ),
            "person_not_found"
        );
    }

    #[tokio::test]
    async fn a_deposed_gateway_answers_unavailable() {
        let directory = tempfile::tempdir().unwrap();
        let store = registry(&directory);
        let (state, session) = session_without_areas(MembershipRole::Admin, store.clone()).await;
        let led_at = |epoch| {
            let roster = Roster {
                people: Arc::new(PeopleStore::new(Arc::clone(&store))),
                source: MembershipSource::Roster,
                epoch,
            };
            with_people_area(
                state.clone(),
                Arc::new(nessa_auth_adapters::local::GroupStore::new(Arc::clone(
                    &store,
                ))),
                Some(roster),
            )
        };
        let (deposed, state) = (led_at(4), led_at(5));
        call(
            &state,
            &session,
            "invites.create",
            json!({"email": "grace@example.com", "role": "member"}),
        )
        .await
        .unwrap();
        assert_eq!(
            code(
                call(
                    &deposed,
                    &session,
                    "invites.create",
                    json!({"email": "linus@example.com", "role": "member"})
                )
                .await
            ),
            "unavailable"
        );
    }
    #[tokio::test]
    async fn discovery_publishes_the_scopes_the_deployment_named() {
        use axum::body::Body;
        use axum::http::{Request, StatusCode};
        use tower::ServiceExt;
        let ask = |state: ProductRouteState| async move {
            crate::server::entrypoint::http::router(state)
                .oneshot(
                    Request::get("/.well-known/nessa-identity")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap()
        };
        let directory = tempfile::tempdir().unwrap();
        let (state, _, _) = under(None, MembershipRole::Admin, &directory).await;
        assert_eq!(ask(state.clone()).await.status(), StatusCode::NOT_FOUND);
        let hosted = state.with_hosted_sign_in(SignInDescriptor {
            scopes: vec!["openid".into(), "profile".into(), "email".into()],
            ..Provider.descriptor()
        });
        let answer = ask(hosted).await;
        assert_eq!(answer.status(), StatusCode::OK);
        let body = axum::body::to_bytes(answer.into_body(), 4096)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap(),
            json!({
                "issuer": "https://id.example",
                "clientId": "client",
                "audience": "gateway",
                "scopes": ["openid", "profile", "email"],
                "presentedToken": "id_token",
            })
        );
    }
}
