mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use nessa_account_key::application::{
    AccountKeys, KeptStore, KeySeen, KeysSeen, KnownPerson, PeopleStore, RecoveryCodes, SeenKey,
    StoreProblem, Trust,
};
use nessa_account_key::domain::{
    Accepted, AccountKeyProblem, Answered, ComparedDevice, EarlierKey, EarlierSecretHere, Held,
    Kept, KeptJoining, KeptLettingIn, KnownKey, OwnKey, SentYes, Settled,
};
use nessa_account_key::infrastructure::os::OsEntropy;
use nessa_account_key::infrastructure::sqlite::EncryptedStore;
use nessa_account_key::infrastructure::vault_codes::VaultCodes;
use nessa_account_key_core::{Joining, LettingIn, Seen};
use nessa_cloud_contract::{ApprovalShown, KeyUse};
use nessa_cloud_sealing::{AccountSecret, ApprovalNonce, Halves};
use nessa_vault::application::{Caller, Clock, ObservationClock, Session, Vault};
use nessa_vault::domain::{Failure, Passphrase, RecoveryCode};
use nessa_vault::infrastructure::{EncryptedFileVault, FileAudit, OsEntropy as VaultEntropy};
use nessa_vault::test_support::StandInDeviceKeys;
use support::{by_person, lets_in, order, order_by, Cloud, Device};

struct Wall;

impl ObservationClock for Wall {
    fn unix_millis(&self) -> Result<u64, Failure> {
        Ok(1_800_000_000_000)
    }
}

impl Clock for Wall {
    fn seconds(&self) -> u64 {
        1_800_000_000
    }
}

struct Computer {
    root: PathBuf,
    vault: Arc<Vault>,
    session: Session,
}

fn passphrase() -> Passphrase {
    Passphrase::new("a disposable vault test passphrase".into()).unwrap()
}

fn vault_in(root: &Path) -> (Arc<Vault>, Session) {
    let clock = Arc::new(Wall);
    let files = EncryptedFileVault::new(root.join("vault"), Arc::new(VaultEntropy))
        .with_recovery(Arc::new(StandInDeviceKeys::default()), clock.clone());
    let audit = Arc::new(FileAudit::new(root.join("audit"), clock.clone()));
    let vault = Vault::new(Arc::new(files), audit, clock);
    let session = vault.session(
        support::key_id(),
        Caller {
            principal: "person".into(),
            credential: "credential".into(),
        },
    );
    (vault, session)
}

impl Computer {
    fn new(root: &Path) -> Self {
        let (vault, session) = vault_in(root);
        vault.create(&session.lease(), passphrase(), &[]).unwrap();
        Self {
            root: root.to_owned(),
            vault,
            session,
        }
    }

    fn opens_again(&mut self) {
        self.session.close().unwrap();
        let (vault, session) = vault_in(&self.root);
        vault.unlock(&session.lease(), passphrase()).unwrap();
        (self.vault, self.session) = (vault, session);
    }

    fn database(&self) -> PathBuf {
        self.root.join("private/account-key")
    }

    fn store(&self) -> EncryptedStore {
        EncryptedStore::new(self.database(), self.vault.clone(), Arc::new(OsEntropy))
    }

    fn generation(&self) -> u64 {
        self.vault.unlocked_generation().unwrap()
    }

    fn makes_a_code(&self) -> String {
        let lease = self.session.lease();
        let code = self.vault.make_recovery_code(&lease).unwrap();
        let written = code.written().to_string();
        let typed = RecoveryCode::read(&written).unwrap();
        self.vault.confirm_recovery_code(&lease, &typed).unwrap();
        written
    }

    fn keys_of(&self, device: &Device) -> AccountKeys {
        let store = Arc::new(self.store());
        let codes = VaultCodes::new(self.vault.clone());
        codes.lend(self.session.lease());
        let mut world = device.world(device.directory.clone());
        world.kept = store.clone();
        world.people = store.clone();
        world.keys_seen = store;
        world.codes = Arc::new(codes);
        AccountKeys::new(world)
    }
}

fn person(number: u8, version: u32) -> KnownPerson {
    let key = |version| KnownKey {
        version,
        halves: Halves {
            sealing: [number; 32],
            signing: [number + 1; 32],
        },
        approver: (number != 1).then_some([number + 2; 32]),
    };
    KnownPerson {
        newest: key(version),
        approved: (version > 1).then(|| key(1)),
    }
}

