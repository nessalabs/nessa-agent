//! A minimal authenticated `/connection` client for the owner pairing methods:
//! the real WebSocket handshake, one request at a time.
use serde_json::{json, Value};
#[cfg(unix)]
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;
#[cfg(unix)]
use tungstenite::Error as WsError;
use tungstenite::{stream::MaybeTlsStream, Message, WebSocket};

pub struct ProductClient {
    socket: WebSocket<MaybeTlsStream<TcpStream>>,
    next: u64,
    events: Vec<Value>,
}
impl ProductClient {
    /// Connect and authenticate with `credential`, as the CLI does.
    pub fn connect(address: SocketAddr, credential: &str) -> Self {
        let (mut socket, _) = tungstenite::connect(format!("ws://{address}/connection")).unwrap();
        let challenge = read(&mut socket);
        assert_eq!(challenge["event"], "connection.challenged", "{challenge}");
        let mut client = Self {
            socket,
            next: 0,
            events: Vec::new(),
        };
        let ready = client.call(
            "connection.authenticate",
            json!({
                "minVersion": 1,
                "maxVersion": 1,
                "nonce": challenge["payload"]["nonce"],
                "credential": credential,
                "client": {"id": "nessa-cli"},
                "surface": {"kind": "cli", "instance": "nessa-cli"},
            }),
        );
        assert_eq!(ready["ok"], true, "{ready}");
        client
    }
    /// Send one request and require its response frame.
    pub fn call(&mut self, method: &str, params: Value) -> Value {
        self.call_response_or_close(method, params)
            .expect("request answered before terminal close")
    }
    /// Send one request and retain a typed terminal close instead of discarding it.
    pub fn call_response_or_close(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<Value, tungstenite::protocol::CloseFrame> {
        self.next += 1;
        let id = self.next.to_string();
        self.socket
            .send(Message::Text(
                json!({"type":"req", "id":id,
            "method":method, "params":params})
                .to_string()
                .into(),
            ))
            .unwrap();
        loop {
            match self
                .socket
                .read()
                .expect("request yields response or typed close")
            {
                Message::Close(Some(frame)) => return Err(frame),
                Message::Text(text) => {
                    let frame: Value = serde_json::from_str(&text).unwrap();
                    if frame["type"] == "res" && frame["id"] == id {
                        return Ok(frame);
                    }
                    if frame["type"] == "event" {
                        self.events.push(frame);
                    }
                }
                Message::Ping(_) | Message::Pong(_) => {}
                other => panic!("unexpected request frame {other:?}"),
            }
        }
    }
    /// The successful payload of `method`, or a panic naming its refusal.
    pub fn ok(&mut self, method: &str, params: Value) -> Value {
        let frame = self.call(method, params);
        assert_eq!(frame["ok"], true, "{method}: {frame}");
        frame["payload"].clone()
    }
    /// The refusal code of `method`, or a panic if it succeeded.
    pub fn refused(&mut self, method: &str, params: Value) -> String {
        let frame = self.call(method, params);
        assert_eq!(frame["ok"], false, "{method} succeeded: {frame}");
        frame["error"]["code"].as_str().unwrap().to_owned()
    }
}

impl ProductClient {
    pub fn event(&mut self, name: &str) -> Value {
        if let Some(index) = self.events.iter().position(|event| event["event"] == name) {
            return self.events.remove(index)["payload"].clone();
        }
        loop {
            let frame = read(&mut self.socket);
            if frame["type"] == "event" && frame["event"] == name {
                return frame["payload"].clone();
            }
        }
    }
    #[cfg(unix)]
    pub fn event_within(&mut self, name: &str, wait: Duration) -> Value {
        if let Some(index) = self.events.iter().position(|event| event["event"] == name) {
            return self.events.remove(index)["payload"].clone();
        }
        let deadline = nessa_timer::clock::os::now() + wait;
        let result = loop {
            let Some(remaining) = deadline
                .checked_duration_since(nessa_timer::clock::os::now())
                .filter(|duration| !duration.is_zero())
            else {
                break Err(format!("timed out waiting for event {name}"));
            };
            if let MaybeTlsStream::Plain(stream) = self.socket.get_mut() {
                if let Err(error) = stream.set_read_timeout(Some(remaining)) {
                    break Err(format!(
                        "failed to set read timeout while waiting for event {name}: {error}"
                    ));
                }
            }
            match self.socket.read() {
                Ok(Message::Text(text)) => {
                    let frame: Value = match serde_json::from_str(&text) {
                        Ok(frame) => frame,
                        Err(error) => {
                            break Err(format!(
                                "invalid json frame while waiting for event {name}: {error} ({text})"
                            ));
                        }
                    };
                    if frame["type"] == "event" {
                        if frame["event"] == name {
                            break Ok(frame["payload"].clone());
                        }
                        self.events.push(frame);
                    }
                }
                Ok(Message::Ping(_) | Message::Pong(_)) => {}
                Ok(other) => {
                    break Err(format!(
                        "unexpected frame while waiting for event {name}: {other:?}"
                    ));
                }
                Err(WsError::Io(error))
                    if matches!(
                        error.kind(),
                        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                    ) => {}
                Err(error) => {
                    break Err(format!(
                        "socket error while waiting for event {name}: {error}"
                    ));
                }
            }
        };
        let restore = match self.socket.get_mut() {
            MaybeTlsStream::Plain(stream) => stream.set_read_timeout(None),
            _ => Ok(()),
        };
        match result {
            Ok(payload) => {
                restore.unwrap();
                payload
            }
            Err(message) => panic!("{message}"),
        }
    }
    pub fn events_within(&mut self, name: &str, wait: Duration) -> Vec<Value> {
        if let MaybeTlsStream::Plain(stream) = self.socket.get_mut() {
            stream.set_read_timeout(Some(wait)).unwrap();
        }
        while let Ok(message) = self.socket.read() {
            if let Message::Text(text) = message {
                self.events.push(serde_json::from_str(&text).unwrap());
            }
        }
        if let MaybeTlsStream::Plain(stream) = self.socket.get_mut() {
            stream.set_read_timeout(None).unwrap();
        }
        let (named, rest) = std::mem::take(&mut self.events)
            .into_iter()
            .partition(|event| event["event"] == name);
        self.events = rest;
        named
    }
}

fn read(socket: &mut WebSocket<MaybeTlsStream<TcpStream>>) -> Value {
    loop {
        if let Message::Text(text) = socket.read().unwrap() {
            return serde_json::from_str(&text).unwrap();
        }
    }
}
