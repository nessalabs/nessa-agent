use crate::life::{End, Life, Standing};

fn any_end() -> End {
    match kani::any::<u8>() % 3 {
        0 => End::Done,
        1 => End::Failed,
        _ => End::Stopped,
    }
}

fn any_life() -> Life {
    let standing = match kani::any::<u8>() % 3 {
        0 => Standing::Open,
        1 => Standing::Stopping,
        _ => Standing::Ended(any_end()),
    };
    let life = Life::kept(standing, kani::any());
    kani::assume(life.is_some());
    life.unwrap()
}

#[kani::proof]
fn proof_workflow_002_only_the_engine_s_end_ends_a_run_and_it_is_kept() {
    let life = any_life();
    let end = any_end();
    let ended = life.end(end);
    kani::cover!(ended.is_ok());
    kani::cover!(ended.is_err());
    assert_eq!(ended.is_ok(), life.is_looked_after());
    if let Ok(ended) = ended {
        assert!(ended.standing() == Standing::Ended(end) && ended.tries() == life.tries());
        assert!(!ended.is_looked_after() && ended.end(any_end()).is_err());
    }
}

#[kani::proof]
fn proof_workflow_002_a_stop_never_ends_a_run_and_never_opens_one() {
    let life = any_life();
    let stopped = life.stop();
    kani::cover!(stopped.is_ok());
    kani::cover!(stopped.is_err());
    assert_eq!(stopped.is_ok(), life.is_looked_after());
    if let Ok(stopped) = stopped {
        assert!(stopped.standing() == Standing::Stopping && stopped.tries() == life.tries());
        assert!(stopped.stop() == Ok(stopped));
    }
}

#[kani::proof]
fn proof_workflow_002_only_a_failed_run_opens_again_and_as_a_new_try() {
    let life = any_life();
    let again = life.try_again();
    kani::cover!(again.is_ok());
    kani::cover!(again.is_err());
    let failed = life.standing() == Standing::Ended(End::Failed);
    assert_eq!(again.is_ok(), failed && life.tries() < u32::MAX);
    if let Ok(again) = again {
        assert!(again.standing() == Standing::Open && again.tries() == life.tries() + 1);
    }
}