fn own_key(version: u32) -> OwnKey {
    OwnKey {
        version,
        secret: AccountSecret::random(&OsEntropy).unwrap(),
        code: support::halves(3),
        earlier: (1..version)
            .map(|version| EarlierKey {
                version,
                secret: match version {
                    1 => EarlierSecretHere::Unread,
                    2 => EarlierSecretHere::Lost,
                    _ => EarlierSecretHere::Open(AccountSecret::random(&OsEntropy).unwrap()),
                },
            })
            .collect(),
    }
}

async fn a_person_is_replaced_only_when_the_caller_knew_them(store: &dyn PeopleStore, at: u64) {
    let (one, two) = (person(1, 1), person(3, 2));
    assert_eq!(store.person(at, "me", "friend").await, Ok(None));
    let trusts = async |had, key| store.trust(at, "me", "friend", had, key).await;
    assert_eq!(trusts(Some(&two), &one).await, Ok(Trust::Changed));
    assert_eq!(trusts(None, &one).await, Ok(Trust::Kept));
    assert_eq!(trusts(None, &two).await, Ok(Trust::Changed));
    assert_eq!(
        store.person(at, "me", "friend").await,
        Ok(Some(one.clone()))
    );
    assert_eq!(trusts(Some(&one), &two).await, Ok(Trust::Kept));
    assert_eq!(store.person(at, "me", "friend").await, Ok(Some(two)));
    assert_eq!(store.person(at, "another", "friend").await, Ok(None));
    assert_eq!(
        store.person(at + 1, "me", "friend").await,
        Err(StoreProblem::Locked)
    );
}

async fn only_a_newer_list_replaces_the_one_seen(store: &dyn KeysSeen, at: u64) {
    let key = SeenKey {
        account: "me",
        owner: "friend",
        key: "key_1",
    };
    let seen = |account_key_version, version, revision, signature: &str| KeySeen {
        account_key_version,
        version,
        revision,
        signature: signature.to_owned(),
    };
    assert_eq!(store.newest(at, key).await, Ok(None));
    let first = seen(2, 1, 5, "one");
    let steps = [
        (first.clone(), first.clone()),
        (seen(2, 1, 4, "older"), first.clone()),
        (seen(2, 1, 5, "another"), first.clone()),
        (seen(1, 2, 1, "older signer"), first),
        (seen(3, 2, 1, "next"), seen(3, 2, 1, "next")),
    ];
    for (offered, kept) in steps {
        assert_eq!(
            store.keep_the_newer(at, key, offered).await,
            Ok(kept.clone())
        );
        assert_eq!(store.newest(at, key).await, Ok(Some(kept)));
    }
    let mine = SeenKey { owner: "me", ..key };
    assert_eq!(store.newest(at, mine).await, Ok(None));
    let over = Err(StoreProblem::Locked);
    assert_eq!(store.newest(at + 1, key).await, over);
    let late = seen(4, 3, 1, "late");
    assert_eq!(
        store.keep_the_newer(at + 1, key, late).await,
        Err(StoreProblem::Locked)
    );
}

fn answered() -> Answered {
    Answered {
        by: "device_2".into(),
        signing: [5; 32],
        nonce: [4; 32],
        version: 3,
        halves: person(5, 3).newest.halves,
    }
}

fn everything_kept() -> Kept {
    let accepted = Accepted {
        seen: Seen {
            version: 3,
            revision: 9,
        },
        signature: "signature".into(),
    };
    let shown = ApprovalShown {
        sealing: "sealing".into(),
        signing: "signing".into(),
        nonce: "nonce".into(),
    };
    Kept {
        compared: vec![ComparedDevice {
            device: "device_2".into(),
            signing: [6; 32],
        }],
        held: Some(Held {
            key: own_key(3),
            approved: Some(own_key(2)),
            accepted: accepted.clone(),
            server_access: true,
            devices: vec!["device_1".into(), "device_2".into()],
        }),
        firsts: vec![own_key(1), own_key(5)],
        making: vec![own_key(4), own_key(3)],
        newest: Some(accepted),
        sent_yes: vec![SentYes {
            approval: "approval_1".into(),
            device: "device_3".into(),
            version: 3,
        }],
        joining: Some(KeptJoining {
            request: "request_1".into(),
            nonce: ApprovalNonce::random(&OsEntropy).unwrap(),
            approval: Some("approval_2".into()),
            expires_at_ms: 7,
            progress: Joining::Answered {
                answer: answered(),
                confirmed: true,
            },
        }),
        letting_in: vec![KeptLettingIn {
            approval: "approval_1".into(),
            device: "device_3".into(),
            expires_at_ms: 8,
            counts_until_ms: 9,
            over: true,
            answer_request: "request_2".into(),
            answer: answered(),
            progress: LettingIn::keeps("promise".to_owned()).reads(shown, |_, _| true),
        }],
        settled: Some(Settled {
            version: 2,
            server_access: true,
            doubts: 4,
        }),
        doubts: 5,
        ..Kept::new(&OsEntropy).unwrap()
    }
}

