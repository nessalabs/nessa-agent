use std::{
    collections::VecDeque,
    future::Future,
    hash::{BuildHasher, RandomState},
    sync::{Mutex, PoisonError},
};

use futures_util::{
    future::{ready, BoxFuture, Shared},
    FutureExt,
};
use tokio::task::AbortHandle;

use super::SimulatorError;
use crate::domain::Spot;

const REMEMBERED: usize = 1_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    pub id: String,
    pub by: String,
}

type Touched = Result<Option<Spot>, SimulatorError>;
type Work = BoxFuture<'static, Touched>;
type Answer = Shared<Work>;

struct Asked {
    request: Request,
    fingerprint: u64,
    running: Option<AbortHandle>,
    answer: Answer,
}

impl Asked {
    fn has_ended(&self) -> bool {
        self.running.as_ref().is_none_or(AbortHandle::is_finished)
    }

    fn did_nothing(&self) -> bool {
        let answer = self.has_ended().then(|| self.answer.clone().now_or_never());
        matches!(answer, Some(Some(Err(error))) if !error.is_final())
    }
}

#[derive(Default)]
pub(super) struct Requests {
    hasher: RandomState,
    asked: Mutex<VecDeque<Asked>>,
}

impl Requests {
    pub(super) async fn once(
        &self,
        request: Request,
        asked: &str,
        work: impl Future<Output = Result<(), SimulatorError>> + Send + 'static,
    ) -> Result<(), SimulatorError> {
        let work = async { work.await.map(|()| None) };
        self.touch_once(request, asked, work).await.map(drop)
    }

    pub(super) async fn touch_once(
        &self,
        request: Request,
        asked: &str,
        work: impl Future<Output = Touched> + Send + 'static,
    ) -> Touched {
        self.answer(&request, self.hasher.hash_one(asked), work)?
            .await
    }

    fn answer(
        &self,
        request: &Request,
        fingerprint: u64,
        work: impl Future<Output = Touched> + Send + 'static,
    ) -> Result<Answer, SimulatorError> {
        let mut all = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|each| each.request != *request || !each.did_nothing());
        if let Some(first) = all.iter().find(|each| each.request == *request) {
            return if first.fingerprint == fingerprint {
                Ok(first.answer.clone())
            } else {
                Err(SimulatorError::RequestReused)
            };
        }
        let (running, work) = whole(work);
        let answer = work.shared();
        let mut excess = (all.len() + 1).saturating_sub(REMEMBERED);
        all.retain(|each| {
            let goes = excess > 0 && each.has_ended();
            excess -= usize::from(goes);
            !goes
        });
        all.push_back(Asked {
            request: request.clone(),
            fingerprint,
            running,
            answer: answer.clone(),
        });
        Ok(answer)
    }
}

fn whole(work: impl Future<Output = Touched> + Send + 'static) -> (Option<AbortHandle>, Work) {
    let mut work = work.boxed();
    if let Some(done) = (&mut work).now_or_never() {
        return (None, ready(done).boxed());
    }
    let running = tokio::spawn(work);
    let ends = running.abort_handle();
    let answer = async move {
        let ended = running.await;
        ended.unwrap_or_else(|error| Err(SimulatorError::perhaps(error.to_string())))
    };
    (Some(ends), answer.boxed())
}

#[cfg(test)]
mod tests {
    use tokio::sync::oneshot;

    use super::*;

    fn request(id: usize) -> Request {
        Request {
            id: id.to_string(),
            by: "person".to_owned(),
        }
    }

    async fn never() -> Result<(), SimulatorError> {
        panic!("it is done again")
    }

    #[tokio::test]
    async fn spec_sim_014_one_that_still_runs_is_never_forgotten() {
        let all = Requests::default();
        let (end, ended) = oneshot::channel();
        let first = all.once(request(0), "tap", async move {
            ended.await.unwrap();
            Ok(())
        });
        assert_eq!(first.now_or_never(), None);
        for id in 1..=REMEMBERED {
            all.once(request(id), "tap", async { Ok(()) })
                .await
                .unwrap();
        }
        let again = all.once(request(0), "tap", never());
        end.send(()).unwrap();
        assert_eq!(again.await, Ok(()));
        assert_eq!(all.asked.lock().unwrap().len(), REMEMBERED);
        assert_eq!(all.once(request(1), "tap", async { Ok(()) }).await, Ok(()));
    }

    #[tokio::test]
    async fn spec_sim_014_one_that_did_nothing_is_forgotten_though_nobody_waited_for_it() {
        let all = Requests::default();
        let refused = || async {
            tokio::task::yield_now().await;
            Err(SimulatorError::Stopped {
                perhaps_done: false,
            })
        };
        assert_eq!(all.once(request(0), "tap", refused()).now_or_never(), None);
        while !all.asked.lock().unwrap()[0].has_ended() {
            tokio::task::yield_now().await;
        }
        assert_eq!(all.once(request(0), "tap", async { Ok(()) }).await, Ok(()));
        assert_eq!(all.once(request(0), "tap", never()).await, Ok(()));
    }

    #[tokio::test]
    async fn spec_sim_014_after_a_burst_only_the_last_are_remembered() {
        let all = Requests::default();
        let (end, ended) = tokio::sync::watch::channel(false);
        for id in 0..REMEMBERED + 50 {
            let mut ended = ended.clone();
            let work = async move {
                ended.wait_for(|ended| *ended).await.unwrap();
                Ok(())
            };
            assert_eq!(all.once(request(id), "tap", work).now_or_never(), None);
        }
        assert_eq!(all.asked.lock().unwrap().len(), REMEMBERED + 50);
        end.send(true).unwrap();
        while !all.asked.lock().unwrap().iter().all(Asked::has_ended) {
            tokio::task::yield_now().await;
        }
        let next = request(REMEMBERED + 50);
        all.once(next, "tap", async { Ok(()) }).await.unwrap();
        assert_eq!(all.asked.lock().unwrap().len(), REMEMBERED);
    }
}
