use super::super::groups::tests::{call, code, registry, session};
use nessa_auth::domain::MembershipRole;
use serde_json::json;

async fn members(
    state: &super::super::state::ProductRouteState,
    session: &nessa_auth::application::session::AuthenticatedSession,
) -> (u64, serde_json::Value) {
    let listed = call(state, session, "group.list", json!({})).await.unwrap();
    let root = listed["groups"][0]["id"].as_str().unwrap().to_owned();
    let read = call(state, session, "group.members", json!({"groupId": root}))
        .await
        .unwrap();
    (read["revision"].as_u64().unwrap(), read["members"].clone())
}

#[tokio::test]
async fn an_admin_renames_anyone_at_the_revision_they_read() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session(MembershipRole::Admin, registry(&directory)).await;
    let (revision, _) = members(&state, &session).await;
    let renamed = call(
        &state,
        &session,
        "person.rename",
        json!({"revision": revision, "principalId": "reader", "displayName": "Grace Hopper"}),
    )
    .await
    .unwrap();
    assert_eq!(renamed, json!({"revision": revision + 1}));
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "person.rename",
                json!({"revision": revision, "principalId": "principal", "displayName": "Ada L"}),
            )
            .await
        ),
        "revision_conflict"
    );
    call(
        &state,
        &session,
        "person.rename",
        json!({"revision": revision + 1, "principalId": "principal", "displayName": "Ada L"}),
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
            json!({"revision": revision + 2, "principalId": "reader", "displayName": " Grace"}),
            "invalid_request",
        ),
        (
            json!({"revision": revision + 2, "principalId": "reader", "displayName": ""}),
            "invalid_request",
        ),
        (
            json!({"revision": revision + 2, "principalId": "reader", "displayName": "a".repeat(65)}),
            "invalid_request",
        ),
        (
            json!({"revision": revision + 2, "principalId": "nobody", "displayName": "Ghost"}),
            "person_not_found",
        ),
    ] {
        assert_eq!(
            code(call(&state, &session, "person.rename", params.clone()).await),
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
        nessa_protocol::product::generated::action_for_method("person.rename"),
        Some("person.manage")
    );
    for person in ["principal", "reader"] {
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "person.rename",
                    json!({"revision": 1, "principalId": person, "displayName": "Me"}),
                )
                .await
            ),
            "forbidden",
            "{person}"
        );
    }
}

#[tokio::test]
async fn share_candidates_carry_names_and_match_a_query_by_name() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session(MembershipRole::Admin, registry(&directory)).await;
    let everyone = call(&state, &session, "share.candidates", json!({}))
        .await
        .unwrap();
    assert_eq!(
        everyone["people"],
        json!([
            {"principalId": "principal", "displayName": "Ada", "you": true},
            {"principalId": "reader", "displayName": "Grace", "you": false},
        ])
    );
    let found = call(
        &state,
        &session,
        "share.candidates",
        json!({"query": "GRA"}),
    )
    .await
    .unwrap();
    assert_eq!(
        found["people"],
        json!([{"principalId": "reader", "displayName": "Grace", "you": false}])
    );
}

mod hosted {
    use super::super::super::groups::tests::{call, code, registry, session};
    use super::super::super::socket::{close_reason, current_identity};
    use super::super::super::state::{HostedPeopleRoutes, ProductRouteState};
    use nessa_auth::adapters::local::LocalCredentialStore;
    use nessa_auth::application::identity_verifier::{
        ExternalIdentity, ExternalProfile, ExternalRole, HostedCredentials, IdentityVerifier,
        MembershipSource, PresentedToken, SignInDescriptor,
    };
    use nessa_auth::application::ports::{AccessError, CredentialEvidence, PortFuture};
    use nessa_auth::application::session::{AuthenticateSession, AuthenticatedSession};
    use nessa_auth::domain::MembershipRole;
    use nessa_protocol::product_contract::generated::SessionCloseReason;
    use serde_json::{json, Value};
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    const NOW: u64 = 100;
    const FOURTEEN_DAYS: u64 = 14 * 24 * 60 * 60;
    const ROSTER_METHODS: [&str; 6] = [
        "person.invite",
        "person.invites",
        "person.withdrawInvite",
        "person.remove",
        "person.restore",
        "person.setRole",
    ];

