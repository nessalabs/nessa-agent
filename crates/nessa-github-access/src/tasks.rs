use std::future::Future;
use std::pin::Pin;

use tokio::sync::oneshot;
use tokio::task::AbortHandle;

pub type Work = Pin<Box<dyn Future<Output = ()> + Send>>;

pub trait Tasks: Send + Sync {
    fn spawn(&self, work: Work) -> AbortHandle;
}

pub(crate) async fn outcome<Out: Send + 'static>(
    tasks: &dyn Tasks,
    work: impl Future<Output = Out> + Send + 'static,
) -> Option<Out> {
    let (told, outcome) = oneshot::channel();
    tasks.spawn(Box::pin(async move {
        let _ = told.send(work.await);
    }));
    outcome.await.ok()
}
