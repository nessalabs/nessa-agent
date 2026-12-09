use std::time::Duration;

use async_trait::async_trait;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot},
};

use crate::nessa_cloud::application::{
    CloudCallbackListener, CloudCallbackPage, CloudCallbackQuery, PendingCloudCallback,
};

pub const CALLBACK_PATH: &str = "/nessa-cloud/callback";
const HEAD_LIMIT: usize = 16 * 1024;
const HEAD_DEADLINE: Duration = Duration::from_secs(10);
const PAGE_DEADLINE: Duration = Duration::from_secs(60);

pub struct LoopbackCloudCallbacks;

#[async_trait]
impl CloudCallbackListener for LoopbackCloudCallbacks {
    async fn open(&self) -> std::io::Result<Box<dyn PendingCloudCallback>> {
        let v4 = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = v4.local_addr()?.port();
        let v6 = TcpListener::bind(("::1", port)).await.ok();
        let (sender, arrivals) = mpsc::channel(4);
        let mut tasks = vec![tokio::spawn(serve_listener(v4, sender.clone()))];
        if let Some(v6) = v6 {
            tasks.push(tokio::spawn(serve_listener(v6, sender)));
        }
        Ok(Box::new(ActiveLoopback {
            port,
            arrivals,
            tasks,
        }))
    }
}

struct ActiveLoopback {
    port: u16,
    arrivals: mpsc::Receiver<(CloudCallbackQuery, oneshot::Sender<CloudCallbackPage>)>,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl Drop for ActiveLoopback {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

#[async_trait]
impl PendingCloudCallback for ActiveLoopback {
    fn redirect_uri(&self) -> String {
        format!("http://localhost:{}{CALLBACK_PATH}", self.port)
    }

    async fn arrived(
        &mut self,
    ) -> Option<(CloudCallbackQuery, oneshot::Sender<CloudCallbackPage>)> {
        self.arrivals.recv().await
    }
}

async fn serve_listener(
    listener: TcpListener,
    arrivals: mpsc::Sender<(CloudCallbackQuery, oneshot::Sender<CloudCallbackPage>)>,
) {
    while let Ok((stream, _)) = listener.accept().await {
        let arrivals = arrivals.clone();
        tokio::spawn(async move {
            let _ = handle_connection(stream, arrivals).await;
        });
    }
}

async fn handle_connection(
    mut stream: TcpStream,
    arrivals: mpsc::Sender<(CloudCallbackQuery, oneshot::Sender<CloudCallbackPage>)>,
) -> std::io::Result<()> {
    let target = match nessa_timer::clock::timeout(HEAD_DEADLINE, read_target(&mut stream)).await {
        Ok(Ok(Some(target))) => target,
        _ => return write_http(&mut stream, "400 Bad Request", "").await,
    };
    let Some(query) = parse_callback_query(&target) else {
        return write_http(&mut stream, "404 Not Found", "").await;
    };
    let (reply, page_rx) = oneshot::channel();
    if arrivals.send((query, reply)).await.is_err() {
        return write_http(
            &mut stream,
            "410 Gone",
            &render_html(CloudCallbackPage::Failed),
        )
        .await;
    }
    let page = nessa_timer::clock::timeout(PAGE_DEADLINE, page_rx)
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or(CloudCallbackPage::Failed);
    write_http(&mut stream, "200 OK", &render_html(page)).await
}

async fn read_target(stream: &mut TcpStream) -> std::io::Result<Option<String>> {
    let mut head = Vec::new();
    let mut buffer = [0u8; 2048];
    while !head.windows(4).any(|window| window == b"\r\n\r\n") {
        let read = stream.read(&mut buffer).await?;
        if read == 0 || head.len() + read > HEAD_LIMIT {
            return Ok(None);
        }
        head.extend_from_slice(&buffer[..read]);
    }
    Ok(parse_get_target(&head))
}

pub fn parse_get_target(head: &[u8]) -> Option<String> {
    let line = head.split(|byte| *byte == b'\r').next()?;
    let line = std::str::from_utf8(line).ok()?;
    let mut parts = line.split(' ');
    let (Some("GET"), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    if !target.starts_with('/') || !matches!(version, "HTTP/1.0" | "HTTP/1.1") {
        return None;
    }
    Some(target.to_owned())
}

pub fn parse_callback_query(target: &str) -> Option<CloudCallbackQuery> {
    if !target.starts_with('/') {
        return None;
    }
    let url = url::Url::parse(&format!("http://localhost{target}")).ok()?;
    if url.path() != CALLBACK_PATH {
        return None;
    }
    let mut query = CloudCallbackQuery::default();
    let mut duplicate_state = false;
    let mut duplicate_payload = false;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "state" => {
                duplicate_state |= query.state.replace(value.into_owned()).is_some();
            }
            "bundle" => {
                duplicate_payload |=
                    query.bundle.replace(value.into_owned()).is_some() || query.error.is_some();
            }
            "error" => {
                duplicate_payload |=
                    query.error.replace(value.into_owned()).is_some() || query.bundle.is_some();
            }
            _ => {}
        }
    }
    if duplicate_state {
        return Some(CloudCallbackQuery {
            state: None,
            bundle: None,
            error: Some("invalid_request".into()),
        });
    }
    if duplicate_payload {
        return Some(CloudCallbackQuery {
            state: query.state,
            bundle: None,
            error: Some("invalid_request".into()),
        });
    }
    Some(query)
}

async fn write_http(stream: &mut TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    let response = format!(
        "HTTP/1.1 {status}\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\ncache-control: no-store\r\nreferrer-policy: no-referrer\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await?;
    stream.shutdown().await
}

pub(crate) fn render_html(page: CloudCallbackPage) -> String {
    let (title, line) = match page {
        CloudCallbackPage::Connected => (
            "Nessa is connected to Nessa Cloud",
            "You can close this tab and return to Nessa.",
        ),
        CloudCallbackPage::Failed => (
            "Nessa could not connect to Nessa Cloud",
            "Nessa shows why in Settings, and you can try again from there.",
        ),
    };
    format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>{title}</title>\
<style>body{{font:15px/1.5 -apple-system,system-ui,sans-serif;display:grid;place-items:center;min-height:90vh;margin:0;color:#1d1d1f;background:#fbfbfa}}\
@media (prefers-color-scheme:dark){{body{{color:#ececec;background:#141414}}}}main{{max-width:28rem;padding:0 16px;text-align:center}}h1{{font-size:17px;font-weight:600;margin:0 0 4px}}p{{margin:0;opacity:.7}}\
a{{display:inline-block;margin-top:16px;padding:6px 14px;border-radius:8px;font-weight:500;text-decoration:none;color:#fbfbfa;background:#1d1d1f;transition:transform 160ms ease-out}}a:active{{transform:scale(.97)}}\
@media (prefers-color-scheme:dark){{a{{color:#141414;background:#ececec}}}}</style>\
<main><h1>{title}</h1><p>{line}</p><a href=\"nessa://open\">Open Nessa</a></main>"
    )
}