fn secrets(kept: &Kept) -> [Option<[u8; 32]>; 7] {
    [
        Some(*kept.sealing.expose()),
        Some(*kept.signing.expose()),
        kept.held.as_ref().map(|held| *held.key.secret.expose()),
        kept.firsts.first().map(|first| *first.secret.expose()),
        kept.held
            .as_ref()
            .and_then(|held| held.approved.as_ref())
            .map(|key| *key.secret.expose()),
        kept.firsts.last().map(|last| *last.secret.expose()),
        kept.joining.as_ref().map(|one| *one.nonce.expose()),
    ]
}

#[tokio::test]
async fn both_stores_keep_people_and_lists_by_the_same_rules() {
    let stand_in = Cloud::new().device(1, 1, None).vault;
    a_person_is_replaced_only_when_the_caller_knew_them(&*stand_in, 1).await;
    only_a_newer_list_replaces_the_one_seen(&*stand_in, 1).await;
    let root = tempfile::tempdir().unwrap();
    let computer = Computer::new(root.path());
    let store = computer.store();
    a_person_is_replaced_only_when_the_caller_knew_them(&store, computer.generation()).await;
    only_a_newer_list_replaces_the_one_seen(&store, computer.generation()).await;
}

#[tokio::test]
async fn spec_keyrun_004_what_a_device_keeps_is_the_same_after_a_restart() {
    let root = tempfile::tempdir().unwrap();
    let mut computer = Computer::new(root.path());
    let asked = Cloud::new().device(1, 1, None);
    let mut first = everything_kept();
    first.joining = first.joining.map(|joining| KeptJoining {
        progress: Joining::Asked,
        ..joining
    });
    for kept in [Kept::new(&OsEntropy).unwrap(), first, everything_kept()] {
        let at = computer.generation();
        let store = computer.store();
        store.save(at, &asked.account, &kept).await.unwrap();
        computer.opens_again();
        let read = computer
            .store()
            .load(computer.generation(), &asked.account)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(format!("{read:?}"), format!("{kept:?}"));
        assert_eq!(secrets(&read), secrets(&kept));
    }
}

#[tokio::test]
async fn spec_keyrun_004_nothing_is_kept_in_the_clear() {
    let root = tempfile::tempdir().unwrap();
    let computer = Computer::new(root.path());
    let at = computer.generation();
    let store = computer.store();
    store.save(at, "me", &everything_kept()).await.unwrap();
    let friend = "user_a_friend_of_mine";
    store
        .trust(at, "me", friend, None, &person(1, 1))
        .await
        .unwrap();
    let bytes = std::fs::read(computer.database()).unwrap();
    for text in [friend.as_bytes(), b"SQLite format", b"server_access"] {
        assert!(!bytes.windows(text.len()).any(|part| part == text));
    }
}

#[tokio::test]
async fn spec_keyrun_004_nothing_is_read_or_written_for_an_opening_that_is_over() {
    let root = tempfile::tempdir().unwrap();
    let computer = Computer::new(root.path());
    let store = computer.store();
    let kept = everything_kept();
    let before = computer.generation();
    store.save(before, "me", &kept).await.unwrap();
    computer.vault.lock(&computer.session.lease()).unwrap();
    assert_eq!(store.generation(), None);
    assert!(store.load(before, "me").await.is_err());
    computer
        .vault
        .unlock(&computer.session.lease(), passphrase())
        .unwrap();
    let late = store
        .save(before, "me", &Kept::new(&OsEntropy).unwrap())
        .await;
    assert_eq!(late, Err(StoreProblem::Locked));
    let read = store.load(computer.generation(), "me").await.unwrap();
    assert_eq!(secrets(&read.unwrap()), secrets(&kept));
}