    fn well_formed(method: &str) -> Value {
        match method {
            "person.invite" => json!({"email": "grace@example.com", "role": "member"}),
            "person.invites" => json!({}),
            "person.withdrawInvite" => json!({"inviteId": "inv_1"}),
            "person.remove" => json!({"principalId": "reader"}),
            _ => json!({"principalId": "reader", "role": "member"}),
        }
    }

    async fn under(
        source: Option<MembershipSource>,
        role: MembershipRole,
        directory: &tempfile::TempDir,
    ) -> (
        ProductRouteState,
        AuthenticatedSession,
        Arc<LocalCredentialStore>,
    ) {
        let store = registry(directory);
        let (mut state, session) = session(role, store.clone()).await;
        state.accounts.hosted_people = source.map(|source| HostedPeopleRoutes {
            people: store.clone(),
            source,
            epoch: 1,
        });
        (state, session, store)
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
                    subject,
                    organization: "acme".into(),
                    role: ExternalRole::Admin,
                    profile: ExternalProfile {
                        display_name: None,
                        email: Some("grace@example.com".into()),
                    },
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

    fn served_by(
        state: &ProductRouteState,
        store: &Arc<LocalCredentialStore>,
    ) -> ProductRouteState {
        let mut real = state.clone();
        real.access = store.clone();
        real
    }

    async fn sign_in(
        state: &ProductRouteState,
        store: &Arc<LocalCredentialStore>,
        subject: &str,
    ) -> Result<AuthenticatedSession, AccessError> {
        let hosted = HostedCredentials {
            identity: Arc::new(Provider),
            members: store.clone(),
            clock: state.clock.clone(),
            epoch: 1,
            source: MembershipSource::Roster,
            nudge: None,
            caught_up: Arc::new(AtomicBool::new(true)),
        };
        AuthenticateSession {
            policy: state.policy.as_ref(),
            verifier: &hosted,
            access: store.as_ref(),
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
                call(&state, &session, "person.membership", json!({})).await,
                Ok(json!({"source": wire}))
            );
        }
        let directory = tempfile::tempdir().unwrap();
        let (state, session, _) = under(None, MembershipRole::Admin, &directory).await;
        assert_eq!(
            call(&state, &session, "person.membership", json!({})).await,
            Ok(json!({}))
        );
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
        for method in ["person.membership"].into_iter().chain(ROSTER_METHODS) {
            assert_eq!(
                nessa_protocol::product::generated::action_for_method(method),
                Some("person.manage"),
                "{method}"
            );
            assert_eq!(
                code(call(&state, &session, method, well_formed(method)).await),
                "forbidden",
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
            call(&state, &session, "person.invites", json!({})).await,
            Ok(json!({"invites": []}))
        );
        let invited = call(
            &state,
            &session,
            "person.invite",
            json!({"email": " Grace@Example.COM ", "role": "admin", "displayName": "Grace Hopper"}),
        )
        .await
        .unwrap();
        assert_eq!(invited, json!({"inviteId": "inv_1"}));
        let plain = call(
            &state,
            &session,
            "person.invite",
            json!({"email": "linus@example.com", "role": "member"}),
        )
        .await
        .unwrap();
        assert_eq!(plain, json!({"inviteId": "inv_2"}));
        assert_eq!(
            call(&state, &session, "person.invites", json!({})).await,
            Ok(json!({"invites": [
                {
                    "inviteId": "inv_1",
                    "email": "grace@example.com",
                    "role": "admin",
                    "displayName": "Grace Hopper",
                    "invitedBy": "principal",
                    "invitedAt": NOW,
                    "expiresAt": NOW + FOURTEEN_DAYS,
                },
                {
                    "inviteId": "inv_2",
                    "email": "linus@example.com",
                    "role": "member",
                    "invitedBy": "principal",
                    "invitedAt": NOW,
                    "expiresAt": NOW + FOURTEEN_DAYS,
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
                code(call(&state, &session, "person.invite", malformed.clone()).await),
                "invalid_request",
                "{malformed}"
            );
        }
        assert_eq!(
            call(
                &state,
                &session,
                "person.withdrawInvite",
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
                    "person.withdrawInvite",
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
                        "person.withdrawInvite",
                        json!({"inviteId": malformed})
                    )
                    .await
                ),
                "invalid_request",
                "{malformed}"
            );
        }
        let left = call(&state, &session, "person.invites", json!({}))
            .await
            .unwrap();
        assert_eq!(left["invites"].as_array().unwrap().len(), 1);
        assert_eq!(left["invites"][0]["inviteId"], "inv_2");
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
                "person.invite",
                json!({"email": format!("person{number}@example.com"), "role": "member"}),
            )
            .await
            .unwrap();
        }
        call(
            &state,
            &session,
            "person.withdrawInvite",
            json!({"inviteId": "inv_32"}),
        )
        .await
        .unwrap();
        let ids = |page: &Value| -> Vec<String> {
            page["invites"]
                .as_array()
                .unwrap()
                .iter()
                .map(|invite| invite["inviteId"].as_str().unwrap().to_owned())
                .collect()
        };
        let first = call(&state, &session, "person.invites", json!({}))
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
            "person.invites",
            json!({"after": first["next"]}),
        )
        .await
        .unwrap();
        assert_eq!(second, {
            let mut last = call(
                &state,
                &session,
                "person.invites",
                json!({"after": "inv_32"}),
            )
            .await
            .unwrap();
            last["invites"].as_array_mut().unwrap().remove(0);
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
                code(call(&state, &session, "person.invites", malformed.clone()).await),
                "invalid_request",
                "{malformed}"
            );
        }
    }

