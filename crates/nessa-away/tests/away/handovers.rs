use crate::{
    chats::{card, moves, said, say, signed_in, Side},
    support::*,
};
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_away::{
    application::{
        Asker, Asks, ChatRecords, Handovers, InvitationDesk, ParcelFiles, ParcelKeys, ParcelLock,
        Received, SignedInAs,
    },
    domain::{ApprovalMode, AwayError, ChatRecord, ChatRuns, Seat, Wish},
    infrastructure::{DiskParcels, FileChatRecords},
    presentation::HandoversArea,
};
use nessa_cloud_contract::{
    Invitation, InvitationKind, InvitationState, InvitationWithMissing, InvitedPerson, NewParcel,
    Parcel, ParcelState, ParcelWay,
};
use nessa_cloud_sealing::{
    from_text, parcel_contents, parcel_part_digest, parcel_statement, random_id, to_text,
    ArtifactSecret, Entropy, ParcelPlace, SealingProblem,
};
use nessa_contract_machines::methods::{
    HandoversAccept, HandoversDecline, HandoversEnd, HandoversList, HandoversListAsks,
    HandoversStart,
};
use nessa_gateway_frame::{
    testing::{ask, owner_on, person, Happened, StandInConnection},
    ConnectionIds, OnConnection,
};
use nessa_session_store::RecordStorage;
use serde_json::json;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use tokio::sync::Notify;

const GIVER: &str = "user_saurav";
const RECEIVER: &str = "user_alex";
const PEOPLE: [(&str, &str); 3] = [(GIVER, "saurav"), (RECEIVER, "alex"), ("user_sam", "sam")];
const OWNER: Asker<'_> = Asker {
    organization: "org",
    principal: "owner",
};
const TITLE: &str = "Fix the sign-in";

struct Counted(AtomicU64);

impl Entropy for Counted {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), SealingProblem> {
        let number = self.0.fetch_add(1, Ordering::SeqCst).to_be_bytes();
        bytes.fill(7);
        bytes[..8].copy_from_slice(&number);
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lost {
    Nothing,
    Ask(usize),
    Answer(usize),
}

struct Post {
    invitations: Mutex<BTreeMap<String, Invitation>>,
    parts: Mutex<BTreeMap<String, Vec<u8>>>,
    calls: AtomicUsize,
    uploads: AtomicUsize,
    holds_uploads: AtomicBool,
    has_more: AtomicBool,
    lost: Mutex<Lost>,
}

fn invited((account, username): (&str, &str)) -> InvitedPerson {
    InvitedPerson {
        account: account.into(),
        username: Some(username.into()),
    }
}

fn gone() -> AwayError {
    AwayError::Cloud("Nessa Cloud can't be reached".into())
}

fn refused() -> AwayError {
    AwayError::Cloud("Nessa Cloud refused it".into())
}

impl Post {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            invitations: Mutex::default(),
            parts: Mutex::default(),
            calls: AtomicUsize::new(0),
            uploads: AtomicUsize::new(0),
            holds_uploads: AtomicBool::new(false),
            has_more: AtomicBool::new(false),
            lost: Mutex::new(Lost::Nothing),
        })
    }

    fn call<T>(&self, work: impl FnOnce() -> Result<T, AwayError>) -> Result<T, AwayError> {
        let number = self.calls.fetch_add(1, Ordering::SeqCst);
        let lost = *self.lost.lock().unwrap();
        if lost == Lost::Ask(number) {
            return Err(gone());
        }
        let done = work();
        if lost == Lost::Answer(number) {
            return Err(gone());
        }
        done
    }

    fn set(&self, invitation: &str, change: impl FnOnce(&mut Invitation)) {
        let mut all = self.invitations.lock().unwrap();
        change(all.get_mut(invitation).unwrap());
    }

    fn only(&self) -> Invitation {
        let all = self.invitations.lock().unwrap();
        all.values().next_back().unwrap().clone()
    }

    fn missing(&self, parcel: &NewParcel) -> Vec<String> {
        let parts = self.parts.lock().unwrap();
        let digests = parcel.parts.iter().map(|part| part.digest.clone());
        digests
            .filter(|digest| !parts.contains_key(digest))
            .collect()
    }

    fn holds(&self, text: &str) -> bool {
        let parts = self.parts.lock().unwrap();
        let mut parts = parts.values();
        parts.any(|part| {
            part.windows(text.len())
                .any(|window| window == text.as_bytes())
        })
    }
}

fn kept(parcel: &NewParcel, state: ParcelState) -> Parcel {
    let digests = parcel.parts.iter().map(|part| part.digest.as_str());
    Parcel {
        key: parcel.key.clone(),
        locked_for: parcel.locked_for,
        locked: parcel.locked.clone(),
        label: parcel.label.clone(),
        signed_with: parcel.signed_with,
        signature: parcel.signature.clone(),
        state,
        contents: parcel_contents(digests).unwrap(),
        bytes: parcel.parts.iter().map(|part| part.bytes).sum(),
        goes_at_ms: None,
        parts: parcel.parts.clone(),
    }
}

struct Desk {
    post: Arc<Post>,
    me: Mutex<Option<SignedInAs>>,
    late: Mutex<Option<(Arc<Notify>, Arc<Notify>)>>,
}

impl Desk {
    fn me(&self) -> SignedInAs {
        self.me.lock().unwrap().clone().unwrap()
    }

    fn change(
        &self,
        invitation: &str,
        from: &[InvitationState],
        to: InvitationState,
    ) -> Result<(), AwayError> {
        self.post.call(|| {
            let mut all = self.post.invitations.lock().unwrap();
            let one = all.get_mut(invitation).ok_or_else(refused)?;
            if one.state == to {
                return Ok(());
            }
            if !from.contains(&one.state) {
                return Err(refused());
            }
            one.state = to;
            Ok(())
        })
    }
}

#[async_trait]
impl InvitationDesk for Desk {
    async fn signed_in(&self) -> Result<Option<SignedInAs>, AwayError> {
        Ok(self.me.lock().unwrap().clone())
    }

    async fn person(&self, account: &str) -> Result<Option<InvitedPerson>, AwayError> {
        let found = PEOPLE.iter().find(|(known, _)| *known == account);
        self.post.call(|| Ok(found.map(|found| invited(*found))))
    }

