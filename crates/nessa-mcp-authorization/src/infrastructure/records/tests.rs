#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::{
    future::Future,
    io::{Read, Seek, SeekFrom, Write},
    sync::{atomic::Ordering, Arc},
};

use uuid::Uuid;

use super::FileRecords;
use crate::application::{AuthorizationRecords, RecordFailure, TokenMaterial};
use crate::domain::{Deletion, Publication, ServerAuth};

fn secret() -> TokenMaterial {
    TokenMaterial {
        access_token: "sekret-token".into(),
        refresh_token: Some("refresh-sekret".into()),
        generation: 3,
    }
}

fn records() -> (FileRecords, std::path::PathBuf) {
    let directory = std::env::temp_dir().join(format!("nessa-mcp-auth-{}", Uuid::new_v4()));
    (FileRecords::new(&directory), directory)
}

fn contains_token(directory: &std::path::Path, token: &str) -> bool {
    let mut pending = vec![directory.to_path_buf()];
    while let Some(path) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&path) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if bytes
                .windows(token.len())
                .any(|window| window == token.as_bytes())
            {
                return true;
            }
        }
    }
    false
}

#[test]
fn record_store_keeps_current_thread_heartbeat_running() {
    let (mut records, directory) = records();
    super::super::physical_tests::heartbeat(|gate| async move {
        Arc::get_mut(&mut records.state).unwrap().gate = Some(gate);
        let server = Uuid::new_v4();
        records
            .store(&ServerAuth::consent_needed(
                server,
                "docs",
                "https://mcp.example/mcp",
            ))
            .await
            .unwrap();
        Arc::get_mut(&mut records.state).unwrap().gate = None;
        assert!(records.load(server).await.unwrap().is_some());
    });
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn secret_store_keeps_current_thread_heartbeat_running() {
    let (mut records, directory) = records();
    super::super::physical_tests::heartbeat(|gate| async move {
        Arc::get_mut(&mut records.state).unwrap().gate = Some(gate);
        let server = Uuid::new_v4();
        assert_eq!(
            records.store_secret(server, &secret()).await,
            Ok(Publication::Acknowledged)
        );
        Arc::get_mut(&mut records.state).unwrap().gate = None;
        assert!(records.load_secret(server).await.unwrap() == Some(secret()));
    });
    let _ = std::fs::remove_dir_all(directory);
}

#[tokio::test]
async fn a_sealed_file_round_trips_and_never_stores_the_token_in_the_clear() {
    let (records, directory) = records();
    assert!(records.writer_available());
    let server = Uuid::new_v4();
    let secret = secret();
    assert_eq!(
        records.store_secret(server, &secret).await,
        Ok(Publication::Acknowledged)
    );
    let loaded = records.load_secret(server).await.unwrap().unwrap();
    assert_eq!(loaded.access_token, secret.access_token);
    assert_eq!(loaded.refresh_token, secret.refresh_token);
    assert_eq!(loaded.generation, secret.generation);
    assert!(!contains_token(&directory, "sekret-token"));
    assert!(!contains_token(&directory, "refresh-sekret"));
    #[cfg(unix)]
    {
        for name in ["key", &format!("{server}.seal")] {
            let mode = std::fs::metadata(directory.join("secrets").join(name))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o077, 0, "{name} is not user-only: {mode:o}");
        }
    }
    let facts = ServerAuth::consent_needed(server, "docs", "https://mcp.example/mcp");
    records.store(&facts).await.unwrap();
    let record_path = directory.join(format!("{server}.json"));
    let record = std::fs::read(&record_path).unwrap();
    assert!(!record
        .windows(b"sekret-token".len())
        .any(|window| window == b"sekret-token"));
    #[cfg(unix)]
    {
        let mode = std::fs::metadata(&record_path)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "the record is not user-only: {mode:o}");
    }
    assert_eq!(records.delete_secret(server).await, Ok(Deletion::Deleted));
    assert_eq!(records.load_secret(server).await, Ok(None));
    let _ = std::fs::remove_dir_all(&directory);
}

