use std::sync::atomic::Ordering;

use nessa_account_key::infrastructure::halfway::{signs_out_at, SignedOut};
use serde_json::Value;

use super::world::{caller, github, github_hook, person, waits_until, World, ACCOUNT, CHAT_A};
use crate::nessa_cloud::{
    application::{CloudAuditEvent, CloudConnectionWatcher},
    webhooks::{
        application::{HooksListView, InboxProblem, NewHook, WebhooksError},
        domain::{
            HookProvider, HooksStreamState, MAX_CLOUD_DEAD_LETTERS, MAX_CLOUD_HOOKS,
            MAX_SIGNING_SECRET_BYTES, MIN_SIGNING_SECRET_BYTES,
        },
    },
};

fn agrees(world: &World, stops: &str) {
    let saved = world.vault.saved();
    assert!(!saved.has_loose_ends(), "{stops}");
    let here: Vec<_> = saved.hooks.iter().map(|hook| hook.hook_id()).collect();
    let state = world.cloud.state();
    let there: Vec<_> = state.live.iter().collect();
    assert_eq!(here, there, "{stops}");
}

fn settles_again(world: &World, stops: &str) {
    world.lives(None, async |_life| world.settles().await);
    agrees(world, stops);
}

#[test]
fn spec_nchook_008_a_stop_at_every_step_of_making_leaves_no_hidden_address() {
    for step in 0.. {
        let world = World::new();
        let has_stopped = world.lives(Some(step), async |life| {
            let made = life.hooks.create_hook(caller(), github_hook());
            made.await.unwrap();
        });
        settles_again(&world, &format!("a stop at {step}"));
        if !has_stopped {
            assert!(step >= 7, "only {step} steps");
            assert_eq!(world.vault.saved().hooks.len(), 1);
            return;
        }
    }
}

#[test]
fn spec_nchook_008_a_removal_is_finished_after_a_stop_at_every_step() {
    for step in 0.. {
        let (world, hook) = World::with_a_hook();
        let has_stopped = world.lives(Some(step), async |life| {
            let gone = life.hooks.revoke_hook(caller(), hook);
            gone.await.unwrap();
        });
        let was_kept = world.vault.saved().hooks.len();
        settles_again(&world, &format!("a stop at {step}"));
        assert_eq!(world.vault.saved().hooks.len(), was_kept);
        if !has_stopped {
            assert!(step >= 6, "only {step} steps");
            assert_eq!(was_kept, 0);
            return;
        }
    }
}

#[test]
fn spec_nchook_008_a_lost_answer_leaves_no_hidden_address() {
    let world = World::new();
    world.cloud.state().make_answers_lost = 1;
    world.lives(None, async |life| {
        let made = life.hooks.create_hook(caller(), github_hook()).await;
        assert_eq!(made.unwrap_err(), WebhooksError::UpstreamUnavailable);
        assert_eq!(world.cloud.state().live.len(), 1);
        world.settles().await;
    });
    agrees(&world, "a lost answer");
    assert!(world.cloud.state().live.is_empty());
}

#[test]
fn spec_nchook_008_a_removal_with_no_network_is_asked_for_until_it_is_done() {
    let (world, hook) = World::with_a_hook();
    world.lives(None, async |life| {
        world.cloud.state().is_away = true;
        let left = life.hooks.revoke_hook(caller(), hook).await.unwrap();
        assert!(matches!(left, HooksListView::Connected { hooks, .. } if hooks.is_empty()));
        tokio::time::sleep(std::time::Duration::from_secs(3_600)).await;
        assert_eq!(world.cloud.state().live.len(), 1);
        world.cloud.state().is_away = false;
        world.settles().await;
    });
    agrees(&world, "no network");
}