    async fn named(&self, username: &str) -> Result<Option<InvitedPerson>, AwayError> {
        let found = PEOPLE.iter().find(|(_, name)| *name == username);
        self.post.call(|| Ok(found.map(|found| invited(*found))))
    }

    async fn read(&self, invitation: &str) -> Result<Option<Invitation>, AwayError> {
        let read = self.post.call(|| {
            Ok(self
                .post
                .invitations
                .lock()
                .unwrap()
                .get(invitation)
                .cloned())
        });
        let late = self.late.lock().unwrap().take();
        if let Some((reached, release)) = late {
            reached.notify_one();
            release.notified().await;
        }
        read
    }

    async fn received(&self) -> Result<Received<Invitation>, AwayError> {
        let me = self.me().account;
        self.post.call(|| {
            let all = self.post.invitations.lock().unwrap();
            Ok(Received {
                items: all.values().filter(|one| one.to == me).cloned().collect(),
                is_whole: !self.post.has_more.load(Ordering::SeqCst),
            })
        })
    }

    async fn offer(
        &self,
        invitation: &str,
        to: &str,
        parcel: &NewParcel,
    ) -> Result<InvitationWithMissing, AwayError> {
        let me = self.me();
        self.post.call(|| {
            let missing = self.post.missing(parcel);
            let mut all = self.post.invitations.lock().unwrap();
            let one = all
                .entry(invitation.to_owned())
                .or_insert_with(|| Invitation {
                    invitation: invitation.to_owned(),
                    kind: InvitationKind::Chat,
                    from: me.account,
                    to: to.to_owned(),
                    from_device: me.device,
                    to_device: None,
                    state: InvitationState::Packing,
                    revision: 1,
                    made_at_ms: 1,
                    since_ms: 1,
                    out: None,
                    back: None,
                });
            if one.state == InvitationState::Packing {
                let is_whole = missing.is_empty();
                let (state, stands) = if is_whole {
                    (ParcelState::Ready, InvitationState::Waiting)
                } else {
                    (ParcelState::Packing, InvitationState::Packing)
                };
                one.out = Some(kept(parcel, state));
                one.state = stands;
            } else if one.out.as_ref().map(|out| &out.key) != Some(&parcel.key) {
                return Err(refused());
            }
            Ok(InvitationWithMissing {
                invitation: one.clone(),
                missing,
            })
        })
    }

    async fn cancel(&self, invitation: &str, to: &str) -> Result<(), AwayError> {
        let is_known = {
            let all = self.post.invitations.lock().unwrap();
            all.contains_key(invitation)
        };
        if !is_known {
            let me = self.me();
            return self.post.call(|| {
                let mut all = self.post.invitations.lock().unwrap();
                all.insert(
                    invitation.to_owned(),
                    Invitation {
                        invitation: invitation.to_owned(),
                        kind: InvitationKind::Chat,
                        from: me.account,
                        to: to.to_owned(),
                        from_device: me.device,
                        to_device: None,
                        state: InvitationState::Cancelled,
                        revision: 1,
                        made_at_ms: 1,
                        since_ms: 1,
                        out: None,
                        back: None,
                    },
                );
                Ok(())
            });
        }
        let from = [InvitationState::Packing, InvitationState::Waiting];
        self.change(invitation, &from, InvitationState::Cancelled)
    }

    async fn accept(&self, invitation: &str) -> Result<(), AwayError> {
        let device = self.me().device;
        self.post.call(|| {
            let mut all = self.post.invitations.lock().unwrap();
            let one = all.get_mut(invitation).ok_or_else(refused)?;
            if one.state == InvitationState::Waiting {
                one.state = InvitationState::Accepted;
                one.to_device = Some(device.clone());
            }
            if one.to_device.as_ref() == Some(&device) {
                Ok(())
            } else {
                Err(refused())
            }
        })
    }

    async fn decline(&self, invitation: &str) -> Result<Invitation, AwayError> {
        self.post.call(|| {
            let mut all = self.post.invitations.lock().unwrap();
            let one = all.get_mut(invitation).ok_or_else(refused)?;
            if one.state == InvitationState::Waiting {
                one.state = InvitationState::Declined;
            }
            Ok(one.clone())
        })
    }

    async fn take_back(&self, invitation: &str) -> Result<(), AwayError> {
        let from = [InvitationState::Accepted];
        self.change(invitation, &from, InvitationState::TakenBack)
    }

    async fn give_back(
        &self,
        invitation: &str,
        parcel: &NewParcel,
    ) -> Result<InvitationWithMissing, AwayError> {
        self.post.call(|| {
            let missing = self.post.missing(parcel);
            let mut all = self.post.invitations.lock().unwrap();
            let one = all.get_mut(invitation).ok_or_else(refused)?;
            let may_change = one.back.as_ref().is_none_or(|back| {
                matches!(back.state, ParcelState::Packing | ParcelState::Expired)
            });
            let stands = [InvitationState::Accepted, InvitationState::Returned];
            if !stands.contains(&one.state) {
                return Err(refused());
            }
            if may_change {
                let state = if missing.is_empty() {
                    ParcelState::Ready
                } else {
                    ParcelState::Packing
                };
                one.back = Some(kept(parcel, state));
                one.state = InvitationState::Returned;
            } else if one.back.as_ref().map(|back| &back.key) != Some(&parcel.key) {
                return Err(refused());
            }
            Ok(InvitationWithMissing {
                invitation: one.clone(),
                missing,
            })
        })
    }

    async fn say_taken(&self, invitation: &str, key: &str) -> Result<(), AwayError> {
        self.post.call(|| {
            let mut all = self.post.invitations.lock().unwrap();
            let one = all.get_mut(invitation).ok_or_else(refused)?;
            let back = one.back.as_mut().filter(|back| back.key == key);
            back.ok_or_else(refused)?.state = ParcelState::Taken;
            Ok(())
        })
    }