#[tokio::test]
async fn spec_keyrun_004_a_damaged_store_is_refused_and_left_as_it_is() {
    let root = tempfile::tempdir().unwrap();
    let computer = Computer::new(root.path());
    let at = computer.generation();
    let store = computer.store();
    store.save(at, "me", &everything_kept()).await.unwrap();
    let mut bytes = std::fs::read(computer.database()).unwrap();
    bytes[100] ^= 1;
    std::fs::write(computer.database(), &bytes).unwrap();
    assert!(matches!(
        store.load(at, "me").await,
        Err(StoreProblem::Unavailable)
    ));
    assert_eq!(std::fs::read(computer.database()).unwrap(), bytes);
}

#[tokio::test]
async fn spec_keyrun_004_a_new_vault_starts_with_nothing_of_the_one_before() {
    let root = tempfile::tempdir().unwrap();
    let computer = Computer::new(root.path());
    let store = computer.store();
    store
        .save(computer.generation(), "me", &everything_kept())
        .await
        .unwrap();
    std::fs::remove_dir_all(root.path().join("vault")).unwrap();
    let another = Computer::new(root.path());
    let store = another.store();
    let read = store.load(another.generation(), "me").await.unwrap();
    assert!(read.is_none());
    let kept = everything_kept();
    store.save(another.generation(), "me", &kept).await.unwrap();
    let read = store.load(another.generation(), "me").await.unwrap();
    assert_eq!(secrets(&read.unwrap()), secrets(&kept));
}

#[tokio::test]
async fn spec_keyrun_005_the_vaults_own_code_and_store_carry_a_device_through() {
    let root = tempfile::tempdir().unwrap();
    let mut computer = Computer::new(root.path());
    let cloud = Cloud::new();
    let laptop = cloud.device(1, 1, None);
    let keys = computer.keys_of(&laptop);
    assert_eq!(
        keys.create(order(&keys)).await,
        Err(AccountKeyProblem::RecoveryCodeMissing)
    );
    let written = computer.makes_a_code();
    keys.create(order(&keys)).await.unwrap();
    keys.keep_up().await.unwrap();
    let at = computer.generation();
    let codes = VaultCodes::new(computer.vault.clone());
    let code = codes.current(at).await.unwrap().unwrap();
    assert!(!code.needs_locking);
    let friend = cloud.first_device(2, 4, 2).await;
    let id = support::key_id();
    keys.artifact_key_for(order_by(&keys, by_person()), &id, KeyUse::Copy)
        .await
        .unwrap();
    keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await
        .unwrap();
    computer.opens_again();
    let keys = computer.keys_of(&laptop);
    let mine = keys
        .open_artifact_key(&laptop.account, &id, KeyUse::Copy, None)
        .await
        .unwrap();
    let theirs = friend
        .keys()
        .open_artifact_key(&laptop.account, &id, KeyUse::Copy, None)
        .await
        .unwrap();
    assert_eq!(mine.secret.expose(), theirs.secret.expose());
    let lost_everything = cloud.device(1, 9, None);
    let other_root = tempfile::tempdir().unwrap();
    let other = Computer::new(other_root.path());
    let keys = other.keys_of(&lost_everything);
    assert_eq!(
        keys.recover(order(&keys), "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG")
            .await,
        Err(AccountKeyProblem::RecoveryCodeWrong)
    );
    keys.recover(order(&keys), &written).await.unwrap();
    keys.keep_up().await.unwrap();
    let taken = VaultCodes::new(other.vault.clone())
        .current(other.generation())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(taken.halves, code.halves);
}

#[tokio::test]
async fn spec_keyrun_005_the_code_is_taken_only_for_the_window_that_opened_the_vault() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let new = cloud.device(1, 2, None);
    lets_in(&laptop, &new).await;
    let root = tempfile::tempdir().unwrap();
    let computer = Computer::new(root.path());
    let codes = VaultCodes::new(computer.vault.clone());
    let at = computer.generation();
    let halves = support::halves(1);
    assert_eq!(codes.take(at, &halves).await, Ok(false));
    let stranger = computer.vault.session(
        "another window".into(),
        Caller {
            principal: "person".into(),
            credential: "another".into(),
        },
    );
    assert!(!codes.lend(stranger.lease()));
    assert_eq!(codes.take(at, &halves).await, Ok(false));
    assert_eq!(codes.current(at).await, Ok(None));
    assert!(codes.lend(computer.session.lease()));
    assert!(!codes.lend(computer.session.lease()));
    assert!(!codes.lend(stranger.lease()));
    assert_eq!(codes.take(at, &halves).await, Ok(true));
    assert_eq!(codes.current(at).await.unwrap().unwrap().halves, halves);
}
