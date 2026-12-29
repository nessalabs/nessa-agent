use nessa_builders::application::{Action, Outcome};
use nessa_builders::domain::{BuildersProblem, PagesProblem};
use nessa_builders::infrastructure::stand_in::Fault;
use nessa_cloud_contract::{InviteRole, MemberState, PageRole};

use super::support::{caller, two_builders, BOTH};

#[tokio::test]
async fn spec_pagebuild_014_someone_invited_once_is_on_the_list() {
    for via in BOTH {
        let both = two_builders(via).await;
        let invited = both
            .dana
            .builders
            .invite(
                &caller(),
                "one",
                &both.page,
                "ravi@example.com",
                InviteRole::Build,
            )
            .await
            .unwrap();
        assert_eq!(invited.state, MemberState::Invited);
        assert_eq!(invited.role, PageRole::Build);

        let twice = both
            .dana
            .builders
            .invite(
                &caller(),
                "two",
                &both.page,
                "ravi@example.com",
                InviteRole::View,
            )
            .await
            .unwrap_err();
        assert_eq!(twice, BuildersProblem::Pages(PagesProblem::AlreadyInvited));

        let not_hers = both
            .maya
            .builders
            .invite(
                &caller(),
                "one",
                &both.page,
                "lee@example.com",
                InviteRole::View,
            )
            .await
            .unwrap_err();
        assert_eq!(not_hers, BuildersProblem::Pages(PagesProblem::Forbidden));
    }
}

#[tokio::test]
async fn spec_pagebuild_015_removed_and_off_the_list() {
    for via in BOTH {
        let both = two_builders(via).await;
        let ravi = both
            .service
            .join(&both.page, "user_ravi", "Ravi", PageRole::View);
        let changed = both
            .dana
            .builders
            .set_role(&caller(), "one", &both.page, &ravi, 1, InviteRole::Edit)
            .await
            .unwrap();
        assert_eq!(changed.role, PageRole::Edit);
        let stale = both
            .dana
            .builders
            .remove_person(&caller(), "two", &both.page, &ravi, 1)
            .await
            .unwrap_err();
        assert_eq!(stale, BuildersProblem::Pages(PagesProblem::Changed));

        both.dana
            .builders
            .remove_person(&caller(), "three", &both.page, &ravi, 2)
            .await
            .unwrap();
        let everyone = both.dana.builders.everyone(&both.page).await.unwrap();
        assert!(everyone.iter().all(|member| member.member != ravi));
        let gone = both
            .dana
            .builders
            .remove_person(&caller(), "four", &both.page, &ravi, 2)
            .await
            .unwrap_err();
        assert_eq!(gone, BuildersProblem::PersonNotFound);
    }
}

#[tokio::test]
async fn spec_pagebuild_015_removal_not_answered() {
    for via in BOTH {
        let both = two_builders(via).await;
        let ravi = both
            .service
            .join(&both.page, "user_ravi", "Ravi", PageRole::View);
        both.dana.pages.fail_next("remove", [Fault::AnswerLost]);
        let me = caller();
        let remove = || {
            both.dana
                .builders
                .remove_person(&me, "one", &both.page, &ravi, 1)
        };
        assert_eq!(
            remove().await.unwrap_err(),
            BuildersProblem::Pages(PagesProblem::Unconfirmed)
        );
        remove().await.unwrap();
    }
}

#[tokio::test]
async fn spec_pagebuild_015_who_is_on_the_list_is_read_first() {
    for via in BOTH {
        let both = two_builders(via).await;
        let ravi = both
            .service
            .join(&both.page, "user_ravi", "Ravi", PageRole::View);
        both.dana.pages.fail_next("members", [Fault::Offline]);
        let refused = both
            .dana
            .builders
            .remove_person(&caller(), "one", &both.page, &ravi, 1)
            .await;
        assert_eq!(
            refused,
            Err(BuildersProblem::Pages(PagesProblem::Unavailable))
        );
        assert!(both
            .dana
            .pages
            .calls()
            .iter()
            .all(|(name, _)| *name != "remove"));
    }
}

#[tokio::test]
async fn spec_pagebuild_015_an_invitation_taken_back_twice() {
    for via in BOTH {
        let both = two_builders(via).await;
        let me = caller();
        let builders = &both.dana.builders;
        let email = "ravi@example.com";
        let invited = builders.invite(&me, "ravi", &both.page, email, InviteRole::View);
        let ravi = invited.await.unwrap();
        both.dana.pages.fail_next("remove", [Fault::AnswerLost]);
        let remove = || builders.remove_person(&me, "one", &both.page, &ravi.member, ravi.revision);
        remove().await.unwrap_err();
        remove().await.unwrap();
        let last = both.dana.audit.outcomes().pop().unwrap();
        assert!(matches!(last, Outcome::Done { result: None, .. }));
    }
}