    async fn put_part(
        &self,
        _: &str,
        _: ParcelWay,
        digest: &str,
        sealed: Vec<u8>,
    ) -> Result<(), AwayError> {
        assert_eq!(parcel_part_digest(&sealed), digest);
        self.post.uploads.fetch_add(1, Ordering::SeqCst);
        if self.post.holds_uploads.load(Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        self.post.call(|| {
            let mut parts = self.post.parts.lock().unwrap();
            parts.insert(digest.to_owned(), sealed);
            Ok(())
        })
    }

    async fn part(&self, _: &str, _: ParcelWay, digest: &str) -> Result<Vec<u8>, AwayError> {
        self.post.call(|| {
            let parts = self.post.parts.lock().unwrap();
            parts.get(digest).cloned().ok_or_else(refused)
        })
    }
}

type Held = Arc<Mutex<BTreeMap<String, (String, [u8; 32])>>>;

struct Keyring {
    me: &'static str,
    held: Held,
    entropy: Arc<Counted>,
}

fn signed(place: ParcelPlace<'_>, parcel: &NewParcel) -> String {
    let statement = parcel_statement(place, parcel).unwrap();
    to_text(parcel_part_digest(&statement).as_bytes())
}

#[async_trait]
impl ParcelKeys for Keyring {
    async fn lock(&self, of: ParcelPlace<'_>) -> Result<ParcelLock, AwayError> {
        assert_eq!(of.sender(), self.me);
        let secret = ArtifactSecret::random(self.entropy.as_ref()).unwrap();
        let key = random_id(self.entropy.as_ref(), "key_").unwrap();
        let to = of.receiver().to_owned();
        let mut held = self.held.lock().unwrap();
        held.insert(key.clone(), (to, *secret.expose()));
        Ok(ParcelLock {
            locked: to_text(key.as_bytes()),
            key,
            locked_for: 1,
            secret,
        })
    }

    async fn sign(&self, of: ParcelPlace<'_>, parcel: NewParcel) -> Result<NewParcel, AwayError> {
        assert_eq!(of.sender(), self.me);
        let signature = signed(of, &parcel);
        Ok(NewParcel {
            signature,
            ..parcel
        })
    }

    async fn open(
        &self,
        of: ParcelPlace<'_>,
        parcel: &NewParcel,
    ) -> Result<ArtifactSecret, AwayError> {
        if signed(of, parcel) != parcel.signature {
            return Err(AwayError::Parcel("someone else signed it".into()));
        }
        let key = String::from_utf8(from_text(&parcel.locked).unwrap()).unwrap();
        let held = self.held.lock().unwrap();
        let (to, secret) = held.get(&key).unwrap();
        assert_eq!(to, self.me);
        Ok(ArtifactSecret::read(secret).unwrap())
    }
}

#[derive(Default)]
struct Disk {
    is_full: AtomicBool,
}

impl Disk {
    fn room(&self) -> Result<(), AwayError> {
        if self.is_full.load(Ordering::SeqCst) {
            return Err(AwayError::Record("the disk is full".into()));
        }
        Ok(())
    }
}

#[async_trait]
impl ParcelFiles for Disk {
    async fn empty(&self, folder: &Path) -> Result<(), AwayError> {
        DiskParcels.empty(folder).await
    }

    async fn size(&self, file: &Path) -> Result<u64, AwayError> {
        DiskParcels.size(file).await
    }

    async fn read(&self, file: &Path, from: u64, most: u64) -> Result<Vec<u8>, AwayError> {
        DiskParcels.read(file, from, most).await
    }

    async fn write(&self, file: &Path, bytes: Vec<u8>) -> Result<(), AwayError> {
        self.room()?;
        DiskParcels.write(file, bytes).await
    }

    async fn append(&self, file: &Path, bytes: Vec<u8>) -> Result<(), AwayError> {
        let half = bytes[..bytes.len() / 2].to_vec();
        DiskParcels.append(file, half).await?;
        self.room()?;
        let rest = bytes[bytes.len() / 2..].to_vec();
        DiskParcels.append(file, rest).await
    }
}

struct Computer {
    world: World,
    side: Arc<Side>,
    storage: Arc<RecordStorage>,
    records: Arc<FileChatRecords>,
    desk: Arc<Desk>,
    keys: Arc<Keyring>,
    disk: Arc<Disk>,
    handovers: Arc<Handovers>,
}

fn started(
    world: &World,
    side: &Arc<Side>,
    storage: &Arc<RecordStorage>,
    records: &Arc<FileChatRecords>,
    desk: &Arc<Desk>,
    keys: &Arc<Keyring>,
    disk: &Arc<Disk>,
) -> Arc<Handovers> {
    let entropy = keys.entropy.clone();
    let moves = moves(world, side, storage, records);
    let look_every = Duration::from_secs(3_600);
    let handovers = Handovers::new(
        moves,
        desk.clone(),
        keys.clone(),
        disk.clone(),
        entropy,
        look_every,
    );
    Arc::new(handovers)
}

impl Computer {
    fn new(account: &'static str, has_chat: bool, post: &Arc<Post>, held: &Held) -> Self {
        let world = World::new();
        let at = world.dir.path().canonicalize().unwrap();
        let side = if has_chat {
            Side::new(Some(card("a-model")), Some(world.project.clone()))
        } else {
            Side::new(None, Some(world.project.clone()))
        };
        let storage = Arc::new(RecordStorage::new(at.join("nessa/histories")).unwrap());
        let records = Arc::new(FileChatRecords::new(at.join("nessa/chats")));
        let desk = Arc::new(Desk {
            post: post.clone(),
            me: Mutex::new(Some(SignedInAs {
                account: account.into(),
                device: format!("device_of_{account}"),
            })),
            late: Mutex::default(),
        });
        let first = if has_chat { 1 } else { 1 << 32 };
        let keys = Arc::new(Keyring {
            me: account,
            held: held.clone(),
            entropy: Arc::new(Counted(AtomicU64::new(first))),
        });
        let disk = Arc::new(Disk::default());
        Self {
            handovers: started(&world, &side, &storage, &records, &desk, &keys, &disk),
            world,
            side,
            storage,
            records,
            desk,
            keys,
            disk,
        }
    }

    fn starts_again(&mut self) {
        let Self {
            world,
            side,
            storage,
            records,
            desk,
            keys,
            disk,
            ..
        } = &*self;
        self.handovers = started(world, side, storage, records, desk, keys, disk);
    }

    async fn says(&self, chat: &str, text: &str) {
        say(self.storage.as_ref(), SessionId::new(chat).unwrap(), text).await;
    }

    async fn said(&self, chat: &str) -> Vec<String> {
        said(self.storage.as_ref(), SessionId::new(chat).unwrap()).await
    }

    fn record(&self, chat: &str) -> Option<ChatRecord> {
        ChatRecords::read(self.records.as_ref(), chat).unwrap()
    }

