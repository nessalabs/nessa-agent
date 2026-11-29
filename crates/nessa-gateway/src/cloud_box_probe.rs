//! Whether a Cloud Box's gateway answers at an address (#1427): a client's
//! own WebSocket upgrade to the gateway's product socket, the one Desktop
//! opens. A cloud's hosted route can answer plain HTTP and still drop an
//! upgrade, so nothing short of the upgrade itself is taken as "it opens".
//!
//! The upgrade is accepted before any credential is asked (the session's
//! first frame carries it), so this opens nothing it could use: it closes
//! as soon as the switch is answered.
use crate::workspaces::{
    application::{BoxFuture, GatewayProbe},
    domain::CloudBoxUrl,
};
use nessa_protocol::product::generated::PRODUCT_SESSION_PATH;
use std::time::Duration;
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, http::StatusCode};

/// How long one upgrade may take: a cold cloud route is slow on its first
/// request, and the box was answering its own helper moments before.
const PROBE_BUDGET: Duration = Duration::from_secs(20);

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
            match tokio::time::timeout(PROBE_BUDGET, tokio_tungstenite::connect_async(request))
                .await
            {
                Ok(Ok((mut socket, response))) => {
                    let _ = socket.close(None).await;
                    response.status() == StatusCode::SWITCHING_PROTOCOLS
                }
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

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{extract::ws::WebSocketUpgrade, response::IntoResponse, routing::get, Router};

    async fn serve(router: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        format!("ws://{address}")
    }

    #[tokio::test]
    async fn opens_only_where_the_session_socket_upgrades() {
        let upgrades = serve(Router::new().route(
            PRODUCT_SESSION_PATH,
            get(|ws: WebSocketUpgrade| async move { ws.on_upgrade(|_| async {}) }),
        ))
        .await;
        assert!(
            WebSocketGatewayProbe
                .opens(&CloudBoxUrl::new(upgrades).unwrap())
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
