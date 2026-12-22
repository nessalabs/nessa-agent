use crate::source_request::{next_step, HeldRequest, RequestStep, SourceAsk};

fn any_ask() -> SourceAsk<u8> {
    SourceAsk {
        source: kani::any(),
        blocked: kani::any(),
    }
}

#[kani::proof]
fn proof_plugin_006_a_request_already_held_never_changes_the_rule() {
    let held = kani::any::<bool>().then(|| HeldRequest {
        ask: any_ask(),
        finished: kani::any(),
    });
    let ask = any_ask();
    let blocked_now: bool = kani::any();
    let step = next_step(held.as_ref(), &ask, blocked_now);
    kani::cover!(step == RequestStep::Apply);
    kani::cover!(step == RequestStep::Resume);
    kani::cover!(step == RequestStep::Answer);
    kani::cover!(step == RequestStep::Replaced);
    kani::cover!(step == RequestStep::Reused);
    assert_eq!(step.changes_the_rule(), held.is_none());
    if step == RequestStep::Resume {
        assert_eq!(ask.blocked, blocked_now);
    }
    if let Some(held) = held {
        assert_eq!(step == RequestStep::Reused, held.ask != ask);
        if held.ask == ask {
            assert_eq!(step == RequestStep::Answer, held.finished);
        }
    }
}