#[test]
fn spec_nchook_008_what_the_service_says_no_to_is_forgotten() {
    for (problem, error) in [
        (InboxProblem::LimitReached, WebhooksError::HookLimitReached),
        (InboxProblem::Paused, WebhooksError::Paused),
        (InboxProblem::Refused, WebhooksError::InvalidRequest),
    ] {
        let world = World::new();
        world.cloud.state().make_problems.push_back(problem);
        world.lives(None, async |life| {
            let made = life.hooks.create_hook(caller(), github_hook()).await;
            assert_eq!(made.unwrap_err(), error);
            world.settles().await;
        });
        agrees(&world, "a refusal");
        assert!(world.vault.saved().hooks.is_empty());
    }
}

#[test]
fn spec_keyrun_014_signing_out_at_every_step_leaves_both_sides_agreeing() {
    for is_removal in [false, true] {
        for step in 0.. {
            let (world, hook) = World::with_a_hook();
            let mut reached = SignedOut::NotReached;
            world.lives(None, async |life| {
                let hooks = life.hooks.clone();
                let work = async {
                    if is_removal {
                        hooks.revoke_hook(caller(), hook.clone()).await.map(drop)
                    } else {
                        hooks.create_hook(caller(), github_hook()).await.map(drop)
                    }
                };
                let run = signs_out_at(step, work, life.signed_in.ends()).await;
                reached = run.signed_out;
                life.sign_ins.now(Some(person("account_1")));
                life.signed_in.changes();
                life.hooks.connection_changed();
                world.settles().await;
                let hooks = world.vault.saved().hooks.len();
                let is_done = hooks == if is_removal { 0 } else { 2 };
                assert!(is_done || run.answer.is_err(), "step {step}");
            });
            agrees(&world, &format!("signing out at {step}"));
            if reached == SignedOut::NotReached {
                assert!(step > 0);
                break;
            }
        }
    }
}

#[test]
fn spec_nchook_009_nessa_makes_a_secret_only_where_the_sender_does_not() {
    let world = World::new();
    world.lives(None, async |life| {
        for (provider, is_made_here) in [
            (HookProvider::Github, true),
            (HookProvider::Custom, true),
            (HookProvider::Stripe, false),
            (HookProvider::Linear, false),
            (HookProvider::Sentry, false),
            (HookProvider::GithubApp, false),
        ] {
            let asked = NewHook {
                provider,
                ..github_hook()
            };
            let made = life.hooks.create_hook(caller(), asked).await.unwrap();
            let secret = made.new_secret.as_ref();
            assert_eq!(
                secret.map(|one| one.as_str().len()),
                is_made_here.then_some(64)
            );
            assert_eq!(made.hook.signing_secret(), secret);
            let needs = !is_made_here && provider != HookProvider::GithubApp;
            assert_eq!(made.hook.needs_signing_secret(), needs);
        }
    });
    let names = [
        "github",
        "custom",
        "stripe",
        "linear",
        "sentry",
        "github_app",
    ];
    assert_eq!(world.cloud.state().names, names);
}

#[test]
fn spec_nchook_009_a_secret_that_cannot_be_one_changes_nothing() {
    let (world, hook) = World::with_a_hook();
    world.lives(None, async |life| {
        let asked = NewHook {
            provider: HookProvider::GithubApp,
            ..github_hook()
        };
        let app = life.hooks.create_hook(caller(), asked).await.unwrap();
        let before = world.vault.saved().hooks;
        for (hook, secret, error) in [
            (
                hook.as_str(),
                "x".repeat(MIN_SIGNING_SECRET_BYTES - 1),
                WebhooksError::InvalidRequest,
            ),
            (
                hook.as_str(),
                "x".repeat(MAX_SIGNING_SECRET_BYTES + 1),
                WebhooksError::InvalidRequest,
            ),
            (
                hook.as_str(),
                "with a space".to_owned(),
                WebhooksError::InvalidRequest,
            ),
            (
                app.hook.hook_id().as_str(),
                "whsec_12345678".to_owned(),
                WebhooksError::InvalidRequest,
            ),
            (
                "hook_gone",
                "whsec_12345678".to_owned(),
                WebhooksError::HookNotFound,
            ),
        ] {
            let given = life.hooks.set_signing_secret(caller(), hook, secret);
            assert_eq!(given.await.unwrap_err(), error);
        }
        assert_eq!(world.vault.saved().hooks, before);
    });
}

