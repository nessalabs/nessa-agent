use std::sync::Arc;

use nessa_vault::{
    application::{Caller, Clock, ObservationClock, Vault},
    domain::{Failure, Passphrase},
    infrastructure::{EncryptedFileVault, FileAudit, OsEntropy},
};

use super::world::{github, World, CHAT_B, SENDER_SECRET};
use crate::nessa_cloud::{
    application::StoreError,
    webhooks::{
        application::{HooksVaultStore, NoTurn},
        domain::{ChosenChat, HookId, HooksState, UnfinishedHook},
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
        since_seconds: 7,
    });
    state.unfinished.push(UnfinishedHook {
        request: "request-1".to_owned(),
        name: "github".to_owned(),
    });
    state.leaving.push(HookId::new(elsewhere).unwrap());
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

    assert_eq!(store.load(generation).await, Ok(HooksState::default()));
    let state = std::thread::spawn(everything).join().unwrap();
    store.save(generation, &state).await.unwrap();
    assert_eq!(store.load(generation).await, Ok(state.clone()));
    assert!(!format!("{state:?}").contains(SENDER_SECRET));

    let another = generation + 1;
    assert_eq!(store.load(another).await, Err(StoreError::Locked));
    assert_eq!(store.save(another, &state).await, Err(StoreError::Locked));
    session.close().unwrap();
    assert_eq!(store.load(generation).await, Err(StoreError::Locked));
}
