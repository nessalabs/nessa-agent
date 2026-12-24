use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot, Semaphore},
};

use crate::nessa_cloud::application::{
    CloudCallbackListener, CloudCallbackPage, CloudCallbackQuery, PendingCloudCallback,
};

pub const CALLBACK_PATH: &str = "/nessa-cloud/callback";
const REQUEST_LIMIT: usize = 16 * 1024;
const HEAD_DEADLINE: Duration = Duration::from_secs(10);
const PAGE_DEADLINE: Duration = Duration::from_secs(60);
const ACCEPTS_AGAIN_AFTER: Duration = Duration::from_millis(100);
const VISITS_AT_ONCE: usize = 16;

type Arrival = (CloudCallbackQuery, oneshot::Sender<CloudCallbackPage>);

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
    arrivals: mpsc::Receiver<Arrival>,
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
    fn return_to(&self) -> url::Url {
        format!("http://localhost:{}{CALLBACK_PATH}", self.port)
            .parse()
            .expect("a port makes an address")
    }

    async fn arrived(&mut self) -> Option<Arrival> {
        self.arrivals.recv().await
    }
}

async fn serve_listener(listener: TcpListener, arrivals: mpsc::Sender<Arrival>) {
    let visits = Arc::new(Semaphore::new(VISITS_AT_ONCE));
    while let Ok(visit) = visits.clone().acquire_owned().await {
        let Ok((stream, _)) = listener.accept().await else {
            nessa_timer::clock::sleep(ACCEPTS_AGAIN_AFTER).await;
            continue;
        };
        let arrivals = arrivals.clone();
        tokio::spawn(async move {
            let _visit = visit;
            let _ = handle_connection(stream, arrivals).await;
        });
    }
}

async fn handle_connection(
    mut stream: TcpStream,
    arrivals: mpsc::Sender<Arrival>,
) -> std::io::Result<()> {
    let asked = match nessa_timer::clock::timeout(HEAD_DEADLINE, read_asked(&mut stream)).await {
        Ok(Ok(Some(asked))) => asked,
        _ => return write_http(&mut stream, "400 Bad Request", "").await,
    };
    if asked.path != CALLBACK_PATH {
        return write_http(&mut stream, "404 Not Found", "").await;
    }
    let Some(form) = asked.form else {
        return write_http(&mut stream, "200 OK", &arriving_html()).await;
    };
    let query = parse_callback_form(&form);
    let (reply, page_rx) = oneshot::channel();
    let heard = async {
        if arrivals.send((query, reply)).await.is_err() {
            return Some(CloudCallbackPage::Failed);
        }
        page_rx.await.ok()
    };
    let heard = nessa_timer::clock::timeout(PAGE_DEADLINE, heard).await;
    let html = heard
        .ok()
        .flatten()
        .map_or_else(look_in_nessa_html, render_html);
    write_http(&mut stream, "200 OK", &html).await
}

#[derive(Debug, PartialEq, Eq)]
struct Asked {
    path: String,
    form: Option<Vec<u8>>,
}

async fn read_asked(stream: &mut TcpStream) -> std::io::Result<Option<Asked>> {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 2048];
    loop {
        match parse_asked(&bytes) {
            Parsed::Whole(asked) => return Ok(Some(asked)),
            Parsed::Unusable => return Ok(None),
            Parsed::Partial => {}
        }
        let read = stream.read(&mut buffer).await?;
        if read == 0 || bytes.len() + read > REQUEST_LIMIT {
            return Ok(None);
        }
        bytes.extend_from_slice(&buffer[..read]);
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Parsed {
    Partial,
    Unusable,
    Whole(Asked),
}

fn parse_asked(bytes: &[u8]) -> Parsed {
    let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") else {
        return Parsed::Partial;
    };
    let Ok(head) = std::str::from_utf8(&bytes[..end]) else {
        return Parsed::Unusable;
    };
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(target), Some("HTTP/1.0" | "HTTP/1.1"), None) =
        (first.next(), first.next(), first.next(), first.next())
    else {
        return Parsed::Unusable;
    };
    let path = target.split('?').next().unwrap_or_default().to_owned();
    if method == "GET" {
        return Parsed::Whole(Asked { path, form: None });
    }
    let length = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse::<usize>().ok());
    let (true, Some(length)) = (method == "POST", length) else {
        return Parsed::Unusable;
    };
    match bytes.get(end + 4..).and_then(|body| body.get(..length)) {
        Some(body) => Parsed::Whole(Asked {
            path,
            form: Some(body.to_vec()),
        }),
        None if length > REQUEST_LIMIT => Parsed::Unusable,
        None => Parsed::Partial,
    }
}

