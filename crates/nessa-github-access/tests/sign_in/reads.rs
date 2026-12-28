use super::*;

#[tokio::test]
async fn repository_reads_use_only_the_current_connected_sign_in() {
    use nessa_github_access::GithubReadError;

    let fixture = Fixture::new();
    let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let connections = fixture.connections().await;
    assert_eq!(
        connections
            .read_repository(&repository, GithubReadKind::Repository, never_stopped())
            .await,
        Err(GithubReadError::NotConnected)
    );
    assert!(fixture.github.reads.lock().unwrap().is_empty());

    let connections = signed_in(&fixture).await;
    *fixture.github.read_answer.lock().unwrap() =
        Ok(serde_json::json!({"full_name":"nessalabs/nessa-agent"}));
    assert_eq!(
        connections
            .read_repository(&repository, GithubReadKind::Repository, never_stopped())
            .await,
        Ok(serde_json::json!({"full_name":"nessalabs/nessa-agent"}))
    );
    assert_eq!(
        *fixture.github.reads.lock().unwrap(),
        [(
            token("ghu_kept"),
            repository.clone(),
            GithubReadKind::Repository
        )]
    );

    connections.disconnect(caller("panel")).await.unwrap();
    assert_eq!(
        connections
            .read_repository(&repository, GithubReadKind::Repository, never_stopped())
            .await,
        Err(GithubReadError::NotConnected)
    );
    assert_eq!(fixture.github.reads.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn disconnect_waits_for_a_read_and_later_reads_see_signed_out() {
    use nessa_github_access::GithubReadError;

    let fixture = Fixture::new();
    let connections = Arc::new(signed_in(&fixture).await);
    let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let release = Arc::new(Notify::new());
    *fixture.github.hold_reads.lock().unwrap() = Some(release.clone());
    *fixture.github.read_answer.lock().unwrap() = Ok(serde_json::json!({"id":1}));

    let reader = {
        let connections = connections.clone();
        let repository = repository.clone();
        tokio::spawn(async move {
            connections
                .read_repository(&repository, GithubReadKind::Repository, never_stopped())
                .await
        })
    };
    fixture.github.read_started.notified().await;
    let disconnect = {
        let connections = connections.clone();
        tokio::spawn(async move { connections.disconnect(caller("panel")).await })
    };
    tokio::task::yield_now().await;
    assert!(!disconnect.is_finished());
    assert!(fixture.store.held.lock().unwrap().is_some());

    release.notify_one();
    assert_eq!(reader.await.unwrap(), Ok(serde_json::json!({"id":1})));
    assert_eq!(disconnect.await.unwrap(), Ok(signed_out(None)));
    assert_eq!(
        connections
            .read_repository(&repository, GithubReadKind::Repository, never_stopped())
            .await,
        Err(GithubReadError::NotConnected)
    );
    assert_eq!(fixture.github.reads.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn cancelled_repository_reads_do_not_dispatch() {
    for closed in [false, true] {
        let fixture = Fixture::new();
        let connections = signed_in(&fixture).await;
        let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
        let (stop, signal) = tokio::sync::watch::channel(false);
        if closed {
            drop(stop);
        } else {
            stop.send_replace(true);
        }
        assert_eq!(
            connections
                .read_repository(&repository, GithubReadKind::Repository, signal)
                .await,
            Err(GithubReadError::Cancelled)
        );
        assert!(fixture.github.reads.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn cancelled_queued_read_does_not_delay_disconnect() {
    let fixture = Fixture::new();
    let connections = signed_in(&fixture).await;
    let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let release = Arc::new(Notify::new());
    *fixture.github.hold_reads.lock().unwrap() = Some(release.clone());
    let first =
        connections.read_repository(&repository, GithubReadKind::Repository, never_stopped());
    tokio::pin!(first);
    assert!(futures_util::poll!(&mut first).is_pending());
    let disconnect = connections.disconnect(caller("panel"));
    tokio::pin!(disconnect);
    assert!(futures_util::poll!(&mut disconnect).is_pending());
    let (stop, signal) = tokio::sync::watch::channel(false);
    let queued = connections.read_repository(&repository, GithubReadKind::Issue(1), signal);
    tokio::pin!(queued);
    assert!(futures_util::poll!(&mut queued).is_pending());
    stop.send_replace(true);
    assert_eq!(
        futures_util::poll!(&mut queued),
        std::task::Poll::Ready(Err(GithubReadError::Cancelled))
    );
    assert_eq!(fixture.github.reads.lock().unwrap().len(), 1);
    release.notify_one();
    let _ = first.await;
    assert_eq!(disconnect.await, Ok(signed_out(None)));
    assert_eq!(fixture.github.reads.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn cancelled_in_flight_read_releases_disconnect() {
    let fixture = Fixture::new();
    let connections = signed_in(&fixture).await;
    let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    *fixture.github.hold_reads.lock().unwrap() = Some(Arc::new(Notify::new()));
    let (stop, signal) = tokio::sync::watch::channel(false);
    let read = connections.read_repository(&repository, GithubReadKind::PullRequest(2), signal);
    tokio::pin!(read);
    assert!(futures_util::poll!(&mut read).is_pending());
    let disconnect = connections.disconnect(caller("panel"));
    tokio::pin!(disconnect);
    assert!(futures_util::poll!(&mut disconnect).is_pending());
    stop.send_replace(true);
    assert_eq!(
        futures_util::poll!(&mut read),
        std::task::Poll::Ready(Err(GithubReadError::Cancelled))
    );
    assert_eq!(disconnect.await, Ok(signed_out(None)));
    assert!(fixture.store.held.lock().unwrap().is_none());
    assert_eq!(fixture.github.reads.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn queued_read_cannot_borrow_a_new_vault_generation() {
    let fixture = Fixture::new();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("old"),
        refresh_token: None,
    });
    let access = Arc::new(ChangingVault(std::sync::atomic::AtomicU64::new(1)));
    let connections = GithubConnections::load(
        fixture.github.clone(),
        access.clone(),
        fixture.store.clone(),
        fixture.audit.clone(),
        fixture.timer.clone(),
        Arc::new(RunTasks),
    )
    .await;
    let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let release = Arc::new(Notify::new());
    *fixture.github.hold_reads.lock().unwrap() = Some(release.clone());
    let first =
        connections.read_repository(&repository, GithubReadKind::Repository, never_stopped());
    tokio::pin!(first);
    assert!(futures_util::poll!(&mut first).is_pending());
    let queued =
        connections.read_repository(&repository, GithubReadKind::Issue(1), never_stopped());
    tokio::pin!(queued);
    assert!(futures_util::poll!(&mut queued).is_pending());
    access.0.store(2, std::sync::atomic::Ordering::SeqCst);
    connections.clear_locked().unwrap();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("new"),
        refresh_token: None,
    });
    connections.restore().await.unwrap();
    release.notify_waiters();
    assert_eq!(first.await, Err(GithubReadError::NotConnected));
    assert_eq!(queued.await, Err(GithubReadError::NotConnected));
    assert_eq!(connections.token(), Some(token("new")));
}

#[tokio::test]
async fn old_read_does_not_block_a_new_generation() {
    let fixture = Fixture::new();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("old"),
        refresh_token: None,
    });
    let access = Arc::new(ChangingVault(std::sync::atomic::AtomicU64::new(1)));
    let connections = GithubConnections::load(
        fixture.github.clone(),
        access.clone(),
        fixture.store.clone(),
        fixture.audit.clone(),
        fixture.timer.clone(),
        Arc::new(RunTasks),
    )
    .await;
    let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let release = Arc::new(Notify::new());
    *fixture.github.hold_reads.lock().unwrap() = Some(release.clone());
    let old = connections.read_repository(&repository, GithubReadKind::Repository, never_stopped());
    tokio::pin!(old);
    assert!(futures_util::poll!(&mut old).is_pending());
    access.0.store(2, std::sync::atomic::Ordering::SeqCst);
    connections.clear_locked().unwrap();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("new"),
        refresh_token: None,
    });
    connections.restore().await.unwrap();
    *fixture.github.hold_reads.lock().unwrap() = None;
    *fixture.github.read_answer.lock().unwrap() = Ok(serde_json::json!({"id":42}));
    assert_eq!(
        connections
            .read_repository(&repository, GithubReadKind::Issue(1), never_stopped())
            .await,
        Ok(serde_json::json!({"id":42}))
    );
    release.notify_one();
    assert_eq!(old.await, Err(GithubReadError::NotConnected));
    assert_eq!(connections.token(), Some(token("new")));
    assert_eq!(fixture.github.reads.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn cancellation_wins_when_the_adapter_answer_is_also_ready() {
    for kind in [
        GithubReadKind::Repository,
        GithubReadKind::Issue(1),
        GithubReadKind::PullRequest(2),
    ] {
        let fixture = Fixture::new();
        let connections = signed_in(&fixture).await;
        let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
        let release = Arc::new(Notify::new());
        *fixture.github.hold_reads.lock().unwrap() = Some(release.clone());
        *fixture.github.read_answer.lock().unwrap() = Ok(serde_json::json!({"id":1}));
        let (stop, signal) = tokio::sync::watch::channel(false);
        let read = connections.read_repository(&repository, kind, signal);
        tokio::pin!(read);
        assert!(futures_util::poll!(&mut read).is_pending());
        let disconnect = connections.disconnect(caller("panel"));
        tokio::pin!(disconnect);
        assert!(futures_util::poll!(&mut disconnect).is_pending());
        release.notify_one();
        stop.send_replace(true);
        assert_eq!(read.await, Err(GithubReadError::Cancelled));
        assert_eq!(disconnect.await, Ok(signed_out(None)));
        assert_eq!(fixture.github.reads.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn a_rate_limit_holds_every_later_read_back_without_asking_github() {
    use nessa_github::application::GithubReadFailure;
    use nessa_github_access::GithubReadError;

    let fixture = Fixture::new();
    let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let connections = signed_in(&fixture).await;
    *fixture.github.read_answer.lock().unwrap() = Err(GithubReadFailure::RateLimited);
    let limited = Err(GithubReadError::Api(GithubReadFailure::RateLimited));
    assert_eq!(
        connections
            .read_repository(&repository, GithubReadKind::Repository, never_stopped())
            .await,
        limited
    );
    *fixture.github.read_answer.lock().unwrap() = Ok(serde_json::json!({"id": 1}));
    assert_eq!(
        connections
            .read_dated(&repository, GithubReadKind::Issue(7), never_stopped())
            .await
            .map(|read| read.value),
        limited
    );
    assert_eq!(fixture.github.reads.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_successful_answer_spends_the_budget_and_its_etag_is_sent_back() {
    use nessa_github::application::{GithubAnswerMeta, GithubReadFailure};
    use nessa_github_access::GithubReadError;

    let fixture = Fixture::new();
    let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let connections = signed_in(&fixture).await;
    *fixture.github.read_answer.lock().unwrap() = Ok(serde_json::json!({"id": 1}));
    *fixture.github.read_meta.lock().unwrap() = GithubAnswerMeta {
        etag: Some("\"v1\"".into()),
        ..GithubAnswerMeta::default()
    };
    let read =
        || connections.read_repository(&repository, GithubReadKind::Issue(7), never_stopped());
    assert_eq!(read().await, Ok(serde_json::json!({"id": 1})));
    *fixture.github.read_answer.lock().unwrap() = Ok(serde_json::json!({"id": 2}));
    assert_eq!(read().await, Ok(serde_json::json!({"id": 1})));
    assert_eq!(
        *fixture.github.sent_etags.lock().unwrap(),
        [None, Some("\"v1\"".to_owned())]
    );

    *fixture.github.read_meta.lock().unwrap() = GithubAnswerMeta {
        date: Some(1_000),
        reset: Some(1_120),
        remaining: Some(0),
        ..GithubAnswerMeta::default()
    };
    assert_eq!(read().await, Ok(serde_json::json!({"id": 2})));
    assert_eq!(
        read().await,
        Err(GithubReadError::Api(GithubReadFailure::RateLimited))
    );
    assert_eq!(fixture.github.reads.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn unauthorized_read_refreshes_once_persists_and_retries() {
    use nessa_github::application::{GithubReadFailure, RefreshedTokens};

    let fixture = Fixture::new();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("ghu_expired"),
        refresh_token: Some(token("ghr_old")),
    });
    fixture.github.read_answers.lock().unwrap().extend([
        Err(GithubReadFailure::Unauthorized),
        Ok(serde_json::json!({"number": 7})),
    ]);
    fixture
        .github
        .refreshes
        .lock()
        .unwrap()
        .push_back(Ok(RefreshedTokens {
            token: token("ghu_fresh"),
            refresh_token: Some(token("ghr_fresh")),
        }));
    let connections = fixture.connections().await;
    let repo = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let run = nessa_telemetry::Run::here();
    let value = run
        .carry(connections.read_repository(&repo, GithubReadKind::Issue(7), never_stopped()))
        .await
        .unwrap();
    assert_eq!(value, serde_json::json!({"number": 7}));
    assert_eq!(*fixture.github.refresh_calls.lock().unwrap(), 1);
    let stored = fixture.store.held.lock().unwrap().clone().unwrap();
    assert_eq!(stored.token, token("ghu_fresh"));
    assert_eq!(stored.refresh_token, Some(token("ghr_fresh")));
    assert_eq!(*fixture.store.saved_in.lock().unwrap(), Some(run.id()));
}

#[tokio::test]
async fn forbidden_read_does_not_refresh_token() {
    use nessa_github::application::GithubReadFailure;
    use nessa_github_access::GithubReadError;

    let fixture = Fixture::new();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("ghu_valid"),
        refresh_token: Some(token("ghr_valid")),
    });
    *fixture.github.read_answer.lock().unwrap() = Err(GithubReadFailure::Forbidden);
    let connections = fixture.connections().await;
    let repo = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    assert_eq!(
        connections
            .read_repository(&repo, GithubReadKind::Issue(9), never_stopped())
            .await,
        Err(GithubReadError::Api(GithubReadFailure::Forbidden))
    );
    assert_eq!(*fixture.github.refresh_calls.lock().unwrap(), 0);
}

#[tokio::test]
async fn cancelled_read_during_refresh_returns_cancelled_and_preserves_rotation() {
    use nessa_github::application::{GithubReadFailure, RefreshedTokens};
    use nessa_github_access::GithubReadError;

    let fixture = Fixture::new();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("ghu_expired"),
        refresh_token: Some(token("ghr_old")),
    });
    fixture.github.read_answers.lock().unwrap().extend([
        Err(GithubReadFailure::Unauthorized),
        Err(GithubReadFailure::Unauthorized),
        Ok(serde_json::json!({"number": 11})),
    ]);
    fixture
        .github
        .refreshes
        .lock()
        .unwrap()
        .push_back(Ok(RefreshedTokens {
            token: token("ghu_rotated"),
            refresh_token: Some(token("ghr_rotated")),
        }));
    let hold_refresh = Arc::new(Notify::new());
    *fixture.github.hold_refresh.lock().unwrap() = Some(hold_refresh.clone());
    let connections = Arc::new(fixture.connections().await);
    let repo = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let read_task = {
        let connections = connections.clone();
        let repo = repo.clone();
        tokio::spawn(async move {
            connections
                .read_repository(&repo, GithubReadKind::Issue(11), stop_rx)
                .await
        })
    };
    fixture.github.refresh_started.notified().await;
    let _ = stop_tx.send(true);
    let result = tokio::time::timeout(Duration::from_secs(2), read_task)
        .await
        .expect("cancelled read should not wait for refresh")
        .unwrap();
    assert_eq!(result, Err(GithubReadError::Cancelled));

    hold_refresh.notify_waiters();
    let next = connections
        .read_repository(&repo, GithubReadKind::Issue(11), never_stopped())
        .await
        .unwrap();
    assert_eq!(next, serde_json::json!({"number": 11}));
    assert_eq!(*fixture.github.refresh_calls.lock().unwrap(), 1);
    let stored = fixture.store.held.lock().unwrap().clone().unwrap();
    assert_eq!(stored.token, token("ghu_rotated"));
    assert_eq!(stored.refresh_token, Some(token("ghr_rotated")));
}

#[tokio::test]
async fn cancelled_read_followed_by_disconnect_does_not_resurrect_token_in_vault() {
    use nessa_github::application::{GithubReadFailure, RefreshedTokens};
    use nessa_github_access::GithubReadError;

    let fixture = Fixture::new();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("ghu_expired"),
        refresh_token: Some(token("ghr_old")),
    });
    *fixture.github.read_answer.lock().unwrap() = Err(GithubReadFailure::Unauthorized);
    fixture
        .github
        .refreshes
        .lock()
        .unwrap()
        .push_back(Ok(RefreshedTokens {
            token: token("ghu_rotated"),
            refresh_token: Some(token("ghr_rotated")),
        }));
    let hold_refresh = Arc::new(Notify::new());
    *fixture.github.hold_refresh.lock().unwrap() = Some(hold_refresh.clone());
    let connections = Arc::new(fixture.connections().await);
    let repo = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let read_task = {
        let connections = connections.clone();
        tokio::spawn(async move {
            connections
                .read_repository(&repo, GithubReadKind::Issue(12), stop_rx)
                .await
        })
    };
    fixture.github.refresh_started.notified().await;
    let _ = stop_tx.send(true);
    let result = tokio::time::timeout(Duration::from_secs(2), read_task)
        .await
        .expect("cancelled read should not wait for refresh")
        .unwrap();
    assert_eq!(result, Err(GithubReadError::Cancelled));

    let disconnected = tokio::time::timeout(
        Duration::from_secs(2),
        connections.disconnect(caller("panel")),
    )
    .await
    .expect("disconnect should not wait on refresh network IO")
    .unwrap();
    assert!(matches!(disconnected, GithubStatus::SignedOut { .. }));
    assert_eq!(*fixture.store.held.lock().unwrap(), None);

    hold_refresh.notify_waiters();
    tokio::task::yield_now().await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_eq!(*fixture.store.held.lock().unwrap(), None);
}

#[tokio::test]
async fn disconnect_during_refresh_prevents_retry_with_departed_or_replacement_token() {
    use nessa_github::application::{GithubReadFailure, RefreshedTokens};
    use nessa_github_access::GithubReadError;

    let fixture = Fixture::new();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("ghu_expired"),
        refresh_token: Some(token("ghr_old")),
    });
    *fixture.github.read_answer.lock().unwrap() = Err(GithubReadFailure::Unauthorized);
    fixture
        .github
        .refreshes
        .lock()
        .unwrap()
        .push_back(Ok(RefreshedTokens {
            token: token("ghu_rotated"),
            refresh_token: Some(token("ghr_rotated")),
        }));
    let hold_refresh = Arc::new(Notify::new());
    *fixture.github.hold_refresh.lock().unwrap() = Some(hold_refresh.clone());
    let connections = Arc::new(fixture.connections().await);
    let repo = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let read_task = {
        let connections = connections.clone();
        tokio::spawn(async move {
            connections
                .read_repository(&repo, GithubReadKind::Issue(13), never_stopped())
                .await
        })
    };
    fixture.github.refresh_started.notified().await;
    connections.disconnect(caller("panel")).await.unwrap();
    hold_refresh.notify_waiters();
    let result = tokio::time::timeout(Duration::from_secs(2), read_task)
        .await
        .expect("read should finish after disconnect and refresh release")
        .unwrap();
    assert_eq!(result, Err(GithubReadError::NotConnected));
    assert_eq!(fixture.github.reads.lock().unwrap().len(), 1);
    assert_eq!(*fixture.store.held.lock().unwrap(), None);
}

#[tokio::test]
async fn replacement_sign_in_during_refresh_prevents_cross_account_retry_and_overwrite() {
    use nessa_github::application::{GithubReadFailure, PollAnswer, RefreshedTokens};
    use nessa_github_access::GithubReadError;

    let fixture = Fixture::new();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("ghu_expired"),
        refresh_token: Some(token("ghr_old")),
    });
    *fixture.github.read_answer.lock().unwrap() = Err(GithubReadFailure::Unauthorized);
    fixture
        .github
        .refreshes
        .lock()
        .unwrap()
        .push_back(Ok(RefreshedTokens {
            token: token("ghu_rotated"),
            refresh_token: Some(token("ghr_rotated")),
        }));
    let hold_refresh = Arc::new(Notify::new());
    *fixture.github.hold_refresh.lock().unwrap() = Some(hold_refresh.clone());
    let connections = Arc::new(fixture.connections().await);
    let repo = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
    let read_task = {
        let connections = connections.clone();
        tokio::spawn(async move {
            connections
                .read_repository(&repo, GithubReadKind::Issue(14), never_stopped())
                .await
        })
    };
    fixture.github.refresh_started.notified().await;

    connections.disconnect(caller("panel")).await.unwrap();
    let replacement = GithubAccount {
        id: 99,
        login: "replacement".into(),
    };
    fixture
        .github
        .accounts
        .lock()
        .unwrap()
        .push_back(Ok(replacement.clone()));
    fixture
        .github
        .answer([Ok(PollAnswer::Granted(token("ghu_replacement")))]);
    connections.connect(caller("panel")).await.unwrap();
    assert_eq!(fixture.next_poll().await, INTERVAL);
    fixture
        .settled(&connections, |status| {
            matches!(status, GithubStatus::Connected { .. })
        })
        .await;

    hold_refresh.notify_waiters();
    let result = tokio::time::timeout(Duration::from_secs(2), read_task)
        .await
        .expect("read should finish after replacement sign-in and refresh release")
        .unwrap();
    assert_eq!(result, Err(GithubReadError::NotConnected));
    assert_eq!(fixture.github.reads.lock().unwrap().len(), 1);
    assert_eq!(
        *fixture.store.held.lock().unwrap(),
        Some(GithubSignIn {
            account: replacement,
            token: token("ghu_replacement"),
            refresh_token: None,
        })
    );
}

