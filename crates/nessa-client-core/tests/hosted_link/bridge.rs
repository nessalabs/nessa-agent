//! The hosted link carries one product message per frame each way, and ends
//! on anything that is not one.
use super::dial;
use crate::local_product::HostedAddress;
use futures_util::{SinkExt, StreamExt};
use nessa_protocol::pairing::{encode_frame, FrameReader, MAX_PROTECTED_RESPONSE_BYTES};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::protocol::Message;

/// What the fake gateway does with the first message the phone sends.
#[derive(Clone, Copy)]
enum Answer {
    /// Send it back as text, then wait for the phone to close.
    Echo,
    /// Answer with a binary message, which a product session never carries.
    Binary,
    /// Report whether the WebSocket ended without another message.
    Ends,
}

/// The gateway serves product sessions at `/connection` and nowhere else.
#[allow(clippy::result_large_err)]
fn session_path(
    request: &tokio_tungstenite::tungstenite::handshake::server::Request,
    response: tokio_tungstenite::tungstenite::handshake::server::Response,
) -> Result<
    tokio_tungstenite::tungstenite::handshake::server::Response,
    tokio_tungstenite::tungstenite::handshake::server::ErrorResponse,
> {
    assert_eq!(request.uri().path(), "/connection");
    Ok(response)
}

/// A hosted gateway on loopback serving `/connection`. The receiver hears
/// `true` once its WebSocket has ended.
async fn gateway(answer: Answer) -> (HostedAddress, tokio::sync::mpsc::Receiver<bool>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (ended, heard) = tokio::sync::mpsc::channel(1);
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut websocket = tokio_tungstenite::accept_hdr_async(stream, session_path)
            .await
            .unwrap();
        match answer {
            Answer::Echo => {
                let Some(Ok(Message::Text(text))) = websocket.next().await else {
                    panic!("the phone's frame did not arrive as one text message");
                };
                websocket
                    .send(Message::text(format!("echo {text}")))
                    .await
                    .unwrap();
            }
            Answer::Binary => {
                websocket
                    .send(Message::binary(vec![1, 2, 3]))
                    .await
                    .unwrap();
            }
            Answer::Ends => {}
        }
        loop {
            match websocket.next().await {
                None | Some(Err(_)) | Some(Ok(Message::Close(_))) => break,
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(_)) => {
                    let _ = ended.send(false).await;
                    return;
                }
            }
        }
        let _ = ended.send(true).await;
    });
    (
        HostedAddress::parse(&format!("http://127.0.0.1:{port}")).unwrap(),
        heard,
    )
}

fn read_frame(socket: &mut TcpStream) -> Option<String> {
    let mut frames = FrameReader::new(MAX_PROTECTED_RESPONSE_BYTES);
    loop {
        let count = socket.read(frames.unfilled().unwrap()).ok()?;
        if count == 0 {
            return None;
        }
        if let Some(body) = frames.filled(count).unwrap() {
            return Some(String::from_utf8(body).unwrap());
        }
    }
}

fn opened(address: HostedAddress) -> TcpStream {
    let socket = dial(&address, Duration::from_secs(5)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    socket
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_leaves_as_one_text_message_and_the_answer_comes_back_as_one_frame() {
    let (address, mut ended) = gateway(Answer::Echo).await;
    let answer = tokio::task::spawn_blocking(move || {
        let mut socket = opened(address);
        socket
            .write_all(&encode_frame(1024, br#"{"id":"0"}"#).unwrap())
            .unwrap();
        let answer = read_frame(&mut socket);
        drop(socket);
        answer
    })
    .await
    .unwrap();
    assert_eq!(answer.as_deref(), Some(r#"echo {"id":"0"}"#));
    assert_eq!(
        ended.recv().await,
        Some(true),
        "dropping the phone's socket closes the gateway's WebSocket"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_binary_message_from_the_gateway_ends_the_link() {
    let (address, _ended) = gateway(Answer::Binary).await;
    let answer = tokio::task::spawn_blocking(move || read_frame(&mut opened(address)))
        .await
        .unwrap();
    assert_eq!(answer, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_past_the_request_limit_ends_the_link_before_anything_is_sent() {
    let (address, mut ended) = gateway(Answer::Ends).await;
    tokio::task::spawn_blocking(move || {
        let mut socket = opened(address);
        socket.write_all(&u32::MAX.to_be_bytes()).unwrap();
        assert_eq!(read_frame(&mut socket), None);
    })
    .await
    .unwrap();
    assert_eq!(ended.recv().await, Some(true));
}

#[test]
fn a_plain_origin_off_this_machine_is_not_a_hosted_address() {
    assert_eq!(HostedAddress::parse("http://example.com"), None);
}
