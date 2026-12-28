use std::future::{poll_fn, Future};
use std::pin::pin;
use std::task::Poll;

pub struct Halfway<Value> {
    pub answer: Value,
    pub signed_out: SignedOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignedOut {
    BeforeTheAnswer,
    DuringTheAnswer,
    NotReached,
}

pub async fn signs_out_at<Value>(
    step: usize,
    work: impl Future<Output = Value>,
    signs_out: impl Future<Output = ()>,
) -> Halfway<Value> {
    let (mut work, mut signs_out) = (pin!(work), pin!(signs_out));
    let mut steps = 0;
    let mut is_out = false;
    let mut answered = None;
    poll_fn(|context| {
        if answered.is_none() {
            match work.as_mut().poll(context) {
                Poll::Ready(answer) => answered = Some((answer, is_out)),
                Poll::Pending => steps += 1,
            }
        }
        let is_leaving = steps > step;
        if is_leaving && !is_out && signs_out.as_mut().poll(context).is_ready() {
            is_out = true;
            context.waker().wake_by_ref();
        }
        match answered.take() {
            Some((answer, was_out)) if is_out || !is_leaving => Poll::Ready(Halfway {
                answer,
                signed_out: match (is_leaving, was_out) {
                    (false, _) => SignedOut::NotReached,
                    (true, true) => SignedOut::BeforeTheAnswer,
                    (true, false) => SignedOut::DuringTheAnswer,
                },
            }),
            kept => {
                answered = kept;
                Poll::Pending
            }
        }
    })
    .await
}
