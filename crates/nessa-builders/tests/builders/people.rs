use std::collections::BTreeMap;

use nessa_builders::application::{Action, Handed, Outcome, PersonState};
use nessa_builders::domain::{BuildersProblem, PagesProblem};
use nessa_builders::infrastructure::stand_in::{Fault, Told};
use nessa_cloud_contract::{InviteRole, PageRole};

use super::support::{caller, two_builders, BOTH};

#[tokio::test]
async fn spec_pagebuild_014_who_waits_for_the_key() {
    for via in BOTH {
        let both = two_builders(via).await;
        both.service
            .join(&both.page, "user_ravi", "Ravi", PageRole::View);
        both.dana.keys.answer(Handed::To(BTreeMap::from([(
            "user_maya".to_owned(),
            "4821".to_owned(),
        )])));
        let first = both.dana.builders.people(&both.page, None).await.unwrap();
        let rest = both
            .dana
            .builders
            .people(&both.page, first.next.as_deref())
            .await
            .unwrap();
        let shown: Vec<_> = first
            .people
            .iter()
            .chain(&rest.people)
            .map(|person| {
                (
                    person.member.name.as_str(),
                    person.state,
                    person.check_code.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("Dana", PersonState::Joined, None),
                ("Maya", PersonState::Joined, Some("4821")),
                ("Ravi", PersonState::WaitingForKey, None),
            ]
        );
        assert_eq!(rest.next, None);
    }
}

#[tokio::test]
async fn spec_pagebuild_014_key_state_not_known() {
    for via in BOTH {
        let both = two_builders(via).await;
        for handed in [Handed::NotKnown, Handed::NoKeyNeeded] {
            both.dana.keys.answer(handed);
            let listed = both.dana.builders.people(&both.page, None).await.unwrap();
            assert_eq!(listed.people[1].state, PersonState::Joined);
            assert_eq!(listed.people[1].check_code, None);
        }
    }
}

#[tokio::test]
async fn spec_pagebuild_014_a_public_page_has_no_key() {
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
        assert_eq!(invited.state, PersonState::Invited);
        assert_eq!(invited.member.role, PageRole::Build);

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
async fn spec_pagebuild_015_removed_then_the_key() {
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
        assert_eq!(changed.member.role, PageRole::Edit);
        let stale = both
            .dana
            .builders
            .remove_person(&caller(), "two", &both.page, &ravi, 1)
            .await
            .unwrap_err();
        assert_eq!(stale, BuildersProblem::Pages(PagesProblem::Changed));
        assert!(both.dana.keys.taken_back().is_empty());

        both.dana
            .builders
            .remove_person(&caller(), "three", &both.page, &ravi, 2)
            .await
            .unwrap();
        assert_eq!(
            both.dana.keys.taken_back(),
            [(both.page.clone(), "user_ravi".to_owned())]
        );
        assert_eq!(
            both.dana.keys.told(),
            [
                Told::PeopleChanged,
                Told::Turn,
                Told::TurnOver,
                Told::Turn,
                Told::TakenBack(both.page.clone(), "user_ravi".into()),
                Told::TurnOver,
            ]
        );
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
async fn spec_pagebuild_015_the_key_cannot_be_taken_back() {
    for via in BOTH {
        let both = two_builders(via).await;
        let ravi = both
            .service
            .join(&both.page, "user_ravi", "Ravi", PageRole::View);
        both.dana.keys.refuse("vault_locked");
        both.dana
            .builders
            .remove_person(&caller(), "one", &both.page, &ravi, 1)
            .await
            .unwrap();
        assert_eq!(
            both.dana.audit.outcomes().pop(),
            Some(Outcome::Done {
                result: Some("user_ravi".into()),
                taken: None,
                left: Some("vault_locked")
            })
        );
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
        assert!(both.dana.keys.taken_back().is_empty());
        remove().await.unwrap();
        assert_eq!(
            both.dana.keys.taken_back(),
            [(both.page.clone(), "user_ravi".to_owned())]
        );
    }
}

#[tokio::test]
async fn spec_pagebuild_015_whose_key_it_is_comes_first() {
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
async fn spec_pagebuild_015_someone_invited_again_keeps_the_key() {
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
            let taken_back = both.dana.keys.taken_back().len();
            assert_eq!(taken_back, usize::from(answered));
            let calls = both.dana.pages.calls();
            let removes = calls.iter().filter(|(name, _)| *name == "remove").count();
            assert_eq!(removes, if answered { 1 } else { 2 });
        }
    }
}

#[tokio::test]
async fn spec_pagebuild_015_a_key_still_owed_is_taken_back_by_a_repeat() {
    for via in BOTH {
        let both = two_builders(via).await;
        let ravi = both
            .service
            .join(&both.page, "user_ravi", "Ravi", PageRole::View);
        let me = caller();
        let remove = || {
            both.dana
                .builders
                .remove_person(&me, "one", &both.page, &ravi, 1)
        };
        both.dana.keys.refuse("vault_locked");
        remove().await.unwrap();
        both.dana.keys.allow();
        both.dana.pages.fail_next("members", [Fault::Offline]);
        remove().await.unwrap();
        assert!(both.dana.keys.taken_back().is_empty());
        remove().await.unwrap();
        assert_eq!(both.dana.keys.taken_back().len(), 1);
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
                left: None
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
async fn spec_pagebuild_015_someone_who_joined_meanwhile_loses_the_key() {
    for via in BOTH {
        let both = two_builders(via).await;
        let builders = &both.dana.builders;
        let ravi = builders
            .invite(
                &caller(),
                "ravi",
                &both.page,
                "ravi@example.com",
                InviteRole::View,
            )
            .await
            .unwrap()
            .member;
        assert_eq!(both.dana.keys.told(), [Told::PeopleChanged]);
        let remove = || async {
            builders
                .remove_person(&caller(), "one", &both.page, &ravi.member, ravi.revision)
                .await
        };
        both.dana.pages.fail_next("remove", [Fault::Offline]);
        remove().await.unwrap_err();
        both.service.accept(&both.page, &ravi.member, "user_ravi");
        remove().await.unwrap();
        assert_eq!(
            both.dana.keys.taken_back(),
            [(both.page.clone(), "user_ravi".to_owned())]
        );
    }
}

#[tokio::test]
async fn spec_pagebuild_015_an_account_found_late_is_remembered() {
    for via in BOTH {
        for answer_lost in [true, false] {
            let both = two_builders(via).await;
            let builders = &both.dana.builders;
            let ravi = builders
                .invite(
                    &caller(),
                    "ravi",
                    &both.page,
                    "ravi@example.com",
                    InviteRole::View,
                )
                .await
                .unwrap()
                .member;
            let remove = || async {
                builders
                    .remove_person(&caller(), "one", &both.page, &ravi.member, ravi.revision)
                    .await
            };
            both.dana.pages.fail_next("remove", [Fault::Offline]);
            remove().await.unwrap_err();
            both.service.accept(&both.page, &ravi.member, "user_ravi");
            if answer_lost {
                both.dana.pages.fail_next("remove", [Fault::AnswerLost]);
            } else {
                both.dana.keys.refuse("vault_locked");
            }
            assert_eq!(remove().await.is_err(), answer_lost);
            both.dana.keys.allow();
            remove().await.unwrap();
            assert_eq!(both.dana.keys.taken_back().len(), 1);
        }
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
        assert!(both.dana.keys.taken_back().is_empty());
    }
}

#[tokio::test]
async fn spec_pagebuild_015_a_removal_whose_key_holder_is_not_known_says_so() {
    for via in BOTH {
        let both = two_builders(via).await;
        let builders = &both.dana.builders;
        let ravi = builders
            .invite(
                &caller(),
                "ravi",
                &both.page,
                "ravi@example.com",
                InviteRole::View,
            )
            .await
            .unwrap()
            .member;
        both.dana.pages.fail_next("remove", [Fault::AnswerLost]);
        for _ in 0..2 {
            let _ = builders
                .remove_person(&caller(), "one", &both.page, &ravi.member, ravi.revision)
                .await;
        }
        assert_eq!(
            both.dana.audit.outcomes().pop(),
            Some(Outcome::Done {
                result: None,
                taken: None,
                left: Some("key_holder_not_known")
            })
        );
    }
}

#[tokio::test]
async fn spec_pagebuild_015_a_key_is_owed_after_the_service_forgot() {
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
        both.dana.keys.refuse("vault_locked");
        remove().await.unwrap();
        both.dana.keys.allow();
        both.dana.pages.fail_next("remove", [Fault::Forgotten]);
        remove().await.unwrap();
        assert_eq!(both.dana.keys.taken_back().len(), 1);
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
        assert!(matches!(last, Outcome::Done { left: None, .. }));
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
            &invited.member.member,
            invited.member.revision,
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
        dana.remove_person(
            &me,
            "five",
            &both.page,
            &invited.member.member,
            invited.member.revision,
        )
        .await
        .unwrap();
    }
}