    fn may_run(&self, chat: &str) -> bool {
        self.record(chat)
            .map_or(self.keys.me == GIVER, |record| record.may_run_here())
    }

    fn actions(&self) -> Vec<String> {
        let notes = self.world.notes.0.lock().unwrap();
        notes.iter().map(|note| note.action.to_string()).collect()
    }

    fn told(&self, chat: &str) -> Option<String> {
        self.record(chat).unwrap().told
    }
}

struct Two {
    post: Arc<Post>,
    giver: Computer,
    receiver: Computer,
}

impl Two {
    async fn new() -> Self {
        let (post, held) = (Post::new(), Held::default());
        let two = Self {
            giver: Computer::new(GIVER, true, &post, &held),
            receiver: Computer::new(RECEIVER, false, &post, &held),
            post,
        };
        *two.giver.side.title.lock().unwrap() = Some(TITLE.into());
        two.giver.says(THREAD, "first").await;
        two
    }

    async fn offered(&self) -> Asks {
        let handed = self.giver.handovers.hand_off(THREAD, "alex", "owner").await;
        assert!(!handed.unwrap().may_run_here());
        self.giver.handovers.go_on(THREAD).await.unwrap();
        let mut asks = self.receiver.handovers.received().await.unwrap().items;
        assert_eq!(asks.len(), 1);
        asks.remove(0)
    }

    async fn accepted(&self) -> String {
        let asks = self.offered().await;
        let invitation = &asks.between.invitation;
        let handovers = &self.receiver.handovers;
        let taken = handovers
            .accept(invitation, Some("a-project"), &OWNER)
            .await;
        let record = taken.unwrap();
        assert!(record.may_run_here());
        record.chat
    }

    async fn handed_back(&self) -> String {
        let theirs = self.accepted().await;
        self.receiver.says(&theirs, "second").await;
        let handovers = &self.receiver.handovers;
        handovers.hand_back(&theirs, "owner").await.unwrap();
        assert!(!self.receiver.may_run(&theirs));
        handovers.go_on(&theirs).await.unwrap();
        theirs
    }

