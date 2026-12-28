use crate::world::{lock_of, World, PAGE};
use nessa_cloud_contract::Mode;
use nessa_shared_docs::application::{Carried, LiveService};
use nessa_shared_docs::domain::Rest;
use nessa_shared_docs::stand_ins::Fault;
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
    world.shared.lock = lock_of(Mode::Private);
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
            "shared_page.content_set page=page_told",
            "shared_page.ready page=page_told"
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
async fn spec_devrun_010_a_key_or_content_is_told_only_once_the_cloud_has_it() {
    for at in 0..10 {
        let told = told_lines_in(async {
            let mut world = World::shared(Mode::Public, "a plan").await;
            world.switch(Mode::Private);
            (0..at).for_each(|_| world.live.fail_next(Fault::Passes));
            world.live.fail_next(Fault::Offline);
            let settled = world.settle().await;
            world.live.clear_faults();
            let page = world.live.page(PAGE).await.unwrap();
            let run = nessa_telemetry::Run::here();
            let fact = nessa_telemetry::Fact::new("test.cloud_has")
                .number("key", u64::from(page.key.is_some()))
                .number("content", u64::from(page.waits_for_content != Some(true)))
                .number("ready", u64::from(settled.is_ok()));
            run.raise(fact);
        })
        .await;
        let has = |name: &str| u64::from(told.iter().any(|line| line.starts_with(name)));
        let is_told = format!(
            "test.cloud_has key={} content={} ready={}",
            has("shared_page.key_set"),
            has("shared_page.content_set"),
            has("shared_page.ready "),
        );
        assert_eq!(told.last(), Some(&is_told), "step {at}: {told:?}");
        let not_ready = has("shared_page.not_ready cause=try_again");
        assert_eq!(not_ready + has("shared_page.ready "), 1);
    }
}