pub fn parse_callback_form(form: &[u8]) -> CloudCallbackQuery {
    let mut query = CloudCallbackQuery::default();
    let mut said_twice = false;
    for (key, value) in url::form_urlencoded::parse(form) {
        let place = match key.as_ref() {
            "state" => &mut query.state,
            "answer" => &mut query.answer,
            "error" => &mut query.error,
            _ => continue,
        };
        said_twice |= place.replace(value.into_owned()).is_some();
    }
    if said_twice || (query.answer.is_some() && query.error.is_some()) {
        query.answer = None;
        query.error = Some("invalid_request".into());
    }
    query
}

async fn write_http(stream: &mut TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    let response = format!(
        "HTTP/1.1 {status}\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\ncache-control: no-store\r\nreferrer-policy: no-referrer\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await?;
    stream.shutdown().await
}

const LOOK: &str = "<style>body{font:15px/1.5 -apple-system,system-ui,sans-serif;display:grid;place-items:center;min-height:90vh;margin:0;color:#1d1d1f;background:#fbfbfa}\
@media (prefers-color-scheme:dark){body{color:#ececec;background:#141414}}main{max-width:28rem;padding:0 16px;text-align:center}h1{font-size:17px;font-weight:600;margin:0 0 4px}p{margin:0;opacity:.7}\
a{display:inline-block;margin-top:16px;padding:6px 14px;border-radius:8px;font-weight:500;text-decoration:none;color:#fbfbfa;background:#1d1d1f;transition:transform 160ms ease-out}a:active{transform:scale(.97)}\
@media (prefers-color-scheme:dark){a{color:#141414;background:#ececec}}</style>";

fn arriving_html() -> String {
    format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>Signing in to Nessa Cloud</title>{LOOK}\
<main><h1>Signing in…</h1><p>This page finishes on its own.</p>\
<noscript><p>Turn on JavaScript for this page to finish signing in.</p></noscript></main>\
<form method=post action=\"{CALLBACK_PATH}\" hidden></form>\
<script>const form=document.forms[0];\
for(const [name,value] of new URLSearchParams(location.hash.slice(1))){{const field=document.createElement('input');field.name=name;field.value=value;form.append(field)}}\
history.replaceState(null,'',location.pathname);form.submit()</script>"
    )
}

pub(crate) fn render_html(page: CloudCallbackPage) -> String {
    match page {
        CloudCallbackPage::Connected => page_html(
            "Nessa is connected to Nessa Cloud",
            "You can close this tab and return to Nessa.",
        ),
        CloudCallbackPage::Failed => page_html(
            "Nessa could not connect to Nessa Cloud",
            "Nessa shows why in Settings, and you can try again from there.",
        ),
    }
}

fn look_in_nessa_html() -> String {
    page_html(
        "Look in Nessa",
        "Nessa shows in Settings whether you are signed in to Nessa Cloud.",
    )
}

fn page_html(title: &str, line: &str) -> String {
    format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>{title}</title>{LOOK}\
<main><h1>{title}</h1><p>{line}</p><a href=\"nessa://open\">Open Nessa</a></main>"
    )
}
