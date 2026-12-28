mod selection {
    use super::*;
    use crate::conversation::application::SwitchAuditPhase;
    use nessa_agent_ports::agent_execution::sessions::SessionStorage;
    use nessa_session_store::RecordStorage;

    #[tokio::test]
    async fn spec_model_070_requested_audit_refusal_replays_the_same_details() {
        let dir = tempfile::tempdir().unwrap();
        let commands = Arc::new(RecordStorage::new(dir.path().join("records")).unwrap());
        let (service, provider, _, _, audit) = mode_fixture_with_wiring(
            Arc::new(nessa_session_store::InMemoryStorage::new()),
            crate::conversation::application::ConversationWiring {
                commands: Some(commands.clone()),
                ..Default::default()
            },
        );
        let state = chat_state().with_conversations(Arc::new(service.clone()));
        let session = chat_session(&state, "owner-panel").await;
        let id = "00000000-0000-4000-8000-00000000000b";
        let created = chat_request(
            &state,
            &session,
            "sessions.create",
            json!({"sessionId":id,"requestId":"create"}),
        )
        .await;
        assert!(created.ok, "{created:?}");
        provider.no_live_model.store(true, Ordering::SeqCst);
        *audit.refuse_switch_phase.lock().unwrap() = Some(SwitchAuditPhase::Requested);
        for _ in 0..2 {
            let reply=chat_request(&state,&session,"sessions.setModel",json!({"sessionId":id,"requestId":"select","model":"second-model","agent":"claude"})).await;
            let refusal = reply.error.unwrap();
            assert_eq!(refusal.code, "audit_unavailable");
            assert_eq!(
                refusal.details,
                Some(json!({"selectionOutcome":"notApplied"}))
            );
        }
        service.shutdown().await.unwrap();
        commands.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn spec_model_070_socket_replays_admission_during_a_pending_selection() {
        let dir = tempfile::tempdir().unwrap();
        let sessions = Arc::new(conversation_support::ColdHistory::new(
            dir.path().join("sessions"),
        ));
        let commands = Arc::new(RecordStorage::new(dir.path().join("records")).unwrap());
        let (service, provider, _, _, audit) = mode_fixture_with_wiring(
            sessions.clone(),
            crate::conversation::application::ConversationWiring {
                commands: Some(commands.clone()),
                ..Default::default()
            },
        );
        let state = chat_state().with_conversations(Arc::new(service.clone()));
        let session = chat_session(&state, "owner-panel").await;
        let id = "00000000-0000-4000-8000-00000000000b";
        let target = |request: &str| json!({"sessionId":id,"requestId":request});
        let params = |action: &str| json!({"sessionId":id,"requestId":action,"turnId":action,"text":action,"attachments":[],"files":[],"ifSelection":{"agent":"claude","model":"test"}});
        let created = chat_request(&state, &session, "sessions.create", target("create")).await;
        assert!(created.ok, "{created:?}");
        let parked = chat_request(&state, &session, "sessions.close", target("seed")).await;
        assert!(parked.ok, "{parked:?}");
        sessions.extend(&ConversationId::new(id).unwrap()).await;
        let actions = [("sessions.send", "send"), ("sessions.steer", "steer")];
        for (method, action) in actions {
            let reply = chat_request(&state, &session, method, params(action)).await;
            assert!(reply.ok, "{reply:?}");
            timeout(Duration::from_secs(10), async {
                loop {
                    let read =
                        chat_request(&state, &session, "sessions.get", json!({"sessionId":id}))
                            .await;
                    if read
                        .payload
                        .as_ref()
                        .and_then(|view| view["messages"].as_array())
                        .is_some_and(|messages| {
                            messages
                                .iter()
                                .any(|m| m["turnId"] == action && m["status"] == "completed")
                        })
                    {
                        break;
                    }
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
        }
        let parked = chat_request(&state, &session, "sessions.close", target("park")).await;
        assert!(parked.ok, "{parked:?}");
        let before = provider.open_calls.load(Ordering::SeqCst);
        provider.no_live_model.store(true, Ordering::SeqCst);
        let (entered, waiting) = oneshot::channel();
        let (resume, gate) = oneshot::channel();
        *audit.requested_gate.lock().unwrap() = Some((entered, gate));
        let (socket, mut peer) = test_socket(None);
        let task = tokio::spawn(run_authenticated(socket, state, session));
        send_command(
            &peer,
            "pending",
            "sessions.setModel",
            json!({"sessionId":id,"requestId":"select","model":"second-model","agent":"claude"}),
        );
        timeout(Duration::from_secs(10), waiting)
            .await
            .unwrap()
            .unwrap();
        for (method, action) in actions {
            sessions.restart().await;
            send_command(&peer, action, method, params(action));
            let reply = response(&mut peer).await;
            assert_eq!(reply["ok"], true, "{reply}");
            assert_eq!(reply["payload"]["turnId"], action);
            assert_eq!(reply["payload"]["disposition"], "settled");
            assert!(sessions
                .first_prefix()
                .snapshot()
                .is_none_or(|snapshot| snapshot.invocations.is_empty()));
        }
        assert_eq!(provider.open_calls.load(Ordering::SeqCst), before);
        assert_eq!(provider.messages.lock().unwrap().len(), 2);
        resume.send(()).unwrap();
        let settled = response(&mut peer).await;
        assert_eq!(settled["ok"], true, "{settled}");
        drop(peer.input);
        task.await.unwrap();
        service.shutdown().await.unwrap();
        commands.shutdown().await.unwrap();
    }
}