#[tokio::test]
async fn spec_pagebuild_018_an_ending_that_cannot_be_recorded_is_not_confirmed() {
    for via in BOTH {
        let both = two_builders(via).await;
        let from = both.dana.audit.records().len() + 1;
        *both.dana.audit.fail_from.lock().unwrap() = Some(from);
        let invite = || {
            let builders = &both.dana.builders;
            let page = both.page.clone();
            async move {
                builders
                    .invite(
                        &caller(),
                        "ravi",
                        &page,
                        "ravi@example.com",
                        InviteRole::View,
                    )
                    .await
            }
        };
        assert_eq!(invite().await, Err(BuildersProblem::AuditUnfinished));
        *both.dana.audit.fail_from.lock().unwrap() = None;
        invite().await.unwrap();
        let emails = both.service.emails(&both.page);
        assert_eq!(
            emails
                .iter()
                .filter(|email| *email == "ravi@example.com")
                .count(),
            1
        );
    }
}

#[tokio::test]
async fn spec_pagebuild_016_many_pages_of_people() {
    for via in BOTH {
        let both = two_builders(via).await;
        for one in 0..5 {
            both.service.join(
                &both.page,
                &format!("user_{one}"),
                &format!("Person {one}"),
                PageRole::View,
            );
        }
        let everyone = both.dana.builders.everyone(&both.page).await.unwrap();
        assert_eq!(everyone.len(), 7);
    }
}

#[tokio::test]
async fn spec_pagebuild_016_a_page_of_the_list_fails() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.service
            .join(&both.page, "user_ravi", "Ravi", PageRole::View);
        for fault in [Fault::Offline, Fault::Malformed, Fault::SignedOut] {
            both.dana.pages.fail_after("members", 1, fault);
            assert_eq!(both.dana.builders.everyone(&both.page).await, None);
        }
    }
}

#[tokio::test]
async fn spec_pagebuild_016_a_list_that_never_ends() {
    for via in BOTH {
        let both = two_builders(via).await;
        for one in 0..500 {
            both.service.join(
                &both.page,
                &format!("user_{one}"),
                "Someone",
                PageRole::View,
            );
        }
        assert_eq!(both.dana.builders.everyone(&both.page).await, None);
        let calls = both.dana.pages.calls();
        let listed = calls.iter().filter(|(call, _)| *call == "members");
        assert_eq!(listed.count(), 200);
    }
}

#[tokio::test]
async fn spec_pagebuild_018_refused_is_recorded() {
    for via in BOTH {
        let both = two_builders(via).await;
        let _ = both
            .maya
            .builders
            .remove_person(&caller(), "one", &both.page, "member_x", 1)
            .await
            .unwrap_err();
        assert_eq!(
            both.maya.audit.outcomes(),
            [Outcome::Requested, Outcome::Failed { cause: "forbidden" }]
        );
    }
}

#[tokio::test]
async fn spec_pagebuild_018_no_email_in_the_audit() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.dana
            .builders
            .invite(
                &caller(),
                "one",
                &both.page,
                "ravi@example.com",
                InviteRole::View,
            )
            .await
            .unwrap();
        assert!(both
            .service
            .emails(&both.page)
            .contains(&"ravi@example.com".to_owned()));
        assert!(!format!("{:?}", both.dana.audit.records()).contains("example.com"));
    }
}

#[tokio::test]
async fn spec_pagebuild_015_someone_invited_again_stays() {
    for via in BOTH {
        for answered in [true, false] {
            let both = two_builders(via).await;
            let ravi = both
                .service
                .join(&both.page, "user_ravi", "Ravi", PageRole::View);
            if !answered {
                both.dana.pages.fail_next("remove", [Fault::AnswerLost]);
            }
            let me = caller();
            let remove = || {
                both.dana
                    .builders
                    .remove_person(&me, "one", &both.page, &ravi, 1)
            };
            assert_eq!(remove().await.is_ok(), answered);
            both.service
                .join(&both.page, "user_ravi", "Ravi", PageRole::View);
            remove().await.unwrap();
            let everyone = both.dana.builders.everyone(&both.page).await.unwrap();
            assert!(everyone.iter().any(|one| one.name == "Ravi"));
            let calls = both.dana.pages.calls();
            let removes = calls.iter().filter(|(name, _)| *name == "remove").count();
            assert_eq!(removes, if answered { 1 } else { 2 });
        }
    }
}

