use crate::app_moving::examples;
use crate::world::{Dice, World, PAGE};
use async_trait::async_trait;
use nessa_cloud_contract::{
    ChangePart, LiveContent, LiveHost, LiveMessage, LiveMessageRequest, LivePage, Mode, PageRole,
};
use nessa_shared_docs::application::{
    digest_of, read, written, AppChange, AppMoving, Carried, Follower, LiveService, MovingProblem,
    RoomLine, SettleProblem, SharedApp, SharedDocPorts, SharedDocs,
};
use nessa_shared_docs::domain::Rest;
use nessa_shared_docs::infrastructure::{MovingLimits, ProcessAppMoving};
use nessa_shared_docs::stand_ins::{Fault, LeavesOut, StandInLive, StandInPages};
use nessa_timer::clock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

static MADE: AtomicU64 = AtomicU64::new(1);

fn moving() -> ProcessAppMoving {
    ProcessAppMoving::new(
        env!("CARGO_BIN_EXE_nessa-move-app-content").into(),
        MovingLimits::default(),
    )
}

fn other(mode: Mode) -> Mode {
    match mode {
        Mode::Private => Mode::Public,
        Mode::Public => Mode::Private,
    }
}

struct Content {
    page: LivePage,
    saved: Option<Vec<u8>>,
    changes: Vec<AppChange>,
}

impl Content {
    async fn moved(self, keeps_comments: bool) -> Result<Vec<u8>, MovingProblem> {
        moving()
            .moved(self.saved, self.changes, keeps_comments)
            .await
    }
}

struct Tab<'a> {
    world: &'a World,
    page: LivePage,
    line: RoomLine,
    me: String,
    host: Option<LiveHost>,
}

fn new_request() -> String {
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    format!("request_{made:032x}")
}

async fn content(world: &World) -> Content {
    let page = world.live.page(PAGE).await.unwrap();
    let mut line = world.live.connect(&page.room).await.unwrap();
    line.send.send(join()).await.unwrap();
    let room = page.room.clone();
    let mut content = Content {
        page,
        saved: None,
        changes: Vec::new(),
    };
    let (mut at, mut end) = (0, u64::MAX);
    while at < end {
        match line.receive.recv().await.unwrap() {
            LiveMessage::Joined {
                saved, after, head, ..
            } => {
                (at, end) = (after, head);
                if let Some(saved) = saved {
                    let stored = world.live.read(&room, &saved.content).await;
                    content.saved = Some(stored.unwrap());
                }
            }
            LiveMessage::Change {
                order,
                at_ms,
                by,
                agent,
                part,
                content: sent,
                ..
            } => {
                at = order;
                content.changes.push(AppChange {
                    part,
                    by,
                    agent,
                    at_ms,
                    plain: read(&sent).unwrap(),
                });
            }
            _ => {}
        }
    }
    content
}

fn join() -> LiveMessageRequest {
    LiveMessageRequest::Join {
        held: None,
        release: None,
        guest_name: None,
        agent: None,
    }
}

impl<'a> Tab<'a> {
    async fn of(world: &'a World, account: &str) -> Self {
        world.live.invite(PAGE, account, PageRole::Edit);
        let service = world.live.as_account(account);
        let page = service.page(PAGE).await.unwrap();
        let line = service.connect(&page.room).await.unwrap();
        line.send.send(join()).await.unwrap();
        let mut tab = Self {
            world,
            page,
            line,
            me: String::new(),
            host: None,
        };
        while tab.me.is_empty() {
            if let LiveMessage::Joined { you, host, .. } = tab.line.receive.recv().await.unwrap() {
                (tab.me, tab.host) = (you, host);
            }
        }
        tab
    }

    async fn sends(&mut self, changes: &[(ChangePart, Vec<u8>)]) {
        for (part, plain) in changes {
            self.sends_raw(new_request(), *part, written(plain)).await;
        }
    }

    async fn sends_raw(&mut self, request_id: String, part: ChangePart, content: LiveContent) {
        let change = LiveMessageRequest::Change {
            request_id,
            part,
            content,
            as_host: None,
        };
        self.line.send.send(change).await.unwrap();
        while !matches!(
            self.line.receive.recv().await.unwrap(),
            LiveMessage::Placed { .. }
        ) {}
    }

