//! A dynamic app's server that never answers on its port is refused once
//! the start wait passes, measured on the clock it was given.
#![cfg(unix)]

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nessa_app_package::{
    start_server, verify_package, AppCredentialRecord, ServerClock, ServerRefusal, APP_CREDENTIAL,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// Time that passes only when the code under test pauses.
struct Passing {
    at: Mutex<Instant>,
    paused: Mutex<Duration>,
}

impl ServerClock for Passing {
    fn now(&self) -> Instant {
        *self.at.lock().unwrap()
    }

    fn pause(&self, pause: Duration) {
        *self.at.lock().unwrap() += pause;
        *self.paused.lock().unwrap() += pause;
        std::thread::yield_now();
    }
}

fn declaration(path: &str, bytes: &[u8]) -> Value {
    json!({"path": path, "sizeBytes": bytes.len(), "sha256": hex::encode(Sha256::digest(bytes))})
}

#[test]
fn a_server_that_never_answers_is_refused_once_the_start_wait_passes() {
    let assets = BTreeMap::from([
        ("index.html".to_owned(), b"abc".to_vec()),
        ("server/main.mjs".to_owned(), b"export {}".to_vec()),
    ]);
    let manifest = json!({
        "schemaVersion": 1, "appId": "calendar", "packageVersion": "1.0.0",
        "entrypoint": "index.html", "requestedCapabilities": ["list"],
        "assets": assets.iter().map(|(path, bytes)| declaration(path, bytes)).collect::<Vec<_>>(),
        "server": {"entry": "server/main.mjs", "runtime": "node"},
    });
    let package = verify_package(serde_json::to_vec(&manifest).unwrap(), assets).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let record = AppCredentialRecord {
        credential: "secret".into(),
        stage: "dev".into(),
        data_dir: None,
        instance: None,
        expires_at: None,
    };
    std::fs::write(folder.path().join(APP_CREDENTIAL), record.encode().unwrap()).unwrap();
    // A runtime that keeps running and never listens on its port.
    let runtime = folder.path().join("runtime");
    std::fs::write(&runtime, "#!/bin/sh\nexec sleep 30\n").unwrap();
    std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o755)).unwrap();
    let clock = Arc::new(Passing {
        at: Mutex::new(Instant::now()),
        paused: Mutex::new(Duration::ZERO),
    });

    let started = Instant::now();
    let refusal =
        start_server(&package, folder.path(), b"", Some(runtime), clock.clone()).unwrap_err();

    let ServerRefusal::DidNotStart(said) = refusal else {
        panic!("refused as {refusal:?}");
    };
    assert!(
        said.starts_with("no answer on its port after 20 s"),
        "{said}"
    );
    // The 20 s start wait, then the 2 s stop wait that ends what it ran,
    // each at most one look past its end, and none of it real time.
    let paused = *clock.paused.lock().unwrap();
    assert!(
        paused >= Duration::from_secs(22) && paused <= Duration::from_millis(22_100),
        "{paused:?}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );
}