#[tokio::test]
async fn spec_pagebuild_018_the_role_before_stays_in_the_audit() {
    for via in BOTH {
        let both = two_builders(via).await;
        let ravi = both
            .service
            .join(&both.page, "user_ravi", "Ravi", PageRole::View);
        both.dana.pages.fail_next("set_role", [Fault::AnswerLost]);
        let builders = &both.dana.builders;
        for _ in 0..2 {
            let _ = builders
                .set_role(&caller(), "one", &both.page, &ravi, 1, InviteRole::Edit)
                .await;
        }
        let last = both.dana.audit.records().pop().unwrap();
        assert!(matches!(last.outcome, Outcome::Done { .. }));
        assert!(matches!(
            last.action,
            Action::SetRole {
                was: Some("view"),
                role: "edit",
                ..
            }
        ));
        builders
            .remove_person(&caller(), "two", &both.page, &ravi, 2)
            .await
            .unwrap();
        let last = both.dana.audit.records().pop().unwrap();
        assert_eq!(
            last.action,
            Action::RemovePerson {
                page: both.page.clone(),
                person: ravi,
                change: 2,
                was: Some("edit"),
            }
        );
        assert_eq!(
            last.outcome,
            Outcome::Done {
                result: Some("user_ravi".into()),
                taken: None,
            }
        );
        assert_eq!(
            builders
                .set_role(
                    &caller(),
                    "one",
                    &both.page,
                    "member_x",
                    1,
                    InviteRole::Edit
                )
                .await,
            Err(BuildersProblem::RequestReused)
        );
    }
}

#[tokio::test]
async fn spec_pagebuild_018_a_role_that_was_not_known_stays_not_known() {
    for via in BOTH {
        let both = two_builders(via).await;
        let ravi = both
            .service
            .join(&both.page, "user_ravi", "Ravi", PageRole::View);
        both.dana.pages.fail_next("members", [Fault::Offline]);
        for _ in 0..2 {
            both.dana
                .builders
                .set_role(&caller(), "one", &both.page, &ravi, 1, InviteRole::Edit)
                .await
                .unwrap();
        }
        let last = both.dana.audit.records().pop().unwrap();
        assert!(matches!(last.action, Action::SetRole { was: None, .. }));
    }
}

#[tokio::test]
async fn spec_pagebuild_015_not_found_alone_is_no_removal() {
    for via in BOTH {
        let both = two_builders(via).await;
        let ravi = both
            .service
            .join(&both.page, "user_ravi", "Ravi", PageRole::View);
        let remove = || async {
            both.dana
                .builders
                .remove_person(&caller(), "one", &both.page, &ravi, 1)
                .await
        };
        both.dana
            .pages
            .fail_next("remove", [Fault::Offline, Fault::Forgotten]);
        remove().await.unwrap_err();
        assert_eq!(remove().await, Err(BuildersProblem::PersonNotFound));
    }
}

#[tokio::test]
async fn spec_pagebuild_018_a_change_that_could_not_be_remembered_is_done() {
    for via in BOTH {
        let both = two_builders(via).await;
        let ravi = both
            .service
            .join(&both.page, "user_ravi", "Ravi", PageRole::View);
        *both.dana.requests.forget_answers.lock().unwrap() = true;
        both.dana
            .builders
            .remove_person(&caller(), "one", &both.page, &ravi, 1)
            .await
            .unwrap();
        let last = both.dana.audit.outcomes().pop().unwrap();
        assert!(matches!(last, Outcome::Done { .. }));
    }
}

#[tokio::test]
async fn spec_pagebuild_023_only_who_may_read_it_opens_a_page_to_others() {
    for via in BOTH {
        let both = two_builders(via).await;
        let (dana, me) = (&both.dana.builders, caller());
        let invited = dana
            .invite(&me, "one", &both.page, "lee@example.com", InviteRole::View)
            .await
            .unwrap();
        both.dana.shelf.close_to_everyone();
        let refused = Err(BuildersProblem::ArtifactNotFound);
        let again = dana.invite(&me, "two", &both.page, "kai@example.com", InviteRole::View);
        assert_eq!(again.await, refused);
        let raised = dana.set_role(
            &me,
            "three",
            &both.page,
            &invited.member,
            invited.revision,
            InviteRole::Build,
        );
        assert_eq!(raised.await, refused);
        let put_back = dana.restore_save(&me, "four", &both.page, "save_1", 1);
        assert_eq!(
            put_back.await.err(),
            Some(BuildersProblem::ArtifactNotFound)
        );
        let people = dana.everyone(&both.page).await.unwrap();
        assert_eq!(people.len(), 3);
        dana.remove_person(&me, "five", &both.page, &invited.member, invited.revision)
            .await
            .unwrap();
    }
}