#[test]
fn spec_nchook_003_an_address_that_cannot_be_audited_does_not_stay() {
    let world = World::new();
    world.lives(None, async |life| {
        *world.audit.refuses.lock().unwrap() =
            Some(|event| matches!(event, CloudAuditEvent::HookCreated { .. }));
        let made = life.hooks.create_hook(caller(), github_hook()).await;
        assert_eq!(made.unwrap_err(), WebhooksError::AuditUnavailable);
        world.settles().await;
    });
    agrees(&world, "no audit");
    assert!(world.vault.saved().hooks.is_empty());
}

#[test]
fn spec_nchook_003_the_list_says_who_is_there() {
    let (world, hook) = World::with_a_hook();
    world.cloud.receives("hook_nobody-knows", github(None, "x"));
    world.lives(None, async |life| {
        let hooks = &life.hooks;
        world.settles().await;
        let list = hooks.list_hooks().await.unwrap();
        let HooksListView::Connected { hooks: listed, .. } = list else {
            panic!("connected");
        };
        assert_eq!(listed[0].conversation_id(), CHAT_A);
        let missing = hooks.revoke_hook(caller(), format!("hook_{:032x}", 99));
        assert_eq!(missing.await.unwrap_err(), WebhooksError::HookNotFound);

        let aside = hooks.dead_letters().await.unwrap();
        let id = aside[0].id().to_owned();
        let left = hooks
            .dismiss_dead_letter(caller(), id.clone())
            .await
            .unwrap();
        assert!(left.is_empty());
        let again = hooks.dismiss_dead_letter(caller(), id).await;
        assert_eq!(again.unwrap_err(), WebhooksError::DeadLetterNotFound);

        life.signed_in.ends().await;
        life.sign_ins.now(None);
        life.signed_in.changes();
        let list = hooks.list_hooks().await.unwrap();
        assert_eq!(list, HooksListView::Disconnected);

        life.sign_ins.now(Some(person("account_2")));
        life.signed_in.changes();
        let list = hooks.list_hooks().await.unwrap();
        assert!(matches!(list, HooksListView::Connected { hooks, .. } if hooks.is_empty()));

        life.sign_ins.now(Some(person("account_1")));
        life.signed_in.changes();
        let gone = hooks.revoke_hook(caller(), hook).await.unwrap();
        assert!(matches!(gone, HooksListView::Connected { hooks, .. } if hooks.is_empty()));
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        assert_eq!(hooks.stream_state(), HooksStreamState::Idle);

        world.vault.opens(None);
        assert_eq!(hooks.list_hooks().await.unwrap(), HooksListView::Locked);
    });
}

#[test]
fn spec_nchook_008_another_account_for_a_while_changes_nothing_in_the_first() {
    for makes_one_there in [false, true] {
        let (world, hook) = World::with_a_hook();
        let before = world.vault.saved();
        world.lives(None, async |life| {
            let first = std::mem::take(&mut world.cloud.state().live);
            life.sign_ins.now(Some(person("account_2")));
            life.signed_in.changes();
            life.hooks.connection_changed();
            if makes_one_there {
                let made = life.hooks.create_hook(caller(), github_hook()).await;
                made.unwrap();
            }
            tokio::time::sleep(std::time::Duration::from_secs(600)).await;
            assert_eq!(world.vault.saved(), before);
            let there = world.vault.saved_of("account_2");
            assert_eq!(there.hooks.len(), usize::from(makes_one_there));
            assert_eq!(there.owner.is_some(), makes_one_there);

            world.cloud.state().live = first;
            life.sign_ins.now(Some(person(ACCOUNT)));
            life.signed_in.changes();
            life.hooks.connection_changed();
            world.cloud.receives(&hook, github(None, "again"));
            world.settles().await;
        });
        agrees(&world, "back in the first account");
        assert_eq!(world.vault.saved().hooks.len(), 1);
        assert_eq!(world.chats.turns().len(), 1);
    }
}

