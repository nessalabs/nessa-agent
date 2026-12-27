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

use super::SimulatorError;

const REMEMBERED: usize = 1_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    pub id: String,
    pub by: String,
}

type Answer = Shared<BoxFuture<'static, Result<(), SimulatorError>>>;

struct Asked {
    request: Request,
    fingerprint: u64,
    answer: Answer,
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
        let answer = self.answer(&request, self.hasher.hash_one(asked), work)?;
        let done = answer.clone().await;
        if done.as_ref().is_err_and(|error| !error.is_final()) {
            let mut all = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
            all.retain(|each| !each.answer.ptr_eq(&answer));
        }
        done
    }

    fn answer(
        &self,
        request: &Request,
        fingerprint: u64,
        work: impl Future<Output = Result<(), SimulatorError>> + Send + 'static,
    ) -> Result<Answer, SimulatorError> {
        let mut all = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(first) = all.iter().find(|each| each.request == *request) {
            return if first.fingerprint == fingerprint {
                Ok(first.answer.clone())
            } else {
                Err(SimulatorError::RequestReused)
            };
        }
        let answer = whole(work).shared();
        if all.len() == REMEMBERED {
            all.pop_front();
        }
        all.push_back(Asked {
            request: request.clone(),
            fingerprint,
            answer: answer.clone(),
        });
        Ok(answer)
    }
}

fn whole(
    work: impl Future<Output = Result<(), SimulatorError>> + Send + 'static,
) -> BoxFuture<'static, Result<(), SimulatorError>> {
    let mut work = work.boxed();
    if let Some(done) = (&mut work).now_or_never() {
        return ready(done).boxed();
    }
    let running = tokio::spawn(work);
    async move {
        running.await.unwrap_or_else(|error| {
            Err(SimulatorError::Failed {
                words: error.to_string(),
                perhaps_done: true,
            })
        })
    }
    .boxed()
}
