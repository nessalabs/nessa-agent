use super::*;

#[tokio::test(start_paused = true)]
async fn a_paused_test_moves_the_clock_code_reads() {
    let started = now();
    let real = os::now();
    sleep(Duration::from_secs(3600)).await;
    assert_eq!(now() - started, Duration::from_secs(3600));
    assert!(real.elapsed() < Duration::from_secs(60));
    sleep_until(now() + Duration::from_secs(1)).await;
    assert_eq!(now() - started, Duration::from_secs(3601));
}

#[tokio::test(start_paused = true)]
async fn timeout_and_interval_move_with_a_paused_clock() {
    let started = now();
    let real = os::now();
    let expired = timeout(Duration::from_secs(600), std::future::pending::<()>()).await;
    assert_eq!(expired, Err(Elapsed(())));
    assert_eq!(now() - started, Duration::from_secs(600));
    let finished = timeout_at(now() + Duration::from_secs(5), async { 7 }).await;
    assert_eq!(finished, Ok(7));
    let mut ticks = interval(Duration::from_secs(60));
    ticks.tick().await;
    ticks.tick().await;
    assert_eq!(now() - started, Duration::from_secs(660));
    let mut later = interval_at(now() + Duration::from_secs(30), Duration::from_secs(30));
    later.tick().await;
    later.tick().await;
    assert_eq!(now() - started, Duration::from_secs(720));
    assert!(real.elapsed() < Duration::from_secs(60));
}

#[tokio::test(start_paused = true)]
async fn a_reset_sleep_ends_at_its_new_deadline() {
    let started = now();
    let waiting = sleep(Duration::from_secs(10));
    tokio::pin!(waiting);
    assert_eq!(waiting.deadline(), started + Duration::from_secs(10));
    waiting.as_mut().reset(started + Duration::from_secs(3));
    assert!(!waiting.is_elapsed());
    waiting.as_mut().await;
    assert!(waiting.is_elapsed());
    assert_eq!(now() - started, Duration::from_secs(3));
}

#[tokio::test(start_paused = true)]
async fn a_ready_future_wins_over_its_deadline() {
    let deadline = now();
    assert_eq!(timeout_at(deadline, async { 1 }).await, Ok(1));
    let bounded = timeout(Duration::from_secs(1), async { 2 });
    assert_eq!(bounded.into_inner().await, 2);
}

async fn ticks_after_a_stall(behavior: MissedTickBehavior) -> Vec<Duration> {
    let started = now();
    let mut ticks = interval(Duration::from_secs(10));
    ticks.set_missed_tick_behavior(behavior);
    assert_eq!(ticks.missed_tick_behavior(), behavior);
    ticks.tick().await;
    tokio::time::advance(Duration::from_secs(35)).await;
    let mut due = Vec::new();
    for _ in 0..3 {
        due.push(ticks.tick().await - started);
    }
    due
}

#[tokio::test(start_paused = true)]
async fn a_burst_interval_catches_up_missed_ticks() {
    assert_eq!(
        ticks_after_a_stall(MissedTickBehavior::Burst).await,
        [10, 20, 30].map(Duration::from_secs)
    );
}

#[tokio::test(start_paused = true)]
async fn skip_and_delay_intervals_follow_their_behavior() {
    assert_eq!(
        ticks_after_a_stall(MissedTickBehavior::Skip).await,
        [10, 40, 50].map(Duration::from_secs)
    );
    assert_eq!(
        ticks_after_a_stall(MissedTickBehavior::Delay).await,
        [10, 45, 55].map(Duration::from_secs)
    );
}

#[tokio::test(start_paused = true)]
async fn an_interval_reset_ticks_a_period_later() {
    let started = now();
    let mut ticks = interval(Duration::from_secs(10));
    assert_eq!(ticks.period(), Duration::from_secs(10));
    ticks.tick().await;
    tokio::time::advance(Duration::from_secs(4)).await;
    ticks.reset();
    assert_eq!(ticks.tick().await - started, Duration::from_secs(14));
    ticks.reset_after(Duration::from_secs(1));
    assert_eq!(ticks.tick().await - started, Duration::from_secs(15));
    ticks.reset_immediately();
    assert_eq!(ticks.tick().await - started, Duration::from_secs(15));
}

#[test]
#[should_panic(expected = "`period` must be non-zero.")]
fn an_interval_of_no_time_is_refused() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("runtime");
    runtime.block_on(async {
        interval(Duration::ZERO);
    });
}

#[tokio::test]
async fn a_timeout_ends_a_future_that_spends_its_whole_budget() {
    let spinning = async {
        loop {
            tokio::task::consume_budget().await;
        }
    };
    let bounded = tokio::time::timeout(
        Duration::from_secs(5),
        timeout(Duration::from_millis(50), spinning),
    );
    assert_eq!(
        bounded.await.expect("the clock's timeout never fired"),
        Err(Elapsed(()))
    );
}

#[tokio::test(start_paused = true)]
async fn a_huge_period_waits_far_instead_of_overflowing() {
    assert_eq!(timeout(Duration::MAX, async { 1 }).await, Ok(1));
    let far = sleep(Duration::MAX);
    assert!(far.deadline() > now() + Duration::from_secs(86_400 * 365));
}