#[test]
fn spec_nchook_008_both_sides_agree_after_every_start() {
    let (world, hook) = World::with_a_hook();
    let older = world.vault.saved();
    let mut stray = String::new();
    world.lives(None, async |life| {
        let made = life.hooks.create_hook(caller(), github_hook()).await;
        stray = made.unwrap().hook.hook_id().as_str().to_owned();
        world.settles().await;
    });
    world.vault.puts_back(older);
    world.lives(None, async |_life| {
        waits_until("the stray is gone", || world.cloud.state().live.len() == 1).await;
        world.settles().await;
    });
    agrees(&world, "an older copy of the vault");

    world.cloud.state().live.clear();
    world.lives(None, async |_life| {
        waits_until("the list is empty", || world.vault.saved().hooks.is_empty()).await;
    });
    let told = world.audit.told.lock().unwrap();
    for hook_id in [stray, hook] {
        assert!(told.contains(&CloudAuditEvent::HookGoneFromCloud { hook_id }));
    }
}

#[test]
fn spec_nchook_003_a_secret_that_was_not_saved_is_told_as_that() {
    let (world, hook) = World::with_a_hook();
    world.lives(None, async |life| {
        world.vault.is_full.store(true, Ordering::SeqCst);
        let given = life
            .hooks
            .set_signing_secret(caller(), &hook, "whsec_12345678".to_owned());
        assert_eq!(given.await.unwrap_err(), WebhooksError::StorageUnavailable);
    });
    let told = world.audit.told.lock().unwrap();
    assert!(told.contains(&CloudAuditEvent::HookSecretNotSaved { hook_id: hook }));
}

#[test]
fn spec_nchook_003_a_full_vault_is_told_as_that_and_only_once() {
    let (world, hook) = World::with_a_hook();
    world.cloud.receives("hook_nobody-knows", github(None, "x"));
    world.lives(None, async |life| {
        world.settles().await;
        let id = life.hooks.dead_letters().await.unwrap()[0].id().to_owned();
        world.vault.is_full.store(true, Ordering::SeqCst);
        let dismissed = life.hooks.dismiss_dead_letter(caller(), id.clone()).await;
        assert_eq!(dismissed.unwrap_err(), WebhooksError::StorageUnavailable);
        let not_dismissed = CloudAuditEvent::HookDeadLetterNotDismissed { entry: id };
        assert!(world.audit.told.lock().unwrap().contains(&not_dismissed));
    });
    world.cloud.state().live.clear();
    world.lives(None, async |_life| {
        tokio::time::sleep(std::time::Duration::from_secs(6 * 3_600)).await;
    });
    let gone = CloudAuditEvent::HookGoneFromCloud { hook_id: hook };
    let told = world.audit.told.lock().unwrap();
    assert!(told.iter().filter(|event| **event == gone).count() > 1);
    let files = std::fs::read_dir(world.audit.directory.path().join("audit")).unwrap();
    let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
    assert_eq!(names.filter(|name| name.contains("gone-from")).count(), 1);
}

#[test]
fn spec_nchook_003_the_protocol_names_the_same_limits() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../../../protocol/product/v1.json")).unwrap();
    let definition = |name: &str, field: &str| schema["$defs"][name]["properties"][field].clone();
    let hooks = definition("NessaCloudHooksListResult", "hooks");
    assert_eq!(hooks["maxItems"].as_u64(), Some(MAX_CLOUD_HOOKS as u64));
    let items = definition("NessaCloudDeadLettersResult", "items");
    let most = Some(MAX_CLOUD_DEAD_LETTERS as u64);
    assert_eq!(items["maxItems"].as_u64(), most);
}