#[tokio::test]
async fn spec_workarea_048_a_merge_is_never_put_to_github_by_another_sign_in() {
    use nessa_github::application::PollAnswer;
    use nessa_github::domain::{CommitSha, MergeMethod, PullMerge};
    use nessa_github_access::{GithubChangeError, GithubNotChanged, GithubReadError};

    let fixture = Fixture::new();
    *fixture.store.held.lock().unwrap() = Some(GithubSignIn {
        account: octo(),
        token: token("ghu_first"),
        refresh_token: None,
    });
    let hold = Arc::new(Notify::new());
    *fixture.audit.hold_change.lock().unwrap() = Some(hold.clone());
    let connections = Arc::new(fixture.connections().await);
    let merging = {
        let connections = connections.clone();
        tokio::spawn(async move {
            let merge = PullMerge {
                number: 8,
                head: CommitSha::parse(&"a".repeat(40)).unwrap(),
                method: MergeMethod::Squash,
            };
            let repository = GithubRepository::new("nessalabs", "nessa-agent").unwrap();
            connections
                .merge_pull(caller("phone"), "tap".into(), repository, merge)
                .await
        })
    };
    fixture.audit.change_started.notified().await;
    connections.disconnect(caller("panel")).await.unwrap();
    let replacement = GithubAccount {
        id: 99,
        login: "replacement".into(),
    };
    let accounts = &fixture.github.accounts;
    accounts.lock().unwrap().push_back(Ok(replacement));
    let granted = PollAnswer::Granted(token("ghu_replacement"));
    fixture.github.answer([Ok(granted)]);
    connections.connect(caller("panel")).await.unwrap();
    assert_eq!(fixture.next_poll().await, INTERVAL);
    fixture
        .settled(&connections, |status| {
            matches!(status, GithubStatus::Connected { .. })
        })
        .await;
    *fixture.audit.hold_change.lock().unwrap() = None;
    hold.notify_waiters();
    let merged = tokio::time::timeout(Duration::from_secs(2), merging).await;
    let refused = GithubNotChanged::Refused(GithubReadError::NotConnected);
    assert_eq!(
        merged.unwrap().unwrap(),
        Err(GithubChangeError::NotChanged(refused))
    );
}
