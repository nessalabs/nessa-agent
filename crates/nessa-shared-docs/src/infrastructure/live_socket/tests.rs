use super::{run, MOST_MESSAGE_BYTES};
use futures_util::{SinkExt, StreamExt};
use nessa_cloud_contract::{ChangePart, LiveContent, LiveMessage, LiveMessageRequest};
use nessa_timer::clock;
use std::time::Duration;
use tokio::io::{duplex, split, AsyncReadExt, AsyncWriteExt, DuplexStream};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::protocol::{Role, WebSocketConfig};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;

const PART: usize = 1_000;

async fn narrow(from: DuplexStream, to: DuplexStream, bytes_a_second: u32) {
    let (mut from_ours, mut to_ours) = split(from);
    let (mut from_theirs, mut to_theirs) = split(to);
    let part_takes = Duration::from_secs(1) * u32::try_from(PART).unwrap() / bytes_a_second;
    let up = async {
        let mut part = [0; PART];
        while let Ok(read @ 1..) = from_ours.read(&mut part).await {
            clock::sleep(part_takes).await;
            if to_theirs.write_all(&part[..read]).await.is_err() {
                break;
            }
        }
    };
    let down = async {
        while tokio::io::copy(&mut from_theirs, &mut to_ours)
            .await
            .is_ok_and(|copied| copied > 0)
        {}
    };
    tokio::join!(up, down);
}

async fn socket(io: DuplexStream, role: Role) -> WebSocketStream<DuplexStream> {
    let limits = WebSocketConfig::default().max_message_size(Some(MOST_MESSAGE_BYTES));
    WebSocketStream::from_raw_socket(io, role, Some(limits)).await
}

fn change(bytes: usize) -> LiveMessageRequest {
    LiveMessageRequest::Change {
        request_id: "request_1".into(),
        part: ChangePart::Content,
        content: LiveContent::Open {
            data: "a".repeat(bytes),
        },
        as_host: None,
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_018_a_large_change_leaves_on_a_slow_line() {
    let (ours, near) = duplex(PART);
    let (far, theirs) = duplex(PART);
    tokio::spawn(narrow(near, far, 32 * 1024));
    let (send, to_send) = mpsc::channel(4);
    let (heard, _receive) = mpsc::channel(4);
    let ours = socket(ours, Role::Client).await;
    let mut service = socket(theirs, Role::Server).await;
    tokio::spawn(async move { run(ours, to_send, heard, std::future::pending()).await });
    send.send(change(700_000)).await.unwrap();
    let arrived = service.next().await.unwrap().unwrap();
    assert!(arrived.into_text().unwrap().len() > 700_000);
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_018_keeps_pinging_while_nobody_listens() {
    let (ours, theirs) = duplex(1 << 20);
    let (_send, to_send) = mpsc::channel(4);
    let (heard, mut receive) = mpsc::channel(2);
    let ours = socket(ours, Role::Client).await;
    let mut service = socket(theirs, Role::Server).await;
    tokio::spawn(async move { run(ours, to_send, heard, std::future::pending()).await });
    let news = serde_json::to_string(&LiveMessage::SaveWanted).unwrap();
    for _ in 0..10 {
        service.send(Message::text(news.clone())).await.unwrap();
    }
    for _ in 0..10 {
        let ping = clock::timeout(Duration::from_secs(31), service.next()).await;
        let ping = ping.expect("a ping in time").unwrap().unwrap();
        assert_eq!(ping.into_text().unwrap().as_str(), "ping");
    }
    for _ in 0..10 {
        assert!(receive.recv().await.is_some());
    }
}
