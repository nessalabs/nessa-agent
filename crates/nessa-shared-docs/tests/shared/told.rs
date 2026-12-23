use crate::world::World;
use nessa_cloud_contract::Mode;
use nessa_shared_docs::application::{Carried, KeyProblem, SettleProblem};
use nessa_shared_docs::domain::Rest;
use nessa_telemetry::testing::{told_lines_in, Told};
use nessa_timer::clock;
use std::time::Duration;

const TOLD: &str = "page_told";

async fn becomes(world: &World, wanted: Carried) {
    let mut status = world.carrying.status(TOLD).unwrap();
    status.wait_for(|now| *now == wanted).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn spec_devrun_010_a_shared_page_tells_what_became_of_it() {
    let told = Told::of_process();
    let mut world = World::new(Mode::Public, "a plan");
    world.live.publish(TOLD, Mode::Public);
    world.shared.page = TOLD.into();
    world.carrying.follow(world.shared.clone(), 0);
    becomes(&world, Carried::InStep).await;

    world.live.change_mode(TOLD, Mode::Private);
    world.shared.mode = Mode::Private;
    let request = told.begin();
    request
        .carry(async { assert_eq!(world.settle().await, Ok(())) })
        .await;
    becomes(&world, Carried::InStep).await;

    world.live.change_mode(TOLD, Mode::Public);
    let not_allowed = Carried::Resting(Rest::NotAllowed);
    becomes(&world, not_allowed).await;
    world.carrying.look_again(None);
    clock::sleep(Duration::from_secs(5)).await;
    assert_eq!(*world.carrying.status(TOLD).unwrap().borrow(), not_allowed);

    assert_eq!(
        told.in_run(&request),
        [
            "shared_page.key_set page=page_told",
            "shared_page.content_set page=page_told"
        ]
    );
    let told = told.works(TOLD);
    let by_itself = told.iter().filter(|(by, _)| *by == "shared_page");
    let lines: Vec<_> = by_itself.map(|(_, line)| line.as_str()).collect();
    assert_eq!(
        lines,
        [
            "shared_page.in_step page=page_told",
            "shared_page.in_step page=page_told",
            "shared_page.connection_ended page=page_told",
            "shared_page.not_carried cause=not_allowed page=page_told",
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn spec_devrun_010_content_that_was_not_moved_is_not_told() {
    let told = told_lines_in(async {
        let mut world = World::shared(Mode::Public, "a plan").await;
        world.switch(Mode::Private);
        world.keys.fail_next(KeyProblem::Later);
        assert_eq!(world.settle().await, Err(SettleProblem::Later));
    })
    .await;
    assert_eq!(told, [""; 0]);
}
