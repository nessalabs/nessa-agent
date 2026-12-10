//! Opt-in verifier child on the same disposable paired profile and record relay.
use super::{
    expected_joined_rows, native_retained_progress, scoped_raw_rows_after, ConversationId, Device,
    Gateway, NativeSession, ReadStop, Setup, WAIT,
};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

// The host also waits for Swift dispatch and pipe delivery. Leave those
// outside the native Page deadline so its result can reach the fixture.
const PAGE_RECEIPT_WAIT: Duration = Duration::from_secs(15);

struct VerifierChild(Child);

impl Drop for VerifierChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "set NESSA_NATIVE_JOINED_SWIFT_CHECK to the separately built Swift verifier"]
fn generated_swift_worker_commits_two_joined_record_pages() {
    let binary = std::env::var_os("NESSA_NATIVE_JOINED_SWIFT_CHECK")
        .expect("explicit joined Swift verifier");
    let directory = tempfile::tempdir().unwrap();
    let (mut gateway, device) =
        Device::start_with(directory.path(), Gateway::start_relayed_record_pilot);
    device.wait_registered();

    let setup: Setup =
        serde_json::from_slice(&std::fs::read(device.root.join("setup.json")).unwrap()).unwrap();
    let profile: Value =
        serde_json::from_slice(&std::fs::read(device.root.join("profile.json")).unwrap()).unwrap();
    let root = Path::new(profile["stateRoot"].as_str().unwrap());
    let state_directory = profile["stateDirectory"].as_str().unwrap();
    assert_eq!(state_directory, "device");
    let cache = root.join(state_directory).join("retained.sqlite3");
    let conversation = ConversationId::new(&setup.conversation).unwrap();

    // Establish a warm baseline before creating the successor save. The Swift
    // worker alone commits both successor Pages.
    let native =
        NativeSession::open(root, Path::new(state_directory), Some(device.address), None).unwrap();
    let refresh = native.refresh(ReadStop::new()).unwrap();
    assert!(refresh.read().unwrap().result().as_ref().unwrap().complete);
    let stamp = native.bind_saved_receiver().unwrap();
    let baseline = native_retained_progress(&native, &stamp, &conversation);
    let before = baseline.downloaded();
    assert!(before > 0);
    assert_eq!(baseline.applied(), before);
    native.close().unwrap();
    drop(native);
    assert!(scoped_raw_rows_after(&cache, baseline.scope(), before).is_empty());

    gateway.commit_record_pilot();
    let expected = expected_joined_rows(&device, baseline.scope(), before);
    let mut child = VerifierChild(
        Command::new(binary)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut input = child.0.stdin.take().unwrap();
    let mut output = BufReader::new(child.0.stdout.take().unwrap());
    let (send, receive) = mpsc::channel();
    // Read at most two Page lines and a completion line. Drop kills and reaps
    // the child if it blocks on I/O or an assertion interrupts this test.
    let reader = thread::spawn(move || {
        for _ in 0..3 {
            let mut line = Vec::new();
            if (&mut output)
                .take(128)
                .read_until(b'\n', &mut line)
                .is_err()
                || line.last() != Some(&b'\n')
                || send.send(line).is_err()
            {
                return;
            }
        }
    });
    let launch = json!([
        root,
        state_directory,
        device.relay().as_str(),
        device.pin.as_slice(),
        setup.conversation,
    ]);
    let launch = serde_json::to_vec(&launch).unwrap();
    assert!(launch.len() < 4096);
    input.write_all(&launch).unwrap();
    input.write_all(b"\n").unwrap();

    for step in 1..=2 {
        let position = expected[step - 1].0;
        let reply = receive
            .recv_timeout(PAGE_RECEIPT_WAIT)
            .expect("Swift joined Page receipt");
        assert_eq!(reply.as_slice(), format!("JOINED {position}\n").as_bytes());
        // Compare the whole committed prefix to the independent gateway read.
        // Swift waits for this acknowledgement before reopening its cache.
        assert_eq!(
            scoped_raw_rows_after(&cache, baseline.scope(), before),
            expected[..step],
        );
        input.write_all(b"CHECKED\n").unwrap();
    }
    let done = receive.recv_timeout(WAIT).expect("Swift worker close");
    assert_eq!(done.as_slice(), b"DONE\n");
    drop(input);
    let deadline = Instant::now() + WAIT;
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "Swift verifier did not exit");
        thread::sleep(Duration::from_millis(10));
    };
    assert!(status.success(), "Swift verifier: {status}");
    reader.join().unwrap();
    assert_eq!(
        scoped_raw_rows_after(&cache, baseline.scope(), before),
        expected
    );
}
