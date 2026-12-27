use std::time::Duration;

use async_trait::async_trait;
use axum::{
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use nessa_gateway_frame::{FeedEnd, LiveReader};
use nessa_timer::clock;
use uuid::Uuid;

use crate::{core::served_origin::BearerOrigin, product::ProductRouteState};

const TOOK: &str = "took";
const ENDED: u16 = 4000;
const LONGEST_WORD: usize = 64;
const OPENED_WITHIN: Duration = Duration::from_secs(15);
const CLOSED_WITHIN: Duration = Duration::from_secs(2);

pub(super) async fn upgrade(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(state): State<ProductRouteState>,
) -> Response {
    if state.browser.served.bearer(&headers) == BearerOrigin::Refused {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.max_message_size(LONGEST_WORD)
        .max_frame_size(LONGEST_WORD)
        .on_upgrade(move |socket| serve(socket, state))
        .into_response()
}

struct Page(WebSocket);

#[async_trait]
impl LiveReader for Page {
    async fn send(&mut self, packet: Vec<u8>) -> bool {
        self.0.send(Message::Binary(packet.into())).await.is_ok()
    }

    async fn took(&mut self) -> bool {
        self.word().await.is_some_and(|word| word == TOOK)
    }
}

impl Page {
    async fn word(&mut self) -> Option<String> {
        loop {
            match self.0.recv().await?.ok()? {
                Message::Text(word) => return Some(word.to_string()),
                Message::Ping(_) | Message::Pong(_) => {}
                Message::Binary(_) | Message::Close(_) => return None,
            }
        }
    }

    async fn close(&mut self, why: &'static str) {
        let last = Message::Close(Some(CloseFrame {
            code: ENDED,
            reason: why.into(),
        }));
        let closed = async {
            if self.0.send(last).await.is_ok() {
                while self.0.recv().await.is_some_and(|heard| heard.is_ok()) {}
            }
        };
        let _ = clock::timeout(CLOSED_WITHIN, closed).await;
    }
}

async fn serve(socket: WebSocket, state: ProductRouteState) {
    let mut page = Page(socket);
    let first = tokio::select! {
        () = state.closed() => return page.close("closing").await,
        first = clock::timeout(OPENED_WITHIN, page.word()) => first.ok().flatten(),
    };
    let ticket = first.and_then(|word| Uuid::parse_str(&word).ok());
    let Some(feed) = ticket.and_then(|ticket| state.feeds.take(ticket)) else {
        return page.close("not_found").await;
    };
    match feed.run(&mut page).await {
        FeedEnd::SourceEnded => page.close("ended").await,
        FeedEnd::NotAllowed => page.close("not_allowed").await,
        FeedEnd::GatewayCloses => page.close("closing").await,
        FeedEnd::TooSlow => page.close("too_slow").await,
        FeedEnd::ReaderLeft => {}
    }
}