    async fn saves(&mut self, copy: &[u8]) {
        let room = &self.page.room;
        let through = self.world.live.head(room);
        let content = self
            .world
            .live
            .upload(room, &digest_of(copy), copy.to_vec())
            .await;
        let save = LiveMessageRequest::Save {
            request_id: new_request(),
            as_host: self.host.as_ref().unwrap().term,
            through,
            content: content.unwrap(),
        };
        self.line.send.send(save).await.unwrap();
        while self.world.live.saved_through(room) != Some(through) {
            clock::sleep(Duration::from_millis(1)).await;
        }
    }
}

fn app(world: &World) -> SharedApp {
    SharedApp {
        page: PAGE.into(),
        mode: world.shared.mode,
    }
}

async fn settle(world: &World) -> Result<(), SettleProblem> {
    world.carrying.settle(app(world)).await
}

async fn used(mode: Mode) -> World {
    let world = World::new(mode, "not used");
    settle(&world).await.unwrap();
    let mut tab = Tab::of(&world, "zoe").await;
    let changes = examples()[1].changes();
    let (before, after) = changes.split_at(3);
    tab.sends(before).await;
    let copy = content(&world).await.moved(true).await.unwrap();
    tab.saves(&copy).await;
    tab.sends(after).await;
    world
}

