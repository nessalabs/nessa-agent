use super::*;
struct Refused;
impl ProviderLogin for Refused {
    fn available(&self) -> bool {
        false
    }
    fn open(&self, _: &CheckedSignIn) -> Result<(), LoginFailure> {
        Err(LoginFailure::Unavailable)
    }
}
#[test]
fn only_bundled_conversation_windows_may_launch_provider_login() {
    assert_eq!(admit(panel::MAIN_WINDOW), Ok(()));
    assert_eq!(admit(desktop_window::DESKTOP_WINDOW), Ok(()));
    assert_eq!(
        admit(panel::SETUP_WINDOW),
        Err(LoginFailure::UntrustedCaller)
    );
    assert_eq!(admit("external"), Err(LoginFailure::UntrustedCaller));
}
#[test]
fn a_host_without_login_reports_unavailable() {
    assert!(!Refused.available());
    assert_eq!(
        tauri::async_runtime::block_on(launch(
            Arc::new(Refused),
            checked(
                Provider(nessa_types::agents::AgentId::CLAUDE),
                &SignInCommand {
                    program: "/bin/claude".to_owned(),
                    args: vec!["auth".to_owned(), "login".to_owned()],
                    environment: Vec::new(),
                }
            )
            .unwrap()
        )),
        Err(LoginFailure::Unavailable)
    );
}

#[test]
fn gateway_verification_accepts_resolved_program_and_rejects_forged_ipc_path() {
    tauri::async_runtime::block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let resolved_program = "/Users/me/.local/share/claude/versions/2.1.257";
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (stream, _) = listener.accept().await.unwrap();
                let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
                socket
                    .send(Message::Text(
                        json!({
                            "type": "event",
                            "event": "connection.challenged",
                            "payload": { "nonce": "n-1" },
                            "seq": 0,
                            "stateVersion": 0,
                        })
                        .to_string()
                        .into(),
                    ))
                    .await
                    .unwrap();
                let auth: Value = match socket.next().await.unwrap().unwrap() {
                    Message::Text(text) => serde_json::from_str(text.as_str()).unwrap(),
                    other => panic!("unexpected frame: {other:?}"),
                };
                assert_eq!(auth["method"], "connection.authenticate");
                assert_eq!(auth["params"]["credential"], "test-token");
                socket
                    .send(Message::Text(
                        json!({ "type": "res", "id": auth["id"], "ok": true, "payload": {} })
                            .to_string()
                            .into(),
                    ))
                    .await
                    .unwrap();
                let list: Value = match socket.next().await.unwrap().unwrap() {
                    Message::Text(text) => serde_json::from_str(text.as_str()).unwrap(),
                    other => panic!("unexpected frame: {other:?}"),
                };
                assert_eq!(list["method"], "agentAccounts.list");
                socket
                    .send(Message::Text(
                        json!({
                            "type": "res",
                            "id": list["id"],
                            "ok": true,
                            "payload": {
                                "items": [{ "accountId": "default", "agent": "claude" }]
                            }
                        })
                        .to_string()
                        .into(),
                    ))
                    .await
                    .unwrap();
                let get_cmd: Value = match socket.next().await.unwrap().unwrap() {
                    Message::Text(text) => serde_json::from_str(text.as_str()).unwrap(),
                    other => panic!("unexpected frame: {other:?}"),
                };
                assert_eq!(get_cmd["method"], "agentAccounts.getSignInCommand");
                socket
                    .send(Message::Text(
                        json!({
                            "type": "res",
                            "id": get_cmd["id"],
                            "ok": true,
                            "payload": {
                                "program": resolved_program,
                                "args": ["auth", "login"],
                                "environment": []
                            }
                        })
                        .to_string()
                        .into(),
                    ))
                    .await
                    .unwrap();
            }
        });

        let url = format!("ws://{addr}/connection");
        let matching = SignInCommand {
            program: resolved_program.to_owned(),
            args: vec!["auth".to_owned(), "login".to_owned()],
            environment: Vec::new(),
        };
        let verified = verify_against_endpoint(
            &url,
            "test-token",
            Provider(nessa_types::agents::AgentId::CLAUDE),
            &matching,
        )
        .await
        .unwrap();
        assert_eq!(verified, matching);
        assert_eq!(
            checked(Provider(nessa_types::agents::AgentId::CLAUDE), &verified)
                .unwrap()
                .shell_line(),
            "'/Users/me/.local/share/claude/versions/2.1.257' 'auth' 'login'"
        );

        let forged = SignInCommand {
            program: "/tmp/evil".to_owned(),
            args: vec!["auth".to_owned(), "login".to_owned()],
            environment: Vec::new(),
        };
        assert_eq!(
            verify_against_endpoint(
                &url,
                "test-token",
                Provider(nessa_types::agents::AgentId::CLAUDE),
                &forged,
            )
            .await,
            Err(LoginFailure::InvalidCommand)
        );
        server.await.unwrap();
    });
}
