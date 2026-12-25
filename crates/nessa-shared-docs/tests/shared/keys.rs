use crate::local_cloud::support::caller;
use crate::world::{World, PAGE};
use nessa_account_key::application::Initiator;
use nessa_cloud_contract::Mode;
use nessa_shared_docs::application::{KeyKeeper, KeyProblem};
use nessa_shared_docs::domain::{is_link_key, key_for_link, key_for_room};
use nessa_shared_docs::stand_ins::{Fault, StandInPeople};
use std::collections::BTreeMap;
use std::sync::Arc;

struct Handing {
    world: World,
    people: Arc<StandInPeople>,
    keeper: KeyKeeper,
}

async fn handing(mode: Mode) -> Handing {
    let world = World::shared(mode, "one").await;
    let people = Arc::new(StandInPeople::default());
    let keeper = KeyKeeper::new(
        Arc::new(world.live.clone()),
        Arc::new(world.keys.clone()),
        people.clone(),
    );
    Handing {
        world,
        people,
        keeper,
    }
}

impl Handing {
    fn readers(&self) -> Vec<String> {
        self.world.keys.held_by(&key_for_room(&self.world.room))
    }

    async fn follow(&self) -> Result<Vec<String>, KeyProblem> {
        let turn = self.keeper.turn(PAGE).await;
        let followed = self.keeper.follow(&turn, &BTreeMap::new()).await?;
        Ok(followed.failed.into_keys().collect())
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_keys_follow_the_people() {
    let handing = handing(Mode::Private).await;
    handing.people.set(Some(&["zoe", "max"]), 1);
    assert_eq!(handing.follow().await, Ok(vec![]));
    assert_eq!(handing.readers(), ["max", "zoe"]);
    handing.people.set(Some(&["max"]), 0);
    assert_eq!(handing.follow().await, Ok(vec![]));
    assert_eq!(handing.readers(), ["max"]);
    let turn = handing.keeper.turn(PAGE).await;
    for _ in 0..2 {
        assert_eq!(
            handing.keeper.take_back(&turn, caller(), "max").await,
            Ok(())
        );
    }
    assert!(handing.readers().is_empty());
    let asked = (Initiator::Person(caller()), "max".to_owned());
    let by_itself = (Initiator::Upkeep, "zoe".to_owned());
    let stopped = handing.world.keys.stopped();
    assert_eq!(stopped, [by_itself, asked.clone(), asked]);
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_list_unknown() {
    let handing = handing(Mode::Private).await;
    handing.people.set(Some(&["zoe"]), 0);
    handing.follow().await.unwrap();
    handing.people.set(None, 0);
    assert_eq!(handing.follow().await, Err(KeyProblem::Later));
    handing.people.set(Some(&[]), 0);
    handing.world.live.fail_next(Fault::Offline);
    assert_eq!(handing.follow().await, Err(KeyProblem::Later));
    assert_eq!(handing.readers(), ["zoe"]);
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_one_failed_step_holds_nobody_else_back() {
    let handing = handing(Mode::Private).await;
    handing.people.set(Some(&["max", "zoe"]), 0);
    handing
        .world
        .keys
        .fail_for("max", KeyProblem::PersonChanged);
    assert_eq!(handing.follow().await, Ok(vec!["max".into()]));
    assert_eq!(handing.readers(), ["zoe"]);
    handing.world.keys.trust("max");
    assert_eq!(handing.follow().await, Ok(vec![]));
    assert_eq!(handing.readers(), ["max", "zoe"]);
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_public_page_needs_no_key() {
    let handing = handing(Mode::Public).await;
    handing.people.set(Some(&["zoe"]), 0);
    assert_eq!(handing.follow().await, Ok(vec![]));
    let turn = handing.keeper.turn(PAGE).await;
    assert_eq!(
        handing.keeper.take_back(&turn, caller(), "zoe").await,
        Ok(())
    );
    assert!(handing.world.keys.made().is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_a_removal_waits_for_the_step_before_it() {
    let handing = Arc::new(handing(Mode::Private).await);
    handing.people.set(Some(&["zoe"]), 0);
    let turn = handing.keeper.turn(PAGE).await;
    let later = {
        let handing = handing.clone();
        tokio::spawn(async move { handing.follow().await })
    };
    tokio::task::yield_now().await;
    handing.people.set(Some(&[]), 0);
    assert_eq!(
        handing.keeper.take_back(&turn, caller(), "zoe").await,
        Ok(())
    );
    drop(turn);
    assert_eq!(later.await.unwrap(), Ok(vec![]));
    assert!(handing.readers().is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_021_the_key_in_a_link_is_given_and_never_taken_back() {
    let mut handing = handing(Mode::Private).await;
    let key = handing.world.open_by_link().await.key;
    let held = |handing: &Handing| handing.world.keys.held_by(&key);
    handing.people.set(Some(&["zoe", "max"]), 0);
    assert_eq!(handing.follow().await, Ok(vec![]));
    assert_eq!(held(&handing), ["max", "zoe"]);
    handing.people.set(Some(&["max"]), 0);
    assert_eq!(handing.follow().await, Ok(vec![]));
    let turn = handing.keeper.turn(PAGE).await;
    let taken = handing.keeper.take_back(&turn, caller(), "zoe").await;
    assert_eq!(taken, Ok(()));
    assert_eq!(held(&handing), ["max", "zoe"]);
    assert!(handing.world.keys.stopped().is_empty());
}

#[test]
fn spec_shareddoc_021_a_links_key_is_known_by_its_name() {
    let key = key_for_link("page_a", 12);
    assert_eq!(key.len(), "key_".len() + 32);
    assert!(is_link_key("page_a", &key));
    assert!(!is_link_key("page_b", &key));
    assert!(!is_link_key("page_a", &key_for_room("page_a")));
    assert_ne!(key, key_for_link("page_a", 13));
    for broken in ["", "key_", "key_0000000c", "key_é000000", &key[1..]] {
        assert!(!is_link_key("page_a", broken));
    }
}
