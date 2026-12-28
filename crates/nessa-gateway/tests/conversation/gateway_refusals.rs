mod refusals {
    use super::*;
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    use nessa_agent_ports::agent_execution::sessions::{
        CommittedSession, SessionStorage, SessionStorageLease, StorageFuture,
    };
    use nessa_product_values::Applied;
    use nessa_session_store::InMemoryStorage;
    use std::sync::atomic::AtomicBool;

    #[derive(Default)]
    struct Forgetful {
        kept: InMemoryStorage,
        forgot: AtomicBool,
    }

    impl SessionStorage for Forgetful {
        fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
            self.kept.open(id)
        }
        fn open_existing(
            &self,
            id: SessionId,
        ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
            self.kept.open_existing(id)
        }
        fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
            if self.forgot.load(Ordering::SeqCst) {
                Box::pin(async { Ok(None) })
            } else {
                self.kept.read_committed(id)
            }
        }
        fn shutdown(&self) -> StorageFuture<'_, ()> {
            self.kept.shutdown()
        }
    }

    const CHAT: &str = "00000000-0000-4000-8000-00000000000c";

    fn message(request: &str) -> serde_json::Value {
        json!({"sessionId":CHAT,"requestId":request,"turnId":request,"text":"hello","attachments":[],"files":[]})
    }

    fn refusal(reply: ResponseFrame) -> (String, Applied) {
        let error = reply.error.expect("it is refused");
        (error.code, error.applied)
    }

    #[tokio::test]
    async fn spec_sessarea_016_an_accepted_send_that_cannot_be_described_may_have_happened() {
        let sessions = Arc::new(Forgetful::default());
        let (service, ..) = mode_fixture_with_wiring(
            sessions.clone(),
            crate::conversation::application::ConversationWiring {
                commands: Some(command_store()),
                ..Default::default()
            },
        );
        let state = chat_state().with_conversations(Arc::new(service.clone()));
        let owner = chat_session(&state, "owner-panel").await;
        let ask = |method: &'static str, params| chat_request(&state, &owner, method, params);

        assert_eq!(
            refusal(ask("sessions.send", message("early")).await),
            ("session_not_found".into(), Applied::No)
        );
        let created = json!({"sessionId":CHAT,"requestId":"create"});
        assert!(ask("sessions.create", created).await.ok);
        assert!(ask("sessions.send", message("turn")).await.ok);
        sessions.forgot.store(true, Ordering::SeqCst);
        assert_eq!(
            refusal(ask("sessions.send", message("turn")).await),
            ("session_not_found".into(), Applied::Unknown)
        );
        service.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn spec_sessarea_016_the_live_gateway_says_what_the_service_knows() {
        let (service, ..) = chat_fixture();
        service.disable_artifacts();
        let state = chat_state().with_conversations(Arc::new(service.clone()));
        let owner = chat_session(&state, "owner-panel").await;
        let ask = |method: &'static str, params| chat_request(&state, &owner, method, params);
        let create = |request: &str, agent: &str| json!({"sessionId":CHAT,"requestId":request,"agent":agent});

        assert_eq!(
            refusal(ask("sessions.create", create("codex", "codex")).await),
            ("agent_not_configured".into(), Applied::No)
        );
        assert!(ask("sessions.create", create("create", "claude")).await.ok);
        let target = |request: &str| json!({"sessionId":CHAT,"requestId":request});
        assert!(ask("sessions.delete", target("delete")).await.ok);
        let artifact = "0".repeat(32);
        for (method, more) in [
            (
                "artifacts.addComment",
                json!({"version": 1, "text": "late"}),
            ),
            (
                "artifacts.addReply",
                json!({"commentId": artifact, "text": "late"}),
            ),
            (
                "artifacts.resolveComment",
                json!({"commentId": artifact, "resolved": true}),
            ),
        ] {
            let mut params = target(method);
            params["artifactId"] = json!(artifact);
            params
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            assert_eq!(
                refusal(ask(method, params).await),
                ("session_not_found".into(), Applied::No),
                "{method}"
            );
        }
        for (method, params) in [
            ("sessions.send", message("late")),
            ("sessions.archive", target("archive")),
            ("sessions.close", target("close")),
            (
                "turns.stop",
                json!({"sessionId":CHAT,"requestId":"stop","turnId":"turn"}),
            ),
            (
                "sessions.setModel",
                json!({"sessionId":CHAT,"requestId":"model","model":"test"}),
            ),
            (
                "sessions.setApprovalMode",
                json!({"sessionId":CHAT,"requestId":"mode","mode":"ask"}),
            ),
        ] {
            assert_eq!(
                refusal(ask(method, params).await),
                ("session_deleted".into(), Applied::No),
                "{method}"
            );
        }
        service.shutdown().await.unwrap();
    }
}
