//! A session to a hosted organization gateway opens over its WebSocket with
//! the ID token, and is then the same session a paired gateway's is.
use super::fixtures::ready;
use super::limits;
use crate::local_product::HostedAddress;
use crate::product::{
    LocalProductConnector, ProductCompletion, ProductFailure, ProductSession, ThreadProductWake,
};
use nessa_product_values::{limits::PRODUCT_VERSION, shapes::SessionChallenge};
use nessa_protocol::protocol::{EventFrame, OutgoingMessage, RequestFrame, ResponseFrame};
use serde_json::json;
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tungstenite::{Message, WebSocket};

struct Gateway(WebSocket<TcpStream>);
impl Gateway {
    fn send(&mut self, message: &OutgoingMessage) {
        self.0
            .send(Message::text(message.to_wire_text().unwrap()))
            .unwrap();
    }
    /// The next request, or `None` once the phone has closed.
    fn request(&mut self) -> Option<RequestFrame> {
        loop {
            match self.0.read() {
                Ok(Message::Text(text)) => return Some(RequestFrame::decode(&text).unwrap()),
                Ok(Message::Ping(_) | Message::Pong(_)) => {}
                _ => return None,
            }
        }
    }
}

/// A hosted gateway on loopback that signs `token` in as a person whose
/// credential id is not the token, then runs `script`.
fn hosted(
    token: &'static str,
    script: impl FnOnce(&mut Gateway) + Send + 'static,
) -> (HostedAddress, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let thread = thread::spawn(move || {
        let (socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut gateway = Gateway(tungstenite::accept(socket).unwrap());
        gateway.send(&OutgoingMessage::Event(
            EventFrame::push(
                nessa_product_values::events::SESSION_CHALLENGE,
                &SessionChallenge {
                    min_version: PRODUCT_VERSION,
                    max_version: PRODUCT_VERSION,
                    nonce: "hosted-nonce".into(),
                    expires_at: 100,
                },
                0,
                0,
            )
            .unwrap(),
        ));
        let authenticate = gateway.request().unwrap();
        assert_eq!(authenticate.id, "0");
        assert_eq!(authenticate.params["nonce"], "hosted-nonce");
        assert_eq!(authenticate.params["credential"], token);
        assert_eq!(authenticate.params["client"]["id"], "app.nessa.mobile");
        let mut signed_in = ready();
        signed_in.credential_id = "ext_credential_person".into();
        signed_in.principal_id = "ext_principal_person".into();
        gateway.send(&OutgoingMessage::Response(
            ResponseFrame::success("0", &signed_in).unwrap(),
        ));
        script(&mut gateway);
    });
    (
        HostedAddress::parse(&format!("http://127.0.0.1:{port}")).unwrap(),
        thread,
    )
}

fn prepare(address: HostedAddress, token: &str) -> ProductSession {
    ProductSession::prepare_hosted(
        address,
        token.into(),
        "phone-instance".into(),
        Arc::new(LocalProductConnector::default()),
        Arc::new(super::fixtures::Time(Instant::now())),
        Arc::new(ThreadProductWake::default()),
        limits(2),
    )
}

#[test]
fn a_hosted_session_opens_with_the_token_then_answers_and_delivers_events() {
    let (address, gateway) = hosted("id-token", |gateway| {
        let list = gateway.request().unwrap();
        assert_eq!(list.method, "conversation.list");
        gateway.send(&OutgoingMessage::Event(
            EventFrame::push("conversation.listed", &json!({"seq":1}), 1, 1).unwrap(),
        ));
        gateway.send(&OutgoingMessage::Response(
            ResponseFrame::success(&list.id, &json!({})).unwrap(),
        ));
        assert!(gateway.request().is_none());
    });
    let session = prepare(address, "id-token");
    session.start().unwrap();
    let ready = session.wait_ready().unwrap();
    assert_eq!(ready.principal_id, "ext_principal_person");
    let ticket = session
        .request("conversation.list", &json!({}).to_string())
        .unwrap();
    assert!(matches!(
        ticket.wait().value(),
        ProductCompletion::Response(response) if response.ok
    ));
    let events = session.events_for(2_000).unwrap();
    assert_eq!(events.values()[0].event, "conversation.listed");
    session.close().unwrap();
    gateway.join().unwrap();
}

#[test]
fn a_hosted_gateway_that_cannot_be_reached_fails_the_opening() {
    let unused = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = unused.local_addr().unwrap().port();
    drop(unused);
    let session = prepare(
        HostedAddress::parse(&format!("http://127.0.0.1:{port}")).unwrap(),
        "id-token",
    );
    session.start().unwrap();
    let cause = session
        .wait_ready()
        .err()
        .expect("an unreachable gateway is not ready");
    assert!(
        matches!(cause, ProductFailure::Transport | ProductFailure::TimedOut),
        "{cause:?}"
    );
    assert!(session.ready().is_none());
    assert_eq!(
        session.request("conversation.list", "{}").err(),
        Some(cause)
    );
}
