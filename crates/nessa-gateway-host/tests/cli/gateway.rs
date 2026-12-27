use crate::cli::{
    application::{invoke, refusal_body, CliError, Gateway, GatewayCallError, TokenRequest},
    infrastructure::{serve_mcp, LocalGateway},
};
use nessa_client_core::local_product::ProductCaller;
use nessa_contract_machines::shapes::VaultErrorCode;
use serde_json::{json, Value};
use std::{
    io::{Cursor, Write},
    net::TcpListener,
    sync::mpsc,
    thread,
    time::Duration,
};
use tungstenite::{accept, Message};

#[test]
fn adapter_bounds_unsolicited_notices_and_rejects_mismatched_request_ids_and_scope() {
    for mode in [
        "correlation",
        "cross-principal",
        "unsafe-expiry",
        "notice-flood",
    ] {
        let root = tempfile::tempdir().unwrap();
        let token = root.path().join("cli.token");
        nessa_local_storage::open(&token, nessa_local_storage::OpenMode::CreateNew)
            .unwrap()
            .write_all(b"private-token")
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut socket = accept(stream).unwrap();
            socket.send(Message::Text(json!({"type":"event","event":"connection.challenged","seq":0,"stateVersion":0,"payload":{"minVersion":1,"maxVersion":1,"nonce":"challenge","expiresAtSeconds":9999999999_u64}}).to_string().into())).unwrap();
            let auth: Value =
                serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
            assert_eq!(auth["params"]["client"]["id"], "nessa-cli");
            assert_eq!(auth["params"]["surface"]["kind"], "cli");
            assert_eq!(auth["params"]["surface"]["instance"], "nessa-cli");
            assert_eq!(auth["params"]["credential"], "private-token");
            socket.send(Message::Text(json!({"type":"res","id":auth["id"],"ok":true,"payload":{
                "version":1,"gatewayId":"gateway","buildVersion":"0.2.1","organizationId":"org","principalId":"caller","membershipId":"member","credentialId":"cli","audienceId":"gateway","expiresAtSeconds":null,"grants":[],"complete":true,"methods":[]
            }}).to_string().into())).unwrap();
            let issue: Value =
                serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
            assert_eq!(issue["params"]["membership"]["role"], "member");
            for sequence in 0..if mode == "notice-flood" { 65 } else { 1 } {
                socket
                    .send(Message::Text(
                        json!({"type":"event","event":"permission.review.waiting","payload":{},"seq":sequence+1,"stateVersion":0})
                            .to_string()
                            .into(),
                    ))
                    .unwrap();
            }
            let mut metadata = json!({"id":"issued","principalId":"browser","organizationId":"org","audienceId":"gateway","issuedAtSeconds":100,"expiresAtSeconds":200,"revokedAtSeconds":null,"grants":issue["params"]["grants"]});
            if mode == "cross-principal" {
                metadata["principalId"] = json!("other");
            }
            if mode == "unsafe-expiry" {
                metadata["expiresAtSeconds"] = json!(9_007_199_254_740_992_u64);
            }
            socket.send(Message::Text(json!({"type":"res","id":if mode == "correlation" { json!("wrong-request") } else { issue["id"].clone() },"ok":true,"payload":{"credential":metadata,"secret":"never-print-this"}}).to_string().into())).unwrap();
        });
        let mut gateway = LocalGateway::connect(address, &token).unwrap();
        let error = gateway
            .issue(TokenRequest {
                request_id: "request".into(),
                principal_id: "browser".into(),
                membership_id: "browser-member".into(),
                gateway_id: "gateway".into(),
                organization_id: "org".into(),
                expires_at: Some(200),
            })
            .err()
            .unwrap();
        assert!(!error.to_string().contains("never-print-this"));
        assert_eq!(
            error,
            match mode {
                "correlation" | "notice-flood" => CliError::Correlation,
                "cross-principal" | "unsafe-expiry" => CliError::ScopeMismatch,
                _ => unreachable!(),
            }
        );
        server.join().unwrap();
    }
}

#[test]
fn adapter_rejects_an_authenticated_identity_with_nonportable_expiry() {
    let root = tempfile::tempdir().unwrap();
    let token = root.path().join("cli.token");
    nessa_local_storage::open(&token, nessa_local_storage::OpenMode::CreateNew)
        .unwrap()
        .write_all(b"private-token")
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut socket = accept(stream).unwrap();
        socket.send(Message::Text(json!({"type":"event","event":"connection.challenged","seq":0,"stateVersion":0,"payload":{"minVersion":1,"maxVersion":1,"nonce":"challenge","expiresAtSeconds":9999999999_u64}}).to_string().into())).unwrap();
        let auth: Value = serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
        socket.send(Message::Text(json!({"type":"res","id":auth["id"],"ok":true,"payload":{
            "version":1,"gatewayId":"gateway","buildVersion":"0.2.1","organizationId":"org","principalId":"caller","membershipId":"member","credentialId":"cli","audienceId":"gateway","expiresAtSeconds":9_007_199_254_740_992_u64,"grants":[],"complete":true,"methods":[]
        }}).to_string().into())).unwrap();
    });

    assert_eq!(
        LocalGateway::connect(address, &token).err(),
        Some(CliError::Protocol)
    );
    server.join().unwrap();
}