#[tokio::test]
async fn a_tampered_seal_is_unavailable_and_not_a_token() {
    let (records, directory) = records();
    let server = Uuid::new_v4();
    records.store_secret(server, &secret()).await.unwrap();
    let path = directory.join("secrets").join(format!("{server}.seal"));
    let mut file =
        nessa_local_storage::open(&path, nessa_local_storage::OpenMode::ReadWrite).unwrap();
    let mut byte = [0_u8; 1];
    file.read_exact(&mut byte).unwrap();
    byte[0] ^= 0xff;
    file.seek(SeekFrom::Start(0)).unwrap();
    file.write_all(&byte).unwrap();
    assert_eq!(
        records.load_secret(server).await,
        Err(RecordFailure::Unavailable)
    );
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn aead_seal_rejects_short_inputs_bad_keys_and_tag_flips() {
    let key = [0x42_u8; 32];
    let plain = b"oauth-access-token";
    let sealed = super::seal(&key, plain).expect("seal succeeds");
    assert_eq!(
        sealed.len(),
        super::SEAL_V2_MAGIC.len() + 12 + plain.len() + 16
    );
    assert_eq!(
        super::unseal(&key, &sealed).as_deref(),
        Some(plain.as_slice())
    );

    let mut flipped_tag = sealed.clone();
    *flipped_tag.last_mut().unwrap() ^= 0x01;
    assert_eq!(super::unseal(&key, &flipped_tag), None);

    assert_eq!(super::unseal(&key, &sealed[..27]), None);

    assert_eq!(
        super::seal(&[0_u8; 16], plain),
        Err(RecordFailure::Unavailable)
    );
    assert_eq!(super::unseal(&[0_u8; 16], &sealed), None);
}
#[test]
fn record_load_keeps_current_thread_heartbeat_running() {
    let (mut records, directory) = records();
    super::super::physical_tests::heartbeat(|gate| async move {
        let server = Uuid::new_v4();
        records
            .store(&ServerAuth::consent_needed(
                server,
                "docs",
                "https://mcp.example/mcp",
            ))
            .await
            .unwrap();
        Arc::get_mut(&mut records.state).unwrap().gate = Some(gate);
        assert!(records.load(server).await.unwrap().is_some());
    });
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn secret_load_keeps_current_thread_heartbeat_running() {
    let (mut records, directory) = records();
    super::super::physical_tests::heartbeat(|gate| async move {
        let server = Uuid::new_v4();
        records.store_secret(server, &secret()).await.unwrap();
        Arc::get_mut(&mut records.state).unwrap().gate = Some(gate);
        assert!(records.load_secret(server).await.unwrap() == Some(secret()));
    });
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn secret_delete_keeps_current_thread_heartbeat_running() {
    let (mut records, directory) = records();
    super::super::physical_tests::heartbeat(|gate| async move {
        let server = Uuid::new_v4();
        records.store_secret(server, &secret()).await.unwrap();
        Arc::get_mut(&mut records.state).unwrap().gate = Some(gate);
        assert_eq!(records.delete_secret(server).await, Ok(Deletion::Deleted));
    });
    let _ = std::fs::remove_dir_all(directory);
}

#[tokio::test]
async fn canceled_secret_store_excludes_delete_and_load() {
    let (records, directory) = records();
    let records = Arc::new(records);
    let server = Uuid::new_v4();
    let probe = records.probe.clone();
    let (gate, watchdog) = super::super::physical_tests::hold(probe.clone());
    *probe.before.lock().unwrap() = Some(gate);
    let first = records.clone();
    let caller = tokio::spawn(async move { first.store_secret(server, &secret()).await });
    super::super::physical_tests::reached(&probe.started, 1).await;
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    let waiting = records.clone();
    let canceled = tokio::spawn(async move { waiting.load_secret(server).await });
    tokio::task::yield_now().await;
    canceled.abort();
    assert!(canceled.await.unwrap_err().is_cancelled());
    let later = records.clone();
    let deletion = tokio::spawn(async move { later.delete_secret(server).await });
    let recovery = records.clone();
    let load = tokio::spawn(async move { recovery.load_secret(server).await });
    assert_eq!(deletion.await.unwrap(), Ok(Deletion::Deleted));
    assert!(load.await.unwrap().unwrap().is_none());
    assert_eq!(watchdog.join().unwrap(), (1, 1, 0));
    assert!(records.load_secret(server).await.unwrap().is_none());
    let _ = std::fs::remove_dir_all(directory);
}

#[tokio::test]
async fn canceled_delete_excludes_replacement() {
    let (records, directory) = records();
    let records = Arc::new(records);
    let server = Uuid::new_v4();
    records.store_secret(server, &secret()).await.unwrap();
    let probe = records.probe.clone();
    let (gate, watchdog) = super::super::physical_tests::hold(probe.clone());
    *probe.before.lock().unwrap() = Some(gate);
    let first = records.clone();
    let caller = tokio::spawn(async move { first.delete_secret(server).await });
    super::super::physical_tests::reached(&probe.started, 2).await;
    caller.abort();
    let _ = caller.await;
    let mut replacement = secret();
    replacement.access_token = "replacement-token".into();
    assert_eq!(
        records.store_secret(server, &replacement).await,
        Ok(Publication::Acknowledged)
    );
    assert_eq!(watchdog.join().unwrap(), (2, 2, 1));
    assert_eq!(probe.inputs_at_release.load(Ordering::SeqCst), 2);
    assert!(records.load_secret(server).await.unwrap() == Some(replacement));
    let _ = std::fs::remove_dir_all(directory);
}

#[tokio::test]
async fn worker_input_drop_keeps_slot() {
    let (records, directory) = records();
    let records = Arc::new(records);
    let server = Uuid::new_v4();
    let probe = records.probe.clone();
    let (gate, watchdog) = super::super::physical_tests::hold(probe.clone());
    *probe.input_drop.lock().unwrap() = Some(gate);
    let first = records.clone();
    let caller = tokio::spawn(async move { first.store_secret(server, &secret()).await });
    super::super::physical_tests::reached(&probe.started, 1).await;
    caller.abort();
    let _ = caller.await;
    assert_eq!(records.delete_secret(server).await, Ok(Deletion::Deleted));
    assert_eq!(watchdog.join().unwrap(), (1, 1, 0));
    let _ = std::fs::remove_dir_all(directory);
}

#[tokio::test]
async fn interrupted_record_operations_are_unavailable_or_unknown() {
    let (records, directory) = records();
    let server = Uuid::new_v4();
    let auth = ServerAuth::consent_needed(server, "docs", "https://mcp.example/mcp");
    records.probe.panic_before.store(true, Ordering::SeqCst);
    assert!(matches!(
        records.load(server).await,
        Err(RecordFailure::Unavailable)
    ));
    records.probe.panic_before.store(true, Ordering::SeqCst);
    assert!(records.load_secret(server).await == Err(RecordFailure::Unavailable));
    records.probe.panic_after.store(true, Ordering::SeqCst);
    assert_eq!(records.store(&auth).await, Err(RecordFailure::Unavailable));
    assert!(records.load(server).await.unwrap().is_some());
    records.probe.panic_after.store(true, Ordering::SeqCst);
    assert_eq!(
        records.store_secret(server, &secret()).await,
        Ok(Publication::Unknown)
    );
    assert!(records.load_secret(server).await.unwrap() == Some(secret()));
    records.probe.panic_after.store(true, Ordering::SeqCst);
    assert_eq!(records.delete_secret(server).await, Ok(Deletion::Unknown));
    assert!(records.load_secret(server).await.unwrap().is_none());
    let _ = std::fs::remove_dir_all(directory);
}

#[tokio::test]
async fn independent_instances_progress() {
    let (first, directory) = records();
    let (second, other_directory) = records();
    let first = Arc::new(first);
    let probe = first.probe.clone();
    let (gate, release, watchdog) =
        super::super::physical_tests::hold_until_released(probe.clone());
    *probe.before.lock().unwrap() = Some(gate);
    let worker = first.clone();
    let held = tokio::spawn(async move { worker.store_secret(Uuid::new_v4(), &secret()).await });
    super::super::physical_tests::reached(&probe.started, 1).await;
    let progressed = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        second.store_secret(Uuid::new_v4(), &secret()),
    )
    .await
    .expect("the second instance progresses while the first is held");
    assert_eq!(progressed, Ok(Publication::Acknowledged));
    assert_eq!(probe.cleaned.load(std::sync::atomic::Ordering::SeqCst), 0);
    release.release();
    held.await.unwrap().unwrap();
    assert_eq!(watchdog.join().unwrap(), (1, 1, 0));
    let _ = std::fs::remove_dir_all(directory);
    let _ = std::fs::remove_dir_all(other_directory);
}

#[test]
fn no_runtime_first_poll_is_typed() {
    let (records, directory) = records();
    let server = Uuid::new_v4();
    let auth = ServerAuth::consent_needed(server, "docs", "https://mcp.example/mcp");
    let run = super::super::physical_tests::plain_thread;
    assert!(matches!(
        run(records.load(server)),
        Err(RecordFailure::Unavailable)
    ));
    assert_eq!(
        super::super::physical_tests::plain_thread(records.store(&auth)),
        Err(RecordFailure::Unavailable)
    );
    assert!(
        super::super::physical_tests::plain_thread(records.load_secret(server))
            == Err(RecordFailure::Unavailable)
    );
    assert_eq!(
        super::super::physical_tests::plain_thread(records.store_secret(server, &secret())),
        Err(RecordFailure::Unavailable)
    );
    assert_eq!(
        super::super::physical_tests::plain_thread(records.delete_secret(server)),
        Err(RecordFailure::Unavailable)
    );
    assert_eq!(
        records
            .probe
            .submitted
            .load(std::sync::atomic::Ordering::SeqCst),
        0
    );
    assert!(!directory.exists());
}

#[test]
fn queued_send_future_resumes_on_plain_thread() {
    let (records, directory) = records();
    let records = Arc::new(records);
    let server = Uuid::new_v4();
    let probe = records.probe.clone();
    let (gate, watchdog) = super::super::physical_tests::hold(probe.clone());
    *probe.before.lock().unwrap() = Some(gate);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let first = records.clone();
    let entered_runtime = runtime.enter();
    let held = tokio::spawn(async move { first.store_secret(server, &secret()).await });
    drop(entered_runtime);
    runtime.block_on(super::super::physical_tests::reached(&probe.started, 1));
    let later = records.clone();
    let mut future = Box::pin(async move { later.load_secret(server).await });
    runtime.block_on(std::future::poll_fn(|context| {
        assert!(future.as_mut().poll(context).is_pending());
        std::task::Poll::Ready(())
    }));
    let result = std::thread::spawn(move || super::super::physical_tests::plain_thread(future))
        .join()
        .unwrap();
    assert!(result.unwrap() == Some(secret()));
    runtime.block_on(held).unwrap().unwrap();
    assert_eq!(watchdog.join().unwrap(), (1, 1, 0));
    let _ = std::fs::remove_dir_all(directory);
}

#[tokio::test]
async fn ready_effect_input_drop_fault_is_uncertain() {
    let (records, directory) = records();
    let server = Uuid::new_v4();
    let auth = ServerAuth::consent_needed(server, "docs", "https://mcp.example/mcp");
    records.probe.panic_input_drop.store(true, Ordering::SeqCst);
    assert_eq!(records.store(&auth).await, Err(RecordFailure::Unavailable));
    assert!(records.load(server).await.unwrap().is_some());
    records.probe.panic_input_drop.store(true, Ordering::SeqCst);
    assert!(matches!(
        records.load(server).await,
        Err(RecordFailure::Unavailable)
    ));
    records.probe.panic_input_drop.store(true, Ordering::SeqCst);
    assert_eq!(
        records.store_secret(server, &secret()).await,
        Ok(Publication::Unknown)
    );
    assert!(records.load_secret(server).await.unwrap() == Some(secret()));
    records.probe.panic_input_drop.store(true, Ordering::SeqCst);
    assert!(records.load_secret(server).await == Err(RecordFailure::Unavailable));
    records.probe.panic_input_drop.store(true, Ordering::SeqCst);
    assert_eq!(records.delete_secret(server).await, Ok(Deletion::Unknown));
    assert!(records.load_secret(server).await.unwrap().is_none());
    let _ = std::fs::remove_dir_all(directory);
}

#[tokio::test]
async fn operation_panic_input_drop_keeps_slot() {
    let (records, directory) = records();
    let records = Arc::new(records);
    let server = Uuid::new_v4();
    let probe = records.probe.clone();
    let (gate, watchdog) = super::super::physical_tests::hold(probe.clone());
    *probe.input_drop.lock().unwrap() = Some(gate);
    probe.panic_after.store(true, Ordering::SeqCst);
    let first = records.clone();
    let caller = tokio::spawn(async move { first.store_secret(server, &secret()).await });
    super::super::physical_tests::reached(&probe.started, 1).await;
    caller.abort();
    let _ = caller.await;
    assert_eq!(records.delete_secret(server).await, Ok(Deletion::Deleted));
    assert_eq!(watchdog.join().unwrap(), (1, 1, 0));
    let _ = std::fs::remove_dir_all(directory);
}

#[tokio::test]
async fn admission_precedes_owned_input_transfer() {
    let (records, directory) = records();
    let records = Arc::new(records);
    let server = Uuid::new_v4();
    let probe = records.probe.clone();
    let (gate, watchdog) = super::super::physical_tests::hold(probe.clone());
    *probe.before.lock().unwrap() = Some(gate);
    let first = records.clone();
    let held = tokio::spawn(async move { first.store_secret(server, &secret()).await });
    super::super::physical_tests::reached(&probe.started, 1).await;
    let auth = ServerAuth::consent_needed(server, "docs", "https://mcp.example/mcp");
    records.store(&auth).await.unwrap();
    held.await.unwrap().unwrap();
    assert_eq!(watchdog.join().unwrap(), (1, 1, 0));
    assert_eq!(probe.inputs_at_release.load(Ordering::SeqCst), 1);
    assert!(records.load(server).await.unwrap().is_some());
    let _ = std::fs::remove_dir_all(directory);
}

fn isolated_fault_case(name: &str, body: impl FnOnce()) {
    const CHILD: &str = "NESSA_627_RECORD_FAULT_CASE";
    if std::env::var(CHILD).ok().as_deref() == Some(name) {
        body();
        return;
    }
    let exact = format!("mcp_authorization::infrastructure::records::tests::{name}");
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &exact])
        .env(CHILD, name)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "isolated records fault failed: {status}");
            break;
        }
        if start.elapsed() > std::time::Duration::from_secs(5) {
            child.kill().unwrap();
            let _ = child.wait();
            panic!("record fault subprocess watchdog expired");
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn detached_caller_faulting_payload_is_contained() {
    isolated_fault_case("detached_caller_faulting_payload_is_contained", || {
        let (records, directory) = records();
        let records = Arc::new(records);
        let server = Uuid::new_v4();
        let probe = records.probe.clone();
        let (gate, watchdog) = super::super::physical_tests::hold(probe.clone());
        *probe.before.lock().unwrap() = Some(gate);
        probe.payload_before.store(true, Ordering::SeqCst);
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(async {
                let first = records.clone();
                let caller =
                    tokio::spawn(async move { first.store_secret(server, &secret()).await });
                super::super::physical_tests::reached(&probe.started, 1).await;
                caller.abort();
                assert!(caller.await.unwrap_err().is_cancelled());
                assert!(records.load_secret(server).await.unwrap().is_none());
            });
        assert_eq!(watchdog.join().unwrap(), (1, 1, 0));
        assert_eq!(
            probe.payload_dropped.load(Ordering::SeqCst),
            0,
            "faulting physical payload was disposed after caller disappeared"
        );
        assert_eq!(probe.cleaned.load(Ordering::SeqCst), 2);
        let _ = std::fs::remove_dir_all(directory);
    });
}

#[test]
fn stopped_executor_input_drop_fault_keeps_slot() {
    isolated_fault_case("stopped_executor_input_drop_fault_keeps_slot", || {
        let (adapter, directory) = records();
        let adapter = Arc::new(adapter);
        let server = Uuid::new_v4();
        let probe = adapter.probe.clone();
        let (admission_gate, admission_watchdog) =
            super::super::physical_tests::hold(probe.clone());
        let (input_gate, input_watchdog) = super::super::physical_tests::hold(probe.clone());
        *probe.input_drop.lock().unwrap() = Some(input_gate);
        probe.panic_input_drop.store(true, Ordering::SeqCst);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let held = runtime.block_on(adapter.worker.admit()).unwrap();
        let first = adapter.clone();
        let mut future = Box::pin(async move { first.store_secret(server, &secret()).await });
        runtime.block_on(std::future::poll_fn(|cx| {
            assert!(future.as_mut().poll(cx).is_pending());
            std::task::Poll::Ready(())
        }));
        drop(runtime);
        let release = std::thread::spawn(move || {
            admission_gate.enter();
            drop(held);
        });
        let joined = std::thread::spawn(move || super::super::physical_tests::plain_thread(future));
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                assert!(adapter.load_secret(server).await.unwrap().is_none());
            });
        assert_eq!(joined.join().unwrap(), Ok(Publication::Unknown));
        release.join().unwrap();
        assert_eq!(admission_watchdog.join().unwrap(), (0, 0, 0));
        assert_eq!(input_watchdog.join().unwrap(), (1, 0, 0));
        assert_eq!(probe.started.load(Ordering::SeqCst), 1);
        assert_eq!(probe.cleaned.load(Ordering::SeqCst), 2);
        assert_eq!(probe.payload_dropped.load(Ordering::SeqCst), 0);
        let _ = std::fs::remove_dir_all(directory);
    });
}

