use std::sync::Arc;

use nessa_timer::OsEntropy;
use nessa_vault::{
    application::{Caller, Clock, ObservationClock, Vault},
    domain::{Failure, Passphrase},
    infrastructure::{EncryptedFileVault, FileAudit},
};

use super::world::{github, World, ACCOUNT, CHAT_B, SENDER_SECRET};
use crate::nessa_cloud::{
    application::StoreError,
    domain::MAX_EXPIRES_AT_SECONDS,
    webhooks::{
        application::{HooksVaultStore, NoTurn},
        domain::{
            ChosenChat, DeadLetterEntry, DeadLetterHook, DeadLetterReason, HookCreator, HookId,
            HookLabel, HookProvider, HookRecord, HookSigningSecret, HooksState, InboxOwner,
            TurnBudget, UnfinishedHook, MAX_SIGNING_SECRET_BYTES,
        },
        infrastructure::VaultCloudWebhooksStore,
    },
};

struct StillClock;

impl Clock for StillClock {
    fn seconds(&self) -> u64 {
        0
    }
}

impl ObservationClock for StillClock {
    fn unix_millis(&self) -> Result<u64, Failure> {
        Ok(1_750_000_000_000)
    }
}

fn everything() -> HooksState {
    let (world, hook) = World::with_a_hook();
    world.cloud.gives_up_through(1);
    world.cloud.receives(&hook, github(None, "one"));
    world.cloud.receives(&hook, github(None, "two"));
    world
        .chats
        .answers
        .lock()
        .unwrap()
        .push_back(NoTurn::Refused);
    let elsewhere = format!("hook_{:032x}", 9);
    world.cloud.receives(&elsewhere, github(None, "three"));
    world.lives(None, async |_life| world.settles().await);
    let mut state = world.vault.saved();
    assert_eq!(state.dead_letters.len(), 3);
    state.chosen = Some(ChosenChat {
        order: 5,
        conversation_id: CHAT_B.to_owned(),
        held_seconds: 7,
        tried_seconds: 8,
        last_tried_seconds: 9,
    });
    state.unfinished.push(UnfinishedHook {
        request: "request-1".to_owned(),
        name: "github".to_owned(),
    });
    state.leaving.push(HookId::new(elsewhere).unwrap());
    state
}

fn as_much_as_fits(quote: &str) -> HooksState {
    let mut state = everything();
    let first = state.hooks[0].clone();
    let creator = HookCreator {
        organization_id: quote.repeat(20),
        principal_id: quote.repeat(20),
        credential_id: quote.repeat(20),
    };
    for number in 1.. {
        let asked = UnfinishedHook {
            request: format!("request-of-a-usual-length-{number}"),
            name: "github_app".to_owned(),
        };
        if state.begins_hook(asked.clone()).is_err() {
            assert!(number > 3, "only {number} addresses");
            break;
        }
        let hook_id = HookId::new(format!("hook_{number:032x}")).unwrap();
        let turns = TurnBudget::from_timestamps(vec![9_999_999_999; 10]);
        let hook = HookRecord::new(
            hook_id.clone(),
            HookLabel::new(quote.repeat(80)).unwrap(),
            HookProvider::Stripe,
            first.conversation_id().to_owned(),
            first.url().to_owned(),
            None,
            creator.clone(),
            MAX_EXPIRES_AT_SECONDS,
            Some(MAX_EXPIRES_AT_SECONDS),
            MAX_EXPIRES_AT_SECONDS,
            turns,
        );
        assert!(state.finishes_hook(&asked.request, hook.unwrap()));
        let secret = HookSigningSecret::new(quote.repeat(MAX_SIGNING_SECRET_BYTES)).unwrap();
        let mut with_secret = state.clone();
        if with_secret.gives_secret(hook_id.as_str(), secret).is_ok() {
            state = with_secret;
        }
    }
    for order in state.place.after() + 1..200 {
        let entry = DeadLetterEntry::new(
            format!("webhook_{order:032x}"),
            Some(DeadLetterHook {
                hook_id: first.hook_id().clone(),
                label: Some(HookLabel::new(quote.repeat(80)).unwrap()),
                provider: Some(HookProvider::GithubApp),
            }),
            Some(CHAT_B.to_owned()),
            MAX_EXPIRES_AT_SECONDS,
            MAX_EXPIRES_AT_SECONDS,
            DeadLetterReason::ConversationUnavailable,
        );
        state.sets_aside(order, entry.unwrap());
    }
    assert!(state.dead_letters.len() >= 2);
    state
}

#[tokio::test]
async fn spec_nchook_004_all_of_it_comes_back_from_the_vault_as_it_was() {
    let directory = tempfile::tempdir().unwrap();
    let files = EncryptedFileVault::new(directory.path().join("vault"), Arc::new(OsEntropy));
    let audit = FileAudit::new(directory.path().join("audit"), Arc::new(StillClock));
    let vault = Vault::new(Arc::new(files), Arc::new(audit), Arc::new(StillClock));
    let mut session = vault.session(
        "session_1".to_owned(),
        Caller {
            principal: "owner_1".to_owned(),
            credential: "credential_1".to_owned(),
        },
    );
    let phrase = Passphrase::new("correct-horse-battery-staple".to_owned()).unwrap();
    vault.create(&session.lease(), phrase, &[]).unwrap();
    let generation = vault.unlocked_generation().unwrap();
    let store = VaultCloudWebhooksStore(vault.clone());
    let owner = |account: &str, device: &str| InboxOwner {
        account: account.to_owned(),
        device: device.to_owned(),
    };
    let another_person = owner("account_2", "device_1");
    let owner = owner(ACCOUNT, "device_1");

    assert_eq!(
        store.load(generation, &owner).await,
        Ok(HooksState::default().of(&owner))
    );
    let state = std::thread::spawn(everything).join().unwrap();
    store.save(generation, &state).await.unwrap();
    assert_eq!(store.load(generation, &owner).await, Ok(state.clone()));
    assert!(!format!("{state:?}").contains(SENDER_SECRET));

    for quote in ["\"", "\\", "a"] {
        let quote = quote.to_owned();
        let full = std::thread::spawn(move || as_much_as_fits(&quote));
        let full = full.join().unwrap();
        store.save(generation, &full).await.unwrap();
        assert_eq!(store.load(generation, &owner).await, Ok(full));
    }
    store.save(generation, &state).await.unwrap();

    let nothing = HooksState::default().of(&another_person);
    assert_eq!(
        store.load(generation, &another_person).await,
        Ok(nothing.clone())
    );
    store.save(generation, &nothing).await.unwrap();
    assert_eq!(store.load(generation, &owner).await, Ok(state.clone()));

    let another = generation + 1;
    assert_eq!(store.load(another, &owner).await, Err(StoreError::Locked));
    assert_eq!(store.save(another, &state).await, Err(StoreError::Locked));
    session.close().unwrap();
    assert_eq!(
        store.load(generation, &owner).await,
        Err(StoreError::Locked)
    );
}
