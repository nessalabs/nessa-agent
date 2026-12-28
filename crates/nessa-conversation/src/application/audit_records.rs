use std::future::Future;
use tokio::sync::{mpsc::UnboundedReceiver, oneshot};

pub async fn audit_records<T, F, Fut>(
    mut incoming: UnboundedReceiver<T>,
    mut stop: oneshot::Receiver<()>,
    mut write: F,
) where
    F: FnMut(T) -> Fut,
    Fut: Future<Output = ()> + Send,
{
    loop {
        tokio::select! {
            biased;
            next = incoming.recv() => match next {
                Some(record) => write(record).await,
                None => return,
            },
            _ = &mut stop => return,
        }
    }
}