#[test]
fn detached_ready_input_drop_fault_is_contained() {
    isolated_fault_case("detached_ready_input_drop_fault_is_contained", || {
        let (records, directory) = records();
        let records = Arc::new(records);
        let server = Uuid::new_v4();
        let probe = records.probe.clone();
        let (gate, watchdog) = super::super::physical_tests::hold(probe.clone());
        *probe.input_drop.lock().unwrap() = Some(gate);
        probe.panic_input_drop.store(true, Ordering::SeqCst);
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(async {
                let first = records.clone();
                let caller =
                    tokio::spawn(async move { first.store_secret(server, &secret()).await });
                super::super::physical_tests::reached(&probe.started, 1).await;
                caller.abort();
                assert!(caller.await.unwrap_err().is_cancelled());
                assert!(records.load_secret(server).await.unwrap() == Some(secret()));
            });
        assert_eq!(watchdog.join().unwrap(), (1, 1, 0));
        assert_eq!(probe.payload_dropped.load(Ordering::SeqCst), 0);
        assert_eq!(probe.cleaned.load(Ordering::SeqCst), 2);
        let _ = std::fs::remove_dir_all(directory);
    });
}

#[tokio::test]
async fn legacy_hmac_ctr_sealed_tokens_open_and_reseal_with_v2_aead_prefix() {
    let (records, directory) = records();
    let server = Uuid::new_v4();
    let initial = secret();
    assert_eq!(
        records.store_secret(server, &initial).await,
        Ok(Publication::Acknowledged)
    );
    let key = std::fs::read(directory.join("secrets").join("key")).unwrap();
    let seal_path = directory.join("secrets").join(format!("{server}.seal"));
    let v2_bytes = std::fs::read(&seal_path).unwrap();
    assert!(v2_bytes.starts_with(super::SEAL_V2_MAGIC));

    let legacy_plain = serde_json::json!({
        "access": "legacy-access-token",
        "refresh": "legacy-refresh-token",
        "generation": 7,
    })
    .to_string();
    let nonce = [0x42_u8; 16];
    let mut body = legacy_plain.as_bytes().to_vec();
    let enc_key = super::legacy_derive(&key, super::LEGACY_KEY_LABEL_ENC);
    let mac_key = super::legacy_derive(&key, super::LEGACY_KEY_LABEL_MAC);
    super::legacy_apply_keystream(enc_key.as_slice(), &nonce, &mut body);
    let tag = super::legacy_tag(mac_key.as_slice(), &nonce, &body);
    let mut legacy_sealed = Vec::with_capacity(nonce.len() + body.len() + tag.len());
    legacy_sealed.extend_from_slice(&nonce);
    legacy_sealed.extend_from_slice(&body);
    legacy_sealed.extend_from_slice(&tag);
    assert!(!legacy_sealed.starts_with(super::SEAL_V2_MAGIC));

    std::fs::write(&seal_path, &legacy_sealed).unwrap();
    let loaded = records.load_secret(server).await.unwrap().unwrap();
    assert_eq!(loaded.access_token, "legacy-access-token");
    assert_eq!(
        loaded.refresh_token.as_deref(),
        Some("legacy-refresh-token")
    );
    assert_eq!(loaded.generation, 7);

    let updated = TokenMaterial {
        access_token: "migrated-access".into(),
        refresh_token: Some("migrated-refresh".into()),
        generation: 8,
    };
    assert_eq!(
        records.store_secret(server, &updated).await,
        Ok(Publication::Acknowledged)
    );
    let resealed = std::fs::read(&seal_path).unwrap();
    assert!(resealed.starts_with(super::SEAL_V2_MAGIC));
    assert_eq!(records.load_secret(server).await.unwrap(), Some(updated));
    let _ = std::fs::remove_dir_all(directory);
}
