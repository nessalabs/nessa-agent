use std::{
    io,
    pin::Pin,
    task::{ready, Context, Poll},
};

use futures_util::{Sink, Stream};
use reqwest::Upgraded;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_tungstenite::{
    tungstenite::{
        protocol::{Role, WebSocketConfig},
        Error, Message,
    },
    WebSocketStream,
};

use crate::application::{CannotSend, Line, LineEnd};

struct Counted {
    connection: Upgraded,
    heard_bytes: u64,
    takes_no_more: bool,
}

impl Counted {
    fn takes<Done>(
        &mut self,
        written: Poll<io::Result<Done>>,
        otherwise: Done,
    ) -> Poll<io::Result<Done>> {
        match written {
            Poll::Ready(Err(_)) => {
                self.takes_no_more = true;
                Poll::Ready(Ok(otherwise))
            }
            written => written,
        }
    }
}

impl AsyncRead for Counted {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        into: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = into.filled().len();
        let read = Pin::new(&mut self.connection).poll_read(cx, into);
        self.heard_bytes += (into.filled().len() - before) as u64;
        read
    }
}

impl AsyncWrite for Counted {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        if self.takes_no_more {
            return Poll::Ready(Ok(bytes.len()));
        }
        let written = Pin::new(&mut self.connection).poll_write(cx, bytes);
        self.takes(written, bytes.len())
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if self.takes_no_more {
            return Poll::Ready(Ok(()));
        }
        let flushed = Pin::new(&mut self.connection).poll_flush(cx);
        self.takes(flushed, ())
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.connection).poll_shutdown(cx)
    }
}

pub(super) struct WebSocketLine {
    socket: WebSocketStream<Counted>,
    to_send: Option<Message>,
}

impl WebSocketLine {
    pub(super) async fn over(connection: Upgraded, most_message_bytes: usize) -> Self {
        let limits = WebSocketConfig::default()
            .max_message_size(Some(most_message_bytes))
            .max_frame_size(Some(most_message_bytes));
        let connection = Counted {
            connection,
            heard_bytes: 0,
            takes_no_more: false,
        };
        Self {
            socket: WebSocketStream::from_raw_socket(connection, Role::Client, Some(limits)).await,
            to_send: None,
        }
    }

    fn poll_flushed(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Error>> {
        if self.to_send.is_some() {
            ready!(Pin::new(&mut self.socket).poll_ready(cx))?;
            if let Some(message) = self.to_send.take() {
                Pin::new(&mut self.socket).start_send(message)?;
            }
        }
        Pin::new(&mut self.socket).poll_flush(cx)
    }
}

impl Line for WebSocketLine {
    fn poll_next(&mut self, cx: &mut Context<'_>) -> Poll<Result<String, LineEnd>> {
        loop {
            return Poll::Ready(match ready!(Pin::new(&mut self.socket).poll_next(cx)) {
                Some(Ok(Message::Text(text))) => Ok(text.as_str().to_owned()),
                Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => continue,
                Some(Ok(Message::Close(why))) => {
                    let _says_goodbye = Pin::new(&mut self.socket).poll_flush(cx);
                    Err(LineEnd::ByService {
                        code: why.map(|why| why.code.into()),
                    })
                }
                Some(Ok(Message::Binary(_)) | Err(Error::Capacity(_) | Error::Utf8(_))) => {
                    Err(LineEnd::NotUnderstood)
                }
                Some(Err(_)) | None => Err(LineEnd::Lost),
            });
        }
    }

    fn start(&mut self, text: String) {
        self.to_send = Some(Message::text(text));
    }

    fn poll_sent(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), CannotSend>> {
        ready!(self.poll_flushed(cx)).map_err(|_| CannotSend)?;
        Poll::Ready(if self.socket.get_ref().takes_no_more {
            Err(CannotSend)
        } else {
            Ok(())
        })
    }

    fn poll_close(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        Pin::new(&mut self.socket).poll_close(cx).map(|_| ())
    }

    fn heard_bytes(&self) -> u64 {
        self.socket.get_ref().heard_bytes
    }
}