async fn has(world: &World, wanted: &Vec<u8>) {
    let now = content(world).await;
    assert_eq!(now.page.waits_for_content, Some(false));
    assert_eq!(now.saved.as_ref(), Some(wanted));
    assert!(now.changes.is_empty());
    assert_eq!(now.page.mode, world.shared.mode);
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_both_ways() {
    for mode in [Mode::Public, Mode::Private] {
        let mut world = used(mode).await;
        let wanted = content(&world).await.moved(mode == Mode::Public).await;
        world.switch(other(mode));
        assert_eq!(settle(&world).await, Ok(()));
        has(&world, &wanted.unwrap()).await;
        clock::sleep(Duration::from_secs(1)).await;
        assert_eq!(world.status(), Carried::InStep);
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_stopped_at_every_step() {
    for mode in [Mode::Public, Mode::Private] {
        for fault in [Fault::Offline, Fault::AnswerLost] {
            for at in 0..9 {
                let mut world = used(mode).await;
                let wanted = content(&world).await.moved(mode == Mode::Public).await;
                world.switch(other(mode));
                for _ in 0..at {
                    world.live.fail_next(Fault::Passes);
                }
                world.live.fail_next(fault.clone());
                let first = settle(&world).await;
                assert!(matches!(first, Ok(()) | Err(SettleProblem::Later)));
                world.stop().await;
                world.live.clear_faults();
                assert_eq!(settle(&world).await, Ok(()), "step {at}");
                has(&world, wanted.as_ref().unwrap()).await;
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_switched_twice() {
    for mode in [Mode::Public, Mode::Private] {
        for settled_between in [false, true] {
            let mut world = used(mode).await;
            let mut wanted = content(&world).await.moved(true).await.unwrap();
            world.switch(other(mode));
            if settled_between {
                assert_eq!(settle(&world).await, Ok(()));
                let half_way = content(&world).await;
                wanted = half_way.moved(mode == Mode::Private).await.unwrap();
            }
            world.switch(mode);
            assert_eq!(settle(&world).await, Ok(()));
            has(&world, &wanted).await;
        }
    }
}

struct FailsOnce(AtomicU64);

#[async_trait]
impl AppMoving for FailsOnce {
    fn most_given_bytes(&self) -> usize {
        usize::MAX
    }

    async fn moved(
        &self,
        saved: Option<Vec<u8>>,
        changes: Vec<AppChange>,
        keeps_comments: bool,
    ) -> Result<Vec<u8>, MovingProblem> {
        if self.0.fetch_add(1, Ordering::Relaxed) == 0 {
            return Err(MovingProblem::NotMoved);
        }
        moving().moved(saved, changes, keeps_comments).await
    }
}

fn over(world: &World, moving: Arc<dyn AppMoving>) -> Arc<SharedDocs> {
    signed_in_as(world, world.live.clone(), moving)
}

fn signed_in_as(world: &World, live: StandInLive, moving: Arc<dyn AppMoving>) -> Arc<SharedDocs> {
    Arc::new(SharedDocs::new(SharedDocPorts {
        live: Arc::new(live),
        docs: world.docs.clone(),
        names: crate::world::names(),
        moving,
        entropy: world.entropy.clone(),
    }))
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_a_move_that_fails_changes_nothing() {
    let mut world = used(Mode::Public).await;
    let wanted = content(&world).await.moved(true).await.unwrap();
    world.switch(Mode::Private);
    let carrying = over(&world, Arc::new(FailsOnce(AtomicU64::new(0))));
    let stopped = Err(SettleProblem::Stopped(Rest::NotMoved));
    assert_eq!(carrying.settle(app(&world)).await, stopped);
    let page = world.live.page(PAGE).await.unwrap();
    assert_eq!(page.waits_for_content, Some(true));
    assert!(world.live.stored_in(&world.room).is_empty());
    clock::sleep(Duration::from_secs(4_000)).await;
    has(&world, &wanted).await;
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_more_history_than_the_gateway_holds() {
    let mut world = used(Mode::Public).await;
    let old = content(&world).await;
    let saved = old.saved.as_ref().unwrap().len();
    let changes = old.changes.iter().map(|change| change.plain.len() + 512);
    let whole = saved + changes.sum::<usize>();
    let wanted = old.moved(true).await.unwrap();
    world.switch(Mode::Private);
    let holding = |given_bytes| {
        let program = env!("CARGO_BIN_EXE_nessa-move-app-content").into();
        let limits = MovingLimits {
            given_bytes,
            ..MovingLimits::default()
        };
        over(&world, Arc::new(ProcessAppMoving::new(program, limits)))
    };
    let stopped = Err(SettleProblem::Stopped(Rest::NotMoved));
    for too_few in [saved - 1, whole - 1] {
        assert_eq!(holding(too_few).settle(app(&world)).await, stopped);
        let page = world.live.page(PAGE).await.unwrap();
        assert_eq!(page.waits_for_content, Some(true));
    }
    assert_eq!(holding(whole).settle(app(&world)).await, Ok(()));
    has(&world, &wanted).await;
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_a_saved_copy_nobody_can_read() {
    let mut world = used(Mode::Public).await;
    Tab::of(&world, "max").await;
    let mut tab = Tab::of(&world, "zoe").await;
    tab.saves(b"damaged").await;
    world.switch(Mode::Private);
    let stopped = Err(SettleProblem::Stopped(Rest::NotMoved));
    assert_eq!(settle(&world).await, stopped);
    let page = world.live.page(PAGE).await.unwrap();
    assert_eq!(page.waits_for_content, Some(true));
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_an_app_nobody_saved_was_put_back() {
    let mut world = World::new(Mode::Public, "not used");
    settle(&world).await.unwrap();
    let mut tab = Tab::of(&world, "zoe").await;
    tab.sends(&examples()[1].changes()).await;
    let wanted = content(&world).await.moved(true).await.unwrap();
    assert_eq!(world.live.saved_through(&world.room), None);
    world.live.put_back_unsaved(&world.room);
    world.switch(Mode::Private);
    assert_eq!(settle(&world).await, Ok(()));
    has(&world, &wanted).await;
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_the_service_leaves_out_a_change() {
    for how in [LeavesOut::AndSaysSo, LeavesOut::Silently] {
        let mut world = used(Mode::Public).await;
        let wanted = content(&world).await.moved(true).await.unwrap();
        let old = world.room.clone();
        world.live.leave_out_a_change(&old, Some(how));
        world.switch(Mode::Private);
        assert_eq!(settle(&world).await, Err(SettleProblem::Later));
        assert!(world.live.stored_in(&world.room).is_empty());
        world.live.leave_out_a_change(&old, None);
        clock::sleep(Duration::from_secs(60)).await;
        has(&world, &wanted).await;
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_the_service_swaps_the_saved_copy() {
    let mut world = used(Mode::Public).await;
    let others = content(&world).await.moved(true).await.unwrap();
    world.live.answer_with_other_bytes(&world.room, &others);
    world.switch(Mode::Private);
    assert_eq!(settle(&world).await, Err(SettleProblem::Later));
    assert!(world.live.stored_in(&world.room).is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_only_its_owner_moves_an_app() {
    let mut world = used(Mode::Public).await;
    world.switch(Mode::Private);
    let live = world.live.as_account("zoe");
    let limits = MovingLimits::default();
    let carrying = signed_in_as(&world, live, Arc::new(crate::app_moving::moving(limits)));
    let stopped = Err(SettleProblem::Stopped(Rest::NotAllowed));
    assert_eq!(carrying.settle(app(&world)).await, stopped);
    assert!(world.live.stored_in(&world.room).is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_changes_that_cannot_be_read_are_left_out() {
    let mut world = used(Mode::Private).await;
    let wanted = content(&world).await.moved(false).await.unwrap();
    let mut tab = Tab::of(&world, "zoe").await;
    let damaged = LiveContent {
        data: "not text".into(),
    };
    tab.sends_raw(new_request(), ChangePart::Content, damaged)
        .await;
    world.switch(Mode::Public);
    assert_eq!(settle(&world).await, Ok(()));
    has(&world, &wanted).await;
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_service_says_public_when_the_owner_did_not() {
    let world = used(Mode::Private).await;
    let room = world.live.change_mode(PAGE, Mode::Public);
    let stopped = Err(SettleProblem::Stopped(Rest::NotAllowed));
    assert_eq!(settle(&world).await, stopped);
    assert!(world.live.stored_in(&room).is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_follows_the_record() {
    let mut world = used(Mode::Public).await;
    let wanted = content(&world).await.moved(true).await.unwrap();
    let pages = Arc::new(StandInPages::default());
    let follower = Follower::new(pages.clone(), world.carrying.clone());
    let running = tokio::spawn(async move { follower.run().await });
    world.switch(Mode::Private);
    pages.set(Some(vec![app(&world).into()]));
    clock::sleep(Duration::from_secs(60)).await;
    has(&world, &wanted).await;
    running.abort();
}

async fn random_edits(world: &World, dice: &mut Dice) {
    let all = examples();
    let changes = all[1 + dice.roll(all.len() - 1)].changes();
    let mut tab = Tab::of(world, ["zoe", "yan"][dice.roll(2)]).await;
    tab.sends(&changes[..dice.roll(changes.len() + 1)]).await;
    let is_host = tab
        .host
        .as_ref()
        .is_some_and(|host| host.connection == tab.me);
    if is_host && dice.roll(3) == 0 {
        if let Ok(copy) = content(world).await.moved(true).await {
            tab.saves(&copy).await;
        }
    }
}

async fn random_stops(world: &mut World, dice: &mut Dice) {
    for _ in 0..dice.roll(4) {
        for _ in 0..dice.roll(9) {
            world.live.fail_next(Fault::Passes);
        }
        world.live.fail_next(match dice.roll(2) {
            0 => Fault::Offline,
            _ => Fault::AnswerLost,
        });
        let _interrupted = settle(world).await;
        world.stop().await;
        if dice.roll(2) == 0 {
            world.live.clear_faults();
        }
    }
    world.live.clear_faults();
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_014_random_switches() {
    for seed in 1..=25 {
        let mut dice = Dice(seed);
        let mut world = used([Mode::Public, Mode::Private][dice.roll(2)]).await;
        for _ in 0..4 {
            if dice.roll(3) > 0 {
                random_edits(&world, &mut dice).await;
            }
            let from = world.shared.mode;
            let moved = content(&world).await.moved(from == Mode::Public).await;
            world.switch(other(from));
            random_stops(&mut world, &mut dice).await;
            assert_eq!(settle(&world).await, Ok(()), "seed {seed}");
            let there = content(&world).await.saved;
            assert_eq!(there, Some(moved.unwrap()), "seed {seed} from {from:?}");
        }
    }
}
