use std::collections::BTreeMap;
use std::sync::Arc;

use nessa_builders::application::{Caller, Handed, Locked, PageKeys as _};
use nessa_builders::domain::{BuildersProblem, PagesProblem};
use nessa_cloud_contract::{
    KeyRef, Mode, PageKind, PageOptions, PageReach, PageRecord as Page, PageStanding,
};
use nessa_publish::application::private_version;
use nessa_publish_core::content::File;
use nessa_shared_docs::application::{KeyKeeper, KeyProblem, PageKeys as _};
use nessa_shared_docs::domain::key_for_room;
use nessa_shared_docs::stand_ins::{StandInEntropy, StandInKeys, StandInLive, StandInPeople};

use super::BuilderKeys;

const PAGE: &str = "page_1";

struct World {
    live: StandInLive,
    keys: StandInKeys,
    people: Arc<StandInPeople>,
    keeper: Arc<KeyKeeper>,
    builders: BuilderKeys,
    room: String,
}

fn world(mode: Mode) -> World {
    let live = StandInLive::new("ana");
    let room = live.publish(PAGE, mode);
    let keys = StandInKeys::default();
    keys.owned_by("ana");
    let people = Arc::new(StandInPeople::default());
    people.set(Some(&["zoe"]), 0);
    let keeper = Arc::new(KeyKeeper::new(
        Arc::new(live.clone()),
        Arc::new(keys.clone()),
        people.clone(),
    ));
    World {
        builders: BuilderKeys::new(keeper.clone()),
        live,
        keys,
        people,
        keeper,
        room,
    }
}

fn caller() -> Caller {
    Caller {
        organization_id: "org".into(),
        principal_id: "ana".into(),
        credential_id: "desktop".into(),
    }
}

async fn hand_out(world: &World) -> String {
    let key = key_for_room(&world.room);
    world.keys.key_for(&key).await.unwrap();
    let turn = world.keeper.turn(PAGE).await;
    world.keeper.follow(&turn, &BTreeMap::new()).await.unwrap();
    key
}

#[tokio::test]
async fn spec_shareddoc_016_who_has_the_key() {
    let world = world(Mode::Private);
    assert_eq!(world.builders.handed(PAGE).await, Handed::NotKnown);
    hand_out(&world).await;
    let zoe = BTreeMap::from([("zoe".to_owned(), "code of zoe".to_owned())]);
    assert_eq!(world.builders.handed(PAGE).await, Handed::To(zoe));
    world.keys.fail_next(KeyProblem::Later);
    assert_eq!(world.builders.handed(PAGE).await, Handed::NotKnown);
    world.keys.fail_for("zoe", KeyProblem::PersonChanged);
    assert_eq!(world.builders.handed(PAGE).await, Handed::NotKnown);
    let public = self::world(Mode::Public);
    assert_eq!(public.builders.handed(PAGE).await, Handed::NoKeyNeeded);
}

#[tokio::test]
async fn spec_shareddoc_016_a_removal_takes_the_key_back_in_its_turn() {
    let world = world(Mode::Private);
    let key = hand_out(&world).await;
    let turn = world.builders.turn(PAGE).await;
    let follow = async {
        let turn = world.keeper.turn(PAGE).await;
        world.keeper.follow(&turn, &BTreeMap::new()).await.unwrap();
    };
    let remove = async {
        tokio::task::yield_now().await;
        world.people.set(Some(&[]), 0);
        world.keys.fail_next(KeyProblem::Refused);
        let refused = turn.take_back(&caller(), "zoe").await;
        assert_eq!(refused, Err("key_refused"));
        assert_eq!(world.keys.held_by(&key), ["zoe"]);
        assert_eq!(turn.take_back(&caller(), "zoe").await, Ok(()));
        assert!(world.keys.held_by(&key).is_empty());
        drop(turn);
    };
    tokio::join!(follow, remove);
    assert!(world.keys.held_by(&key).is_empty());
    let by = world.keys.stopped().remove(0).0;
    assert!(format!("{by:?}").contains("ana"));
}

fn page(world: &World) -> Page {
    Page {
        page: PAGE.into(),
        kind: PageKind::Doc,
        address: "plan".into(),
        url: "https://plan.nessa.page".into(),
        reach: PageReach::Private,
        locked: true,
        options: PageOptions {
            copies: false,
            searchable: false,
        },
        listing: None,
        room: world.room.clone(),
        standing: PageStanding::Unpublished,
        draft: None,
        stopped_by_nessa: false,
        revision: 1,
        created_at_ms: 1,
    }
}

#[tokio::test]
async fn spec_shareddoc_016_opens_what_publishing_locked() {
    let world = world(Mode::Private);
    let key = hand_out(&world).await;
    let key = KeyRef { key, version: 1 };
    let secret = world.keys.open(&key).await.unwrap().secret;
    let files = [File {
        path: "index.md".into(),
        media_type: "text/markdown".into(),
        bytes: b"# Plan".to_vec(),
    }];
    let entropy = StandInEntropy::default();
    let version = private_version(&entropy, PAGE, &key, &secret, &files).unwrap();
    let page = page(&world);
    let mut opened = Vec::new();
    for locked in version.bytes.values() {
        for what in [Locked::Index, Locked::File { path: "index.md" }] {
            let open = world.builders.open(&page, &key, what, locked.clone());
            match open.await {
                Ok(plain) => opened.push((format!("{what:?}"), plain)),
                Err(problem) => {
                    assert_eq!(problem, BuildersProblem::Pages(PagesProblem::Malformed));
                }
            }
        }
    }
    opened.sort();
    assert_eq!(opened.len(), 2);
    assert!(opened[0].0.starts_with("File") && opened[0].1 == b"# Plan");

    let locked = version.bytes.values().next().unwrap();
    world.keys.owned_by("max");
    let others = world
        .builders
        .open(&page, &key, Locked::Index, locked.clone());
    assert_eq!(others.await, Err(BuildersProblem::KeyMissing));
    world.keys.owned_by("ana");
    world.people.set(None, 0);
    let unknown = world
        .builders
        .open(&page, &key, Locked::Index, locked.clone());
    let later = BuildersProblem::Pages(PagesProblem::Unavailable);
    assert_eq!(unknown.await, Err(later));
    drop(world.live);
}
