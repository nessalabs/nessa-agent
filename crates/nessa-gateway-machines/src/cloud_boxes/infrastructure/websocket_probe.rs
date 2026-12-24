//! Whether a Cloud Box's gateway answers at an address (#1427): a client's
//! own WebSocket upgrade to the gateway's product socket, the one Desktop
//! opens, and the gateway's first frame on it, its `connection.challenged`. A
//! cloud's hosted route can answer plain HTTP and still drop an upgrade,
//! and something else could upgrade there, so nothing short of the
//! gateway's own challenge is taken as "it opens".
//!
//! The challenge comes before any credential is asked, so this opens
//! nothing it could use: it closes as soon as the challenge arrives.
use crate::workspaces::{
    application::{BoxFuture, GatewayProbe},
    domain::CloudBoxUrl,
};
use futures_util::StreamExt;
use nessa_product_values::limits::PRODUCT_SESSION_PATH;
use std::time::Duration;
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, http::StatusCode, Message};

/// How long one upgrade may take. Every create and wake waits for it, so a
/// cloud route that never answers costs a wake this much before the box's
/// tunnel is used instead; a route that refuses or drops the upgrade costs
/// only its own answer.
const PROBE_BUDGET: Duration = Duration::from_secs(10);

pub struct WebSocketGatewayProbe;

impl GatewayProbe for WebSocketGatewayProbe {
    fn opens<'a>(&'a self, url: &'a CloudBoxUrl) -> BoxFuture<'a, bool> {
        Box::pin(async move {
            let target = format!(
                "{}{PRODUCT_SESSION_PATH}",
                url.as_str().trim_end_matches('/')
            );
            let Ok(request) = target.as_str().into_client_request() else {
                return false;
            };
            let challenged = async {
                let (mut socket, response) = tokio_tungstenite::connect_async(request)
                    .await
                    .map_err(|error| error.to_string())?;
                if response.status() != StatusCode::SWITCHING_PROTOCOLS {
                    return Err(format!("answered {}", response.status()));
                }
                let first = socket.next().await;
                let _ = socket.close(None).await;
                match first {
                    Some(Ok(Message::Text(text))) if is_challenge(&text) => Ok(()),
                    Some(Ok(_)) => Err("its first frame is not a session challenge".into()),
                    Some(Err(error)) => Err(error.to_string()),
                    None => Err("it closed before saying anything".into()),
                }
            };
            match nessa_timer::clock::timeout(PROBE_BUDGET, challenged).await {
                Ok(Ok(())) => true,
                Ok(Err(error)) => {
                    tracing::debug!(%url, %error, "the box's gateway did not open");
                    false
                }
                Err(_) => {
                    tracing::debug!(%url, "the box's gateway did not open in time");
                    false
                }
            }
        })
    }
}

/// Whether `text` is a gateway's `connection.challenged` event frame.
fn is_challenge(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text).is_ok_and(|frame| {
        frame["type"] == "event"
            && frame["event"] == nessa_product_values::events::CONNECTION_CHALLENGED
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        extract::ws::{Message as Sent, WebSocketUpgrade},
        response::IntoResponse,
        routing::get,
        Router,
    };

    async fn serve(router: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        format!("ws://{address}")
    }

    #[tokio::test]
    async fn opens_only_where_the_session_socket_upgrades() {
        let says = |first: &'static str| {
            Router::new().route(
                PRODUCT_SESSION_PATH,
                get(move |ws: WebSocketUpgrade| async move {
                    ws.on_upgrade(move |mut socket| async move {
                        let _ = socket.send(Sent::Text(first.into())).await;
                    })
                }),
            )
        };
        let gateway = serve(says(
            r#"{"type":"event","event":"connection.challenged","payload":{},"seq":1,"stateVersion":0}"#,
        ))
        .await;
        assert!(
            WebSocketGatewayProbe
                .opens(&CloudBoxUrl::new(gateway).unwrap())
                .await
        );

        // Something else that upgrades there is not the gateway.
        let other = serve(says(r#"{"hello":"world"}"#)).await;
        assert!(
            !WebSocketGatewayProbe
                .opens(&CloudBoxUrl::new(other).unwrap())
                .await
        );

        // A route that answers HTTP but not the upgrade, as a proxy that
        // drops WebSockets would.
        let plain = serve(Router::new().route(
            PRODUCT_SESSION_PATH,
            get(|| async { "ready".into_response() }),
        ))
        .await;
        assert!(
            !WebSocketGatewayProbe
                .opens(&CloudBoxUrl::new(plain).unwrap())
                .await
        );

        // Nothing listening.
        let closed = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            format!("ws://{}", listener.local_addr().unwrap())
        };
        assert!(
            !WebSocketGatewayProbe
                .opens(&CloudBoxUrl::new(closed).unwrap())
                .await
        );
    }
}