    #[tokio::test]
    async fn removing_a_person_ends_their_session_and_restoring_lets_them_back() {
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
            "person.invite",
            json!({"email": "grace@example.com", "role": "member"}),
        )
        .await
        .unwrap();
        let grace = sign_in(&state, &store, "grace").await.unwrap();
        let person = grace.context().principal_id().as_str().to_owned();
        assert!(current_identity(&real, &grace).await.is_ok());
        assert_eq!(
            call(&state, &session, "person.invites", json!({})).await,
            Ok(json!({"invites": []}))
        );

        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "person.restore",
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
                "person.setRole",
                json!({"principalId": person, "role": "admin"})
            )
            .await,
            Ok(json!({}))
        );
        assert!(current_identity(&real, &grace).await.is_ok());

        assert_eq!(
            call(
                &state,
                &session,
                "person.remove",
                json!({"principalId": person})
            )
            .await,
            Ok(json!({}))
        );
        let lost = current_identity(&real, &grace).await.err().unwrap();
        assert_eq!(close_reason(lost), SessionCloseReason::AuthorizationLost);
        assert!(sign_in(&state, &store, "grace").await.is_err());
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "person.setRole",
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
                "person.restore",
                json!({"principalId": person, "role": "member"})
            )
            .await,
            Ok(json!({}))
        );
        let back = sign_in(&state, &store, "grace").await.unwrap();
        assert_eq!(back.context().principal_id().as_str(), person);
        assert!(current_identity(&real, &back).await.is_ok());

        for method in ["person.remove", "person.restore", "person.setRole"] {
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
                if method == "person.remove" {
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
                    "person.remove",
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
        let (mut state, session, store) = under(
            Some(MembershipSource::Roster),
            MembershipRole::Admin,
            &directory,
        )
        .await;
        state.accounts.hosted_people = Some(HostedPeopleRoutes {
            people: store.clone(),
            source: MembershipSource::Roster,
            epoch: 5,
        });
        call(
            &state,
            &session,
            "person.invite",
            json!({"email": "grace@example.com", "role": "member"}),
        )
        .await
        .unwrap();
        state.accounts.hosted_people = Some(HostedPeopleRoutes {
            people: store,
            source: MembershipSource::Roster,
            epoch: 4,
        });
        assert_eq!(
            code(
                call(
                    &state,
                    &session,
                    "person.invite",
                    json!({"email": "linus@example.com", "role": "member"})
                )
                .await
            ),
            "person_store_unavailable"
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
        let (state, _, store) = under(None, MembershipRole::Admin, &directory).await;
        assert_eq!(ask(state.clone()).await.status(), StatusCode::NOT_FOUND);
        let hosted = state.with_hosted_sign_in(
            SignInDescriptor {
                scopes: vec!["openid".into(), "profile".into(), "email".into()],
                ..Provider.descriptor()
            },
            HostedPeopleRoutes {
                people: store,
                source: MembershipSource::Listing,
                epoch: 1,
            },
        );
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