fn handshake(socket: &mut tungstenite::WebSocket<std::net::TcpStream>) -> String {
    socket.send(Message::Text(json!({"type":"event","event":"connection.challenged","seq":0,"stateVersion":0,"payload":{"minVersion":1,"maxVersion":1,"nonce":"challenge","expiresAtSeconds":9999999999_u64}}).to_string().into())).unwrap();
    let auth: Value = serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
    let id = auth["id"].as_str().unwrap().to_owned();
    socket.send(Message::Text(json!({"type":"res","id":id,"ok":true,"payload":{
        "version":1,"gatewayId":"gateway","buildVersion":"0.2.1","organizationId":"org","principalId":"caller","membershipId":"member","credentialId":"cli","audienceId":"gateway","expiresAtSeconds":null,"grants":[],"complete":true,"methods":[]
    }}).to_string().into())).unwrap();
    id
}

#[test]
fn a_timed_out_call_reconnects_instead_of_reading_the_late_reply() {
    let root = tempfile::tempdir().unwrap();
    let token = root.path().join("cli.token");
    nessa_local_storage::open(&token, nessa_local_storage::OpenMode::CreateNew)
        .unwrap()
        .write_all(b"private-token")
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut socket = accept(stream).unwrap();
        handshake(&mut socket);
        let request: Value =
            serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(request["method"], "gateway.getHealth");
        thread::sleep(Duration::from_millis(250));
        let _ = socket.send(Message::Text(
            json!({"type":"res","id":request["id"],"ok":true,"payload":{"marker":"late"}})
                .to_string()
                .into(),
        ));
        let (stream, _) = listener.accept().unwrap();
        let mut socket = accept(stream).unwrap();
        handshake(&mut socket);
        let request: Value =
            serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(request["method"], "gateway.getHealth");
        socket
            .send(Message::Text(
                json!({"type":"res","id":request["id"],"ok":true,"payload":{"marker":"fresh"}})
                    .to_string()
                    .into(),
            ))
            .unwrap();
    });
    let mut gateway = LocalGateway::open(
        address,
        token,
        ProductCaller::CLI,
        Some(Duration::from_millis(40)),
    )
    .unwrap();
    let error = gateway.call("gateway.getHealth", json!({})).unwrap_err();
    assert!(
        matches!(
            error,
            GatewayCallError::Transport(CliError::TimedOut | CliError::Transport)
        ),
        "{error:?}"
    );
    let fresh = gateway.call("gateway.getHealth", json!({})).unwrap();
    assert_eq!(fresh["marker"], "fresh");
    server.join().unwrap();
}

#[test]
fn a_dropped_passphrase_change_stays_unconfirmed_on_the_cli_and_on_mcp() {
    let root = tempfile::tempdir().unwrap();
    let token = root.path().join("cli.token");
    nessa_local_storage::open(&token, nessa_local_storage::OpenMode::CreateNew)
        .unwrap()
        .write_all(b"private-token")
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (sent, received) = mpsc::channel();
    let server = thread::spawn(move || {
        for _ in 0..2 {
            let (stream, _) = listener.accept().unwrap();
            let mut socket = accept(stream).unwrap();
            handshake(&mut socket);
            let request: Value =
                serde_json::from_str(socket.read().unwrap().to_text().unwrap()).unwrap();
            sent.send(request["method"].as_str().unwrap_or("").to_owned())
                .unwrap();
            drop(socket);
        }
    });
    let params = json!({"passphrase": "disposable replacement phrase"});
    let mut cli = LocalGateway::open(
        address,
        token.clone(),
        ProductCaller::CLI,
        Some(Duration::from_secs(2)),
    )
    .unwrap();
    let failure = invoke(&mut cli, "vault.setPassphrase", params.clone()).unwrap_err();
    let code = VaultErrorCode::VaultChangeUnconfirmed.as_str();
    assert_eq!(failure.code, code);
    assert_eq!(
        failure.detail,
        CliError::VaultChangeNotConfirmed.to_string()
    );
    assert_eq!(refusal_body(&failure)["code"], code);
    assert_ne!(failure.code, "transport");

    let mut mcp = LocalGateway::open(
        address,
        token,
        ProductCaller::MCP,
        Some(Duration::from_secs(2)),
    )
    .unwrap();
    let input = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"vault.setPassphrase","arguments":{"passphrase":"disposable replacement phrase"}}}"#,
        "\n",
    );
    let mut output = Vec::new();
    serve_mcp(&mut mcp, Cursor::new(input), &mut output).unwrap();
    let reply = String::from_utf8(output).unwrap();
    let call = reply
        .lines()
        .nth(1)
        .and_then(|line| serde_json::from_str::<Value>(line).ok())
        .expect("tools/call reply");
    assert_eq!(call["result"]["isError"], true);
    let text = call["result"]["content"][0]["text"].as_str().unwrap();
    assert_eq!(serde_json::from_str::<Value>(text).unwrap()["code"], code);
    assert!(!text.contains("transport"));
    assert!(!text.contains("rejected"));

    let methods: Vec<_> = received.try_iter().collect();
    assert_eq!(methods, ["vault.setPassphrase", "vault.setPassphrase"]);
    server.join().unwrap();
}