    fn is_one_owner(&self, theirs: &str) {
        let both = self.giver.may_run(THREAD) && self.receiver.may_run(theirs);
        assert!(!both, "both may write");
    }
}

#[tokio::test]
async fn spec_handover_010_a_chat_goes_to_someone_and_comes_back_whole() {
    let two = Two::new().await;
    let asks = two.offered().await;
    assert_eq!(asks.title, TITLE);
    assert_eq!(asks.between.name, "saurav");
    assert!(asks.bytes > 0);
    assert!(!two.post.holds("first") && !two.post.holds(TITLE));

    let handovers = &two.receiver.handovers;
    let invitation = &asks.between.invitation;
    let taken = handovers.accept(invitation, Some("a-project"), &OWNER);
    let theirs = taken.await.unwrap().chat;
    assert_ne!(theirs, THREAD);
    assert!(handovers.received().await.unwrap().items.is_empty());
    assert_eq!(two.receiver.said(&theirs).await, ["first"]);
    let card = two.receiver.side.cards.lock().unwrap().clone().unwrap();
    assert_eq!(card.model, "a-model");
    assert_eq!(card.approval_mode, ApprovalMode::Ask);
    let title = two.receiver.side.title.lock().unwrap().clone();
    assert_eq!(title.as_deref(), Some(TITLE));

    two.giver.handovers.go_on(THREAD).await.unwrap();
    let record = two.giver.record(THREAD).unwrap();
    assert!(matches!(record.runs, ChatRuns::HandedTo(handed) if handed.is_theirs));

    two.receiver.says(&theirs, "second").await;
    handovers.hand_back(&theirs, "owner").await.unwrap();
    handovers.go_on(&theirs).await.unwrap();
    two.is_one_owner(&theirs);
    two.giver.handovers.go_on(THREAD).await.unwrap();
    assert!(two.giver.may_run(THREAD));
    assert_eq!(two.giver.said(THREAD).await, ["first", "second"]);
    let told = two.giver.told(THREAD);
    assert_eq!(told.as_deref(), Some("alex handed it back"));

    handovers.go_on(&theirs).await.unwrap();
    let record = two.receiver.record(&theirs).unwrap();
    assert!(matches!(record.runs, ChatRuns::Received(received) if received.seat == Seat::Shut));
    assert_eq!(two.receiver.said(&theirs).await, ["first", "second"]);

    two.giver.says(THREAD, "third").await;
    *two.receiver.side.cards.lock().unwrap() = None;
    let again = two.accepted().await;
    assert_ne!(again, theirs);
    let said = two.receiver.said(&again).await;
    assert_eq!(said, ["first", "second", "third"]);
}

#[tokio::test]
async fn spec_handover_006_a_lost_call_at_every_step_carries_on() {
    let lost: [fn(usize) -> Lost; 2] = [Lost::Ask, Lost::Answer];
    for lost in lost {
        for number in 0.. {
            let mut two = Two::new().await;
            *two.post.lost.lock().unwrap() = lost(number);
            let handed = two.giver.handovers.hand_off(THREAD, "alex", "owner").await;
            if handed.is_err() {
                assert!(two.giver.record(THREAD).is_none());
                let again = two.giver.handovers.hand_off(THREAD, "alex", "owner").await;
                again.unwrap();
            }
            while two.giver.handovers.go_on(THREAD).await.is_err() {
                two.giver.starts_again();
            }
            let invitation = two.post.only().invitation;
            let mut theirs = String::new();
            for _ in 0..3 {
                let handovers = &two.receiver.handovers;
                let taken = handovers.accept(&invitation, None, &OWNER).await;
                if let Ok(record) = taken {
                    theirs = record.chat;
                    break;
                }
                two.receiver.starts_again();
            }
            two.is_one_owner(&theirs);
            two.receiver.says(&theirs, "second").await;
            let back = two.receiver.handovers.hand_back(&theirs, "owner").await;
            back.unwrap();
            while two.receiver.handovers.go_on(&theirs).await.is_err() {
                two.receiver.starts_again();
                two.is_one_owner(&theirs);
            }
            while two.giver.handovers.go_on(THREAD).await.is_err() {
                two.giver.starts_again();
                assert!(!two.giver.may_run(THREAD));
            }
            while two.receiver.handovers.go_on(&theirs).await.is_err() {
                two.receiver.starts_again();
            }
            assert!(two.giver.may_run(THREAD) && !two.receiver.may_run(&theirs));
            assert_eq!(two.giver.said(THREAD).await, ["first", "second"]);
            let calls = two.post.calls.load(Ordering::SeqCst);
            if number >= calls {
                assert!(number > 15, "only {number} calls were tried");
                break;
            }
        }
    }
}

#[tokio::test]
async fn spec_handover_006_a_full_disk_on_either_side_loses_nothing() {
    let two = Two::new().await;
    let fills = |computer: &Computer, is_full| {
        computer.disk.is_full.store(is_full, Ordering::SeqCst);
    };
    fills(&two.giver, true);
    let handed = two.giver.handovers.hand_off(THREAD, "alex", "owner").await;
    handed.unwrap();
    two.giver.handovers.go_on(THREAD).await.unwrap_err();
    assert!(!two.giver.may_run(THREAD) && two.post.parts.lock().unwrap().is_empty());
    fills(&two.giver, false);
    two.giver.handovers.go_on(THREAD).await.unwrap();

    let invitation = two.post.only().invitation;
    let accept = || two.receiver.handovers.accept(&invitation, None, &OWNER);
    fills(&two.receiver, true);
    accept().await.unwrap_err();
    fills(&two.receiver, false);
    let theirs = accept().await.unwrap().chat;
    assert_eq!(two.receiver.said(&theirs).await, ["first"]);
    two.is_one_owner(&theirs);
}

#[tokio::test]
async fn spec_handover_004_an_invitation_that_ends_gives_the_chat_back() {
    for (ends, told) in [
        (InvitationState::Declined, Some("alex declined")),
        (
            InvitationState::Expired,
            Some("alex didn't take it in three days"),
        ),
        (InvitationState::Gone, Some("alex's account was deleted")),
        (InvitationState::Cancelled, None),
    ] {
        let two = Two::new().await;
        let asks = two.offered().await;
        let invitation = &asks.between.invitation;
        let handovers = &two.receiver.handovers;
        match ends {
            InvitationState::Declined => handovers.decline(invitation, "bo").await.unwrap(),
            InvitationState::Cancelled => {
                let giver = &two.giver.handovers;
                giver.wishes(THREAD, Wish::Cancel, "owner").await.unwrap();
            }
            ends => two.post.set(invitation, |one| one.state = ends),
        }
        two.giver.handovers.go_on(THREAD).await.unwrap();
        assert!(two.giver.may_run(THREAD));
        assert_eq!(two.giver.told(THREAD).as_deref(), told);
        let late = handovers.accept(invitation, None, &OWNER).await;
        assert!(matches!(late, Err(AwayError::Stays(_))));
        assert!(handovers.list().unwrap().0.is_empty());
    }
}

#[tokio::test]
async fn spec_handover_003_the_giver_takes_it_back_at_any_time() {
    let two = Two::new().await;
    let theirs = two.accepted().await;
    let giver = &two.giver.handovers;
    giver.wishes(THREAD, Wish::Cancel, "owner").await.unwrap();
    giver.go_on(THREAD).await.unwrap();
    assert!(!two.giver.may_run(THREAD));
    let told = two.giver.told(THREAD);
    assert_eq!(told.as_deref(), Some("alex has it already"));

    giver.wishes(THREAD, Wish::TakeBack, "owner").await.unwrap();
    giver.go_on(THREAD).await.unwrap();
    assert!(two.giver.may_run(THREAD));
    two.receiver.handovers.look().await;
    assert!(!two.receiver.may_run(&theirs));
    let told = two.receiver.told(&theirs);
    assert_eq!(told.as_deref(), Some("saurav took it back"));
}

#[tokio::test]
async fn spec_handover_003_a_chat_taken_back_while_it_works_is_shut_and_then_stopped() {
    let two = Two::new().await;
    let theirs = two.accepted().await;
    let (giver, receiver) = (&two.giver.handovers, &two.receiver.handovers);
    *two.receiver.side.at_work.lock().unwrap() = true;
    giver.wishes(THREAD, Wish::TakeBack, "owner").await.unwrap();
    giver.go_on(THREAD).await.unwrap();
    assert_eq!(receiver.go_on(&theirs).await, Err(AwayError::AtWork));
    assert!(!two.receiver.may_run(&theirs));
    two.is_one_owner(&theirs);
    let halts = &two.receiver.side.halts;
    assert_eq!(halts.load(Ordering::SeqCst), 0);

    *two.receiver.side.at_work.lock().unwrap() = false;
    receiver.go_on(&theirs).await.unwrap();
    assert_eq!(halts.load(Ordering::SeqCst), 1);
    assert_eq!(two.receiver.record(&theirs).unwrap().trouble, None);
}

#[tokio::test]
async fn spec_handover_003_a_cancel_stops_what_is_being_sent() {
    let two = Two::new().await;
    let giver = &two.giver.handovers;
    let handed = giver.hand_off(THREAD, "alex", "owner").await;
    handed.unwrap();
    two.post.holds_uploads.store(true, Ordering::SeqCst);
    let sending = giver.go_on(THREAD);
    let cancels = async {
        while two.post.uploads.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
        giver.wishes(THREAD, Wish::Cancel, "owner").await
    };
    let both = async { tokio::join!(sending, cancels) };
    let both = tokio::time::timeout(Duration::from_secs(20), both).await;
    let (sent, cancelled) = both.unwrap();
    sent.unwrap();
    cancelled.unwrap();
    giver.go_on(THREAD).await.unwrap();
    assert_eq!(two.post.only().state, InvitationState::Cancelled);
    assert!(two.giver.may_run(THREAD));
}

#[tokio::test]
async fn spec_handover_005_accepting_again_never_erases_what_was_made() {
    let two = Two::new().await;
    let theirs = two.accepted().await;
    let invitation = two.post.only().invitation;
    two.receiver.says(&theirs, "second").await;
    let handovers = &two.receiver.handovers;
    handovers.hand_back(&theirs, "owner").await.unwrap();
    let broken = |one: &mut Invitation| one.out.as_mut().unwrap().signature = to_text(b"no");
    two.post.set(&invitation, broken);
    *two.receiver.side.cards.lock().unwrap() = None;
    let again = handovers.accept(&invitation, None, &OWNER).await;
    assert_eq!(again.unwrap().chat, theirs);
    assert!(handovers.go_on(&theirs).await.is_err());
    let again = handovers.accept(&invitation, None, &OWNER).await;
    assert_eq!(again.unwrap().chat, theirs);
    assert_eq!(two.receiver.said(&theirs).await, ["first", "second"]);

    let other = Asker {
        principal: "somebody-else",
        ..OWNER
    };
    let refused = handovers.accept(&invitation, None, &other).await;
    assert!(matches!(refused, Err(AwayError::Stays(_))));
}

#[tokio::test]
async fn spec_handover_004_declining_what_is_over_says_so_and_records_nothing() {
    let two = Two::new().await;
    let invitation = two.offered().await.between.invitation;
    let cancelled = |one: &mut Invitation| one.state = InvitationState::Cancelled;
    two.post.set(&invitation, cancelled);
    let declined = two.receiver.handovers.decline(&invitation, "owner").await;
    assert!(matches!(declined, Err(AwayError::Stays(_))));
    assert!(two.receiver.actions().is_empty());
}

#[tokio::test]
async fn spec_handover_012_who_declined_is_kept_though_the_answer_was_lost() {
    let two = Two::new().await;
    let invitation = two.offered().await.between.invitation;
    let calls = two.post.calls.load(Ordering::SeqCst);
    *two.post.lost.lock().unwrap() = Lost::Answer(calls + 1);
    let handovers = &two.receiver.handovers;
    handovers.decline(&invitation, "bo").await.unwrap_err();
    assert_eq!(two.post.only().state, InvitationState::Declined);
    assert_eq!(two.receiver.actions(), ["chat_decline_asked"]);
    handovers.decline(&invitation, "bo").await.unwrap();
    let notes = two.receiver.world.notes.0.lock().unwrap();
    assert_eq!(notes.last().unwrap().action, "chat_declined");
    assert!(notes.iter().all(|note| note.initiator == "bo"));
}

#[tokio::test]
async fn spec_handover_005_another_account_is_told_which_one_to_sign_in_with() {
    let two = Two::new().await;
    let theirs = two.accepted().await;
    for (computer, chat) in [(&two.giver, THREAD), (&two.receiver, theirs.as_str())] {
        let other = SignedInAs {
            account: "user_sam".into(),
            device: "device_of_sam".into(),
        };
        let me = computer.desk.me.lock().unwrap().replace(other);
        assert!(computer.handovers.go_on(chat).await.is_err());
        let trouble = computer.record(chat).unwrap().trouble.unwrap();
        assert!(trouble.contains("with the account"), "{trouble}");
        *computer.desk.me.lock().unwrap() = me;
        computer.handovers.go_on(chat).await.unwrap();
        assert_eq!(computer.record(chat).unwrap().trouble, None);
    }
}

#[tokio::test]
async fn spec_handover_005_work_that_cant_be_opened_is_told_and_can_be_left() {
    let two = Two::new().await;
    let theirs = two.handed_back().await;
    let invitation = two.post.only().invitation;
    let broken = |one: &mut Invitation| {
        one.back.as_mut().unwrap().signature = to_text(b"someone else");
    };
    two.post.set(&invitation, broken);
    let giver = &two.giver.handovers;
    giver.go_on(THREAD).await.unwrap();
    assert!(!two.giver.may_run(THREAD));
    assert!(two.giver.told(THREAD).unwrap().contains("Take it back"));
    assert_eq!(two.giver.said(THREAD).await, ["first"]);

    giver.wishes(THREAD, Wish::TakeBack, "owner").await.unwrap();
    giver.go_on(THREAD).await.unwrap();
    assert!(two.giver.may_run(THREAD));
    two.receiver.handovers.go_on(&theirs).await.unwrap();
    assert!(!two.receiver.may_run(&theirs));
    assert_eq!(two.receiver.said(&theirs).await, ["first", "second"]);
}

#[tokio::test]
async fn spec_handover_006_work_that_expired_is_sent_again() {
    let two = Two::new().await;
    let theirs = two.handed_back().await;
    let invitation = two.post.only().invitation;
    two.post.parts.lock().unwrap().clear();
    let expired = |one: &mut Invitation| one.back.as_mut().unwrap().state = ParcelState::Expired;
    two.post.set(&invitation, expired);
    two.giver.handovers.go_on(THREAD).await.unwrap();
    assert!(!two.giver.may_run(THREAD));
    two.receiver.handovers.go_on(&theirs).await.unwrap();
    two.giver.handovers.go_on(THREAD).await.unwrap();
    assert_eq!(two.giver.said(THREAD).await, ["first", "second"]);
}

#[tokio::test]
async fn spec_handover_005_a_giver_who_is_gone_leaves_the_chat_with_the_receiver() {
    let two = Two::new().await;
    let theirs = two.accepted().await;
    let handovers = &two.receiver.handovers;
    handovers.hand_back(&theirs, "owner").await.unwrap();
    let invitation = two.post.only().invitation;
    let gone = |one: &mut Invitation| one.state = InvitationState::Gone;
    two.post.set(&invitation, gone);
    handovers.go_on(&theirs).await.unwrap();
    assert!(two.receiver.may_run(&theirs));
    let told = two.receiver.told(&theirs).unwrap();
    assert!(told.contains("stays with you"));
}

#[tokio::test]
async fn spec_handover_009_what_cant_be_handed_off_stays_and_nothing_is_made() {
    let two = Two::new().await;
    let giver = &two.giver.handovers;
    let refused = |error: AwayError| {
        assert!(two.giver.record(THREAD).is_none());
        assert!(two.post.invitations.lock().unwrap().is_empty());
        error
    };
    *two.giver.side.at_work.lock().unwrap() = true;
    let error = giver.hand_off(THREAD, "alex", "owner").await.unwrap_err();
    assert_eq!(refused(error), AwayError::AtWork);
    *two.giver.side.at_work.lock().unwrap() = false;

    let error = giver.hand_off(THREAD, "saurav", "owner").await.unwrap_err();
    assert!(matches!(refused(error), AwayError::Stays(_)));

    let error = giver.hand_off(THREAD, "nobody", "owner").await.unwrap_err();
    assert!(matches!(refused(error), AwayError::Stays(_)));

    let me = two.giver.desk.me.lock().unwrap().take();
    let error = giver.hand_off(THREAD, "alex", "owner").await.unwrap_err();
    assert!(matches!(refused(error), AwayError::NoSignIn(_)));
    *two.giver.desk.me.lock().unwrap() = me;

    let theirs = two.accepted().await;
    let error = giver.hand_off(THREAD, "alex", "owner").await.unwrap_err();
    assert!(matches!(error, AwayError::Stays(_)));
    let handovers = &two.receiver.handovers;
    let error = handovers.hand_off(&theirs, "sam", "owner").await;
    assert!(matches!(error, Err(AwayError::Stays(_))));

    let (post, held) = (Post::new(), Held::default());
    let mut loose = Computer::new(GIVER, true, &post, &held);
    loose.side = Side::new(Some(card("a-model")), None);
    loose.starts_again();
    let error = loose.handovers.hand_off(THREAD, "alex", "owner").await;
    assert!(matches!(error, Err(AwayError::Stays(_))));
    assert!(loose.record(THREAD).is_none());
}

#[tokio::test]
async fn spec_handover_009_an_agent_that_isnt_set_up_is_named_and_nothing_is_kept() {
    let two = Two::new().await;
    let asks = two.offered().await;
    let invitation = &asks.between.invitation;
    *two.receiver.side.agents.lock().unwrap() = Some(vec!["codex".into()]);
    let handovers = &two.receiver.handovers;
    let taken = handovers.accept(invitation, None, &OWNER).await;
    let Err(AwayError::Stays(why)) = taken else {
        panic!("{taken:?}");
    };
    assert!(why.contains("claude"));
    assert!(handovers.list().unwrap().0.is_empty());
    assert_eq!(two.post.only().state, InvitationState::Waiting);
    *two.receiver.side.agents.lock().unwrap() = Some(vec!["claude".into()]);
    let taken = handovers.accept(invitation, None, &OWNER).await;
    assert!(taken.unwrap().may_run_here());
}

#[tokio::test]
async fn spec_handover_012_every_step_is_recorded_with_who() {
    let two = Two::new().await;
    let theirs = two.handed_back().await;
    two.giver.handovers.go_on(THREAD).await.unwrap();
    two.receiver.handovers.go_on(&theirs).await.unwrap();
    let giver = ["chat_handed_off", "chat_came_back", "chat_open_again"];
    assert_eq!(two.giver.actions(), giver);
    let receiver = [
        "chat_accepted",
        "chat_received",
        "chat_handed_back",
        "chat_shut",
    ];
    assert_eq!(two.receiver.actions(), receiver);
    for computer in [&two.giver, &two.receiver] {
        let notes = computer.world.notes.0.lock().unwrap();
        for note in notes.iter() {
            assert_eq!(note.initiator, "owner");
            assert!(note.before != note.after || note.action == "chat_accepted");
            assert!(!note.cause.is_empty());
        }
    }
}

#[tokio::test]
async fn spec_handover_012_a_deleted_chat_ends_its_hand_off_first() {
    let two = Two::new().await;
    let theirs = two.accepted().await;
    two.giver.side.deleted.store(true, Ordering::SeqCst);
    two.giver.handovers.go_on(THREAD).await.unwrap();
    assert_eq!(two.post.only().state, InvitationState::TakenBack);
    two.receiver.handovers.look().await;
    assert!(!two.receiver.may_run(&theirs));

    two.receiver.side.deleted.store(true, Ordering::SeqCst);
    two.receiver.handovers.look().await;
    assert!(two.receiver.record(&theirs).is_none());
    let last = two.receiver.actions().pop();
    assert_eq!(last.as_deref(), Some("chat_received_erased"));
}

#[tokio::test]
async fn spec_handover_012_a_step_that_was_not_recorded_yet_is_recorded_first() {
    let two = Two::new().await;
    *two.giver.world.notes.1.lock().unwrap() = Some("chat_handed_off");
    let handed = two.giver.handovers.hand_off(THREAD, "alex", "owner").await;
    assert!(matches!(handed, Err(AwayError::Unrecorded(_))) || handed.is_ok());
    assert!(two.giver.actions().is_empty());
    *two.giver.world.notes.1.lock().unwrap() = None;
    two.giver.handovers.go_on(THREAD).await.unwrap();
    assert_eq!(two.giver.actions(), ["chat_handed_off"]);
    assert!(!two.giver.may_run(THREAD));
}

#[tokio::test]
async fn spec_handover_008_only_the_owner_hands_a_chat_over() {
    let two = Two::new().await;
    let area = HandoversArea::new(two.giver.handovers.clone());
    let (me, other) = (signed_in("owner"), signed_in("somebody-else"));
    let start = json!({ "requestId": "ask", "sessionId": THREAD, "username": "alex" });
    let refused = Err((Happened::Nothing, "session_not_found", None));

    let asked = ask::<HandoversStart>(area.as_ref(), &other, start.clone()).await;
    assert_eq!(asked, refused);
    assert!(two.giver.record(THREAD).is_none());

    let handed = ask::<HandoversStart>(area.as_ref(), &me, start)
        .await
        .unwrap();
    assert_eq!(handed["stays"], json!(null));
    assert_eq!(handed["handover"]["stage"], "asked");
    let seen = ask::<HandoversList>(area.as_ref(), &other, json!({})).await;
    assert_eq!(seen, Ok(json!({ "items": [], "complete": true })));
    let seen = ask::<HandoversList>(area.as_ref(), &me, json!({}))
        .await
        .unwrap();
    assert_eq!(seen["items"], json!([handed["handover"]]));

    let end = json!({ "requestId": "ask", "sessionId": THREAD, "wish": "cancel" });
    let asked = ask::<HandoversEnd>(area.as_ref(), &other, end.clone()).await;
    assert_eq!(asked, refused);
    let ended = ask::<HandoversEnd>(area.as_ref(), &me, end).await.unwrap();
    assert_eq!(ended["handover"]["stage"], "returning");
    two.giver.handovers.go_on(THREAD).await.unwrap();
    assert!(two.giver.may_run(THREAD));
}

#[tokio::test]
async fn spec_handover_008_someone_elses_acceptance_tells_nothing_about_it() {
    let two = Two::new().await;
    let invitation = two.offered().await.between.invitation;
    let area = HandoversArea::new(two.receiver.handovers.clone());
    let accept = json!({ "requestId": "ask", "invitationId": invitation, "projectId": null });
    let mine = ask::<HandoversAccept>(area.as_ref(), &signed_in("owner"), accept.clone()).await;
    assert_eq!(mine.unwrap()["handover"]["stage"], "here");
    let theirs = ask::<HandoversAccept>(area.as_ref(), &signed_in("somebody-else"), accept).await;
    let nothing = json!({ "handover": null, "stays": "this invitation is over" });
    assert_eq!(theirs, Ok(nothing));
}

#[tokio::test]
async fn a_chat_that_cant_be_checked_is_not_left_out_of_the_list() {
    let two = Two::new().await;
    two.offered().await;
    let area = HandoversArea::new(two.giver.handovers.clone());
    let me = signed_in("owner");
    two.giver.side.unseen.store(true, Ordering::SeqCst);
    let list = ask::<HandoversList>(area.as_ref(), &me, json!({})).await;
    assert!(list.is_err());
    two.giver.side.unseen.store(false, Ordering::SeqCst);
    let list = ask::<HandoversList>(area.as_ref(), &me, json!({}))
        .await
        .unwrap();
    assert_eq!(list["items"][0]["stage"], "asked");
}

#[tokio::test]
async fn chats_that_are_over_are_listed_last() {
    let two = Two::new().await;
    let theirs = two.accepted().await;
    let mut over = two.receiver.record(&theirs).unwrap();
    let ChatRuns::Received(received) = &mut over.runs else {
        panic!("the chat was received");
    };
    received.seat = Seat::Shut;
    over.chat = "0".into();
    ChatRecords::save(two.receiver.records.as_ref(), &over).unwrap();
    let area = HandoversArea::new(two.receiver.handovers.clone());
    let list = ask::<HandoversList>(area.as_ref(), &signed_in("owner"), json!({})).await;
    let list = list.unwrap();
    let stages = [&list["items"][0]["stage"], &list["items"][1]["stage"]];
    assert_eq!(stages, ["here", "over"]);
}

#[tokio::test]
async fn an_invitation_is_listed_accepted_and_given_back_by_calls() {
    let two = Two::new().await;
    two.offered().await;
    let area = HandoversArea::new(two.receiver.handovers.clone());
    let me = signed_in("owner");
    let asks = ask::<HandoversListAsks>(area.as_ref(), &me, json!({}))
        .await
        .unwrap();
    assert_eq!(asks["complete"], true);
    two.post.has_more.store(true, Ordering::SeqCst);
    let some = ask::<HandoversListAsks>(area.as_ref(), &me, json!({}))
        .await
        .unwrap();
    assert_eq!(some["items"], asks["items"]);
    assert_eq!(some["complete"], false);
    two.post.has_more.store(false, Ordering::SeqCst);
    let one = &asks["items"][0];
    assert_eq!(
        (&one["username"], &one["title"]),
        (&json!("saurav"), &json!(TITLE))
    );
    let accept = json!({
        "requestId": "ask",
        "invitationId": one["invitationId"],
        "projectId": null,
    });
    let taken = ask::<HandoversAccept>(area.as_ref(), &me, accept)
        .await
        .unwrap();
    assert_eq!(taken["handover"]["stage"], "here");
    let asks = ask::<HandoversListAsks>(area.as_ref(), &me, json!({})).await;
    assert_eq!(
        asks,
        Ok(json!({ "items": [], "complete": true, "trouble": null }))
    );
    let late = json!({ "requestId": "ask", "invitationId": one["invitationId"] });
    let late = ask::<HandoversDecline>(area.as_ref(), &me, late)
        .await
        .unwrap();
    assert_eq!(late["stays"], "this chat was accepted already");
    let end = json!({
        "requestId": "ask",
        "sessionId": taken["handover"]["sessionId"],
        "wish": "hand_back",
    });
    let ended = ask::<HandoversEnd>(area.as_ref(), &me, end).await.unwrap();
    assert_eq!(ended["handover"]["stage"], "returning");

    *two.receiver.desk.me.lock().unwrap() = None;
    let asks = ask::<HandoversListAsks>(area.as_ref(), &me, json!({}))
        .await
        .unwrap();
    assert_eq!(asks["items"], json!([]));
    assert!(asks["trouble"].is_string());
}

async fn in_time(what: &str, is_so: impl Fn() -> bool) {
    for _ in 0..500 {
        if is_so() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("not in time: {what}");
}

fn is_theirs(computer: &Computer) -> bool {
    matches!(computer.record(THREAD).unwrap().runs, ChatRuns::HandedTo(handed) if handed.is_theirs)
}

#[tokio::test]
async fn spec_handover_021_a_change_shows_as_soon_as_the_service_says_look() {
    let two = Two::new().await;
    let handovers = &two.giver.handovers;
    let area = HandoversArea::new(handovers.clone());
    let window = StandInConnection::with_room_for(64, &ConnectionIds::default());
    let _open = area.opened(window.opened("owner", "org"));
    let me = owner_on(&window, person("owner", "org"));
    ask::<HandoversList>(area.as_ref(), &me, json!({}))
        .await
        .unwrap();
    let looking = tokio::spawn(handovers.clone().keep_looking());

    two.accepted().await;
    let told = || std::iter::from_fn(|| window.write()).collect::<Vec<_>>();
    in_time("the hand-off is told", || !told().is_empty()).await;
    assert!(!is_theirs(&two.giver));
    handovers.may_have_changed();
    in_time("it is theirs", || is_theirs(&two.giver)).await;
    in_time("the acceptance is told", || {
        told()
            .iter()
            .any(|event| event.name == "handovers.listChanged")
    })
    .await;
    looking.abort();
}

#[tokio::test]
async fn spec_handover_021_a_change_during_a_look_is_not_missed() {
    let two = Two::new().await;
    let invitation = two.offered().await.between.invitation;
    let (reached, release) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    *two.giver.desk.late.lock().unwrap() = Some((reached.clone(), release.clone()));
    let handovers = &two.giver.handovers;
    let looking = tokio::spawn(handovers.clone().keep_looking());
    reached.notified().await;

    let taken = two
        .receiver
        .handovers
        .accept(&invitation, None, &OWNER)
        .await;
    taken.unwrap();
    handovers.may_have_changed();
    tokio::time::sleep(Duration::from_millis(50)).await;
    release.notify_one();
    in_time("it is theirs", || is_theirs(&two.giver)).await;
    looking.abort();
}
