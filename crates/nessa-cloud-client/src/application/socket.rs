use std::{fmt, sync::Arc, time::Duration};

use tokio::sync::{mpsc, oneshot, OwnedSemaphorePermit};

use super::{
    signed_in::{Caller, Ended},
    socket_worker::SocketWorker,
    CloudClient, Line, LineEnd, SignIn,
};
use crate::domain::DeviceToken;

const CLOSES_WITHIN: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SocketClosed {
    SignInEnded,
    ByService { code: Option<u16> },
    Lost,
    Quiet,
    NotUnderstood,
}

impl fmt::Display for SocketClosed {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::SignInEnded => "the sign-in it was opened with ended",
            Self::ByService { .. } => "Nessa Cloud closed the socket",
            Self::Lost => "the connection to Nessa Cloud broke",
            Self::Quiet => "Nessa Cloud stopped answering on the socket",
            Self::NotUnderstood => "Nessa Cloud sent something that is no text or too long",
        })
    }
}

impl std::error::Error for SocketClosed {}

impl From<LineEnd> for SocketClosed {
    fn from(end: LineEnd) -> Self {
        match end {
            LineEnd::ByService { code } => Self::ByService { code },
            LineEnd::Lost => Self::Lost,
            LineEnd::NotUnderstood => Self::NotUnderstood,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotSent;

impl fmt::Display for NotSent {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("the socket takes no more messages, the next one read says why")
    }
}

impl std::error::Error for NotSent {}

pub(super) type Arrived = (String, OwnedSemaphorePermit);

pub struct SignedSocket {
    cloud: CloudClient,
    sign_in: Arc<dyn SignIn>,
    began_with: DeviceToken,
    to_send: mpsc::Sender<String>,
    arrived: mpsc::Receiver<Arrived>,
    ended: oneshot::Receiver<SocketClosed>,
    closed: Option<SocketClosed>,
}

impl fmt::Debug for SignedSocket {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("SignedSocket")
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

impl SignedSocket {
    pub(crate) fn new(
        cloud: CloudClient,
        sign_in: Arc<dyn SignIn>,
        began_with: DeviceToken,
        line: Box<dyn Line>,
    ) -> Self {
        let (worker, to_send, arrived) = SocketWorker::over(line, Arc::clone(&cloud.inner.clock));
        let (ends, ended) = oneshot::channel();
        tokio::spawn(worker.works_for(Arc::clone(&sign_in), began_with.clone(), ends));
        Self {
            cloud,
            sign_in,
            began_with,
            to_send,
            arrived,
            ended,
            closed: None,
        }
    }

    pub async fn next(&mut self) -> Result<String, SocketClosed> {
        if let Some(why) = self.closed {
            return Err(why);
        }
        let caller = Caller {
            sign_in: self.sign_in.as_ref(),
            began_with: &self.began_with,
        };
        let hears = async {
            match self.arrived.recv().await {
                Some((text, _)) => Ok(text),
                None => Err((&mut self.ended).await.unwrap_or(SocketClosed::Lost)),
            }
        };
        let heard = caller
            .while_it_counts(hears)
            .await
            .unwrap_or(Err(SocketClosed::SignInEnded));
        self.closed = heard.as_ref().err().copied();
        heard
    }

    pub async fn send(&mut self, text: String) -> Result<(), NotSent> {
        let caller = Caller {
            sign_in: self.sign_in.as_ref(),
            began_with: &self.began_with,
        };
        match caller.while_it_counts(self.to_send.send(text)).await {
            Ok(sent) => sent.map_err(|_| NotSent),
            Err(Ended) => Err(NotSent),
        }
    }

    pub async fn close(self) {
        let Self {
            cloud,
            sign_in,
            began_with,
            to_send,
            mut arrived,
            ..
        } = self;
        drop(to_send);
        let caller = Caller {
            sign_in: sign_in.as_ref(),
            began_with: &began_with,
        };
        let ends = async { while arrived.recv().await.is_some() {} };
        let _ = caller
            .while_it_counts(cloud.within(CLOSES_WITHIN, ends))
            .await;
    }
}
