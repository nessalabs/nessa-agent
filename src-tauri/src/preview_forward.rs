//! One bound laptop listener feeds the authenticated VM preview. The
//! control connection and accepted streams are children of the listener's
//! task. Aborting it drops every connection, including in-flight upgrades.
mod http;

use futures_util::{SinkExt, StreamExt};
use std::{collections::HashMap, net::Ipv4Addr, sync::Mutex, time::Duration};
use tauri::{Emitter, State, Url, WebviewWindow};
use tokio::{
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet},
};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, Message},
    MaybeTlsStream, WebSocketStream,
};

#[derive(Default)]
pub struct Forwards(Mutex<Registry>);

#[derive(Default)]
struct Registry {
    generation: u64,
    running: HashMap<String, Forward>,
}

impl Forwards {
    /// A reloaded desktop document relinquishes both active and opening listeners.
    pub fn clear(&self) {
        let mut registry = self.0.lock().unwrap_or_else(|e| e.into_inner());
        registry.generation = registry.generation.wrapping_add(1);
        registry.running.clear();
    }
}
struct Forward(JoinHandle<()>);
impl Drop for Forward {
    fn drop(&mut self) {
        self.0.abort();
    }
}
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

fn channel_url(endpoint: &Url, kind: &str) -> Result<Url, String> {
    let mut url = endpoint.clone();
    let session = url.path().trim_end_matches('/').ends_with("/session");
    {
        let mut segments = url.path_segments_mut().map_err(|_| "Invalid gateway URL")?;
        segments.pop_if_empty();
        if session {
            segments.pop();
        }
        segments.extend(["preview", kind]);
    }
    url.set_fragment(None);
    Ok(url)
}

async fn channel(endpoint: &Url, ticket: &str, kind: &str) -> Result<Socket, String> {
    let url = channel_url(endpoint, kind)?;
    let mut request = url
        .as_str()
        .into_client_request()
        .map_err(|_| "Invalid gateway URL")?;
    request.headers_mut().insert(
        "Authorization",
        format!("Bearer {ticket}")
            .parse()
            .map_err(|_| "Invalid preview ticket")?,
    );
    tokio::time::timeout(Duration::from_secs(8), connect_async(request))
        .await
        .map_err(|_| "Gateway preview timed out")?
        .map(|(s, _)| s)
        .map_err(|_| "Gateway preview refused")
        .map_err(String::from)
}

#[tauri::command]
pub async fn start_forward(
    window: WebviewWindow,
    state: State<'_, Forwards>,
    key: String,
    endpoint: Url,
    ticket: String,
    port: u16,
) -> Result<u16, String> {
    if window.label() != crate::desktop_window::DESKTOP_WINDOW
        || key.len() > 64
        || ticket.len() != 36
        || port == 0
        || !(endpoint.scheme() == "wss"
            || endpoint.scheme() == "ws"
                && matches!(endpoint.host_str(), Some("127.0.0.1" | "[::1]")))
        || !endpoint.username().is_empty()
        || endpoint.password().is_some()
    {
        return Err("Invalid preview target".into());
    }
    let generation = state
        .0
        .lock()
        .map_err(|_| "Forward registry unavailable")?
        .generation;
    let control = channel(&endpoint, &ticket, "control").await?;
    let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await {
        Ok(listener) => listener,
        Err(e)
            if e.kind() == std::io::ErrorKind::AddrInUse
                || e.kind() == std::io::ErrorKind::PermissionDenied =>
        {
            TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
                .await
                .map_err(|e| e.to_string())?
        }
        Err(e) => return Err(e.to_string()),
    };
    let local = listener.local_addr().map_err(|e| e.to_string())?.port();
    let mut registry = state.0.lock().map_err(|_| "Forward registry unavailable")?;
    if registry.generation != generation {
        return Err("Desktop page reloaded".into());
    }
    registry
        .running
        .retain(|_, forward| !forward.0.is_finished());
    if registry.running.len() >= 12 || registry.running.contains_key(&key) {
        return Err("Close an open preview first".into());
    }
    let closed = key.clone();
    let task = tokio::spawn(async move {
        serve(listener, control, endpoint, ticket, local).await;
        let _ = window.emit("nessa://preview-closed", closed);
    });
    registry.running.insert(key, Forward(task));
    Ok(local)
}
#[tauri::command]
pub async fn stop_forward(
    window: WebviewWindow,
    state: State<'_, Forwards>,
    key: String,
) -> Result<(), String> {
    if window.label() != crate::desktop_window::DESKTOP_WINDOW {
        return Err("Desktop preview required".into());
    }
    state
        .0
        .lock()
        .map_err(|_| "Forward registry unavailable")?
        .running
        .remove(&key);
    Ok(())
}

async fn serve(
    listener: TcpListener,
    mut control: Socket,
    endpoint: Url,
    ticket: String,
    local: u16,
) {
    let mut clients = JoinSet::new();
    let mut heartbeat = tokio::time::interval(Duration::from_secs(10));
    let mut waiting = false;
    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                if waiting || tokio::time::timeout(Duration::from_secs(3), control.send(Message::Ping(vec![1].into()))).await.ok().and_then(Result::ok).is_none() { break }
                waiting = true;
            }
            frame = control.next() => match frame {
                Some(Ok(Message::Pong(data))) if data.as_ref() == [1] => waiting=false,
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {},
                _ => break,
            },
            _=clients.join_next(),if !clients.is_empty()=>{},
            accepted=listener.accept()=>{
                let Ok((stream,_))=accepted else{break};
                if clients.len()<16{
                    clients.spawn(http::client(stream,endpoint.clone(),ticket.clone(),local));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_siblings_keep_the_configured_route() {
        let base = Url::parse("wss://gateway.example/tenant/room/session/?box=boat").unwrap();
        assert_eq!(
            channel_url(&base, "control").unwrap().as_str(),
            "wss://gateway.example/tenant/room/preview/control?box=boat"
        );
    }

    /// A desktop-free fixture for the real gateway transport. The Boat driver
    /// deletes the isolated conversation to end the service and this listener.
    #[tokio::test]
    #[ignore = "started by the Boat preview verification driver"]
    async fn boat_transport_listener() {
        let endpoint = Url::parse(&std::env::var("NESSA_PREVIEW_GATEWAY").unwrap()).unwrap();
        let ticket = std::env::var("NESSA_PREVIEW_TRANSPORT_GRANT").unwrap();
        let control = channel(&endpoint, &ticket, "control").await.unwrap();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        std::fs::write(
            std::env::var("NESSA_PREVIEW_PORT_FILE").unwrap(),
            port.to_string(),
        )
        .unwrap();
        serve(listener, control, endpoint, ticket, port).await;
    }
}
