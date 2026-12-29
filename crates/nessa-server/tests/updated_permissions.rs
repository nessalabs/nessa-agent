use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const NEW: &str = "cloudDevices.read";

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn nessa(data: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nessa"));
    command
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", data)
        .env("NESSA_DATA_DIR", data)
        .env("NESSA_STAGE", "ci")
        .env("NESSA_PORT", "0");
    command
}

fn read(registry: &Path) -> Value {
    serde_json::from_slice(&fs::read(registry).unwrap()).unwrap()
}

fn holding(registry: &Value) -> Vec<(String, bool)> {
    let mut held: Vec<(String, bool)> = registry["credentials"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let grants = entry["metadata"]["grants"].as_array().unwrap();
            (
                entry["metadata"]["principalId"].as_str().unwrap().into(),
                grants.iter().any(|grant| grant["action"] == NEW),
            )
        })
        .collect();
    held.sort();
    held
}

fn set_up(options: &[&str]) -> (tempfile::TempDir, PathBuf, String) {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let init = nessa(&data)
        .args(["auth", "init", "--local"])
        .args(options)
        .output()
        .unwrap();
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );
    let auth = data.join("ci/auth");
    let registry = auth.join("credentials.v1.json");
    let mut earlier = read(&registry);
    for entry in earlier["credentials"].as_array_mut().unwrap() {
        entry["metadata"]["grants"]
            .as_array_mut()
            .unwrap()
            .retain(|grant| grant["action"] != NEW);
    }
    fs::write(&registry, serde_json::to_vec(&earlier).unwrap()).unwrap();
    let token = fs::read_to_string(auth.join("surfaces/nessa-panel.token")).unwrap();
    (root, registry, token)
}

fn start(data: &Path, until: impl Fn() -> bool) {
    let log = data.join("server.log");
    let server = Server(
        nessa(data)
            .args(["server", "--provision-local"])
            .stdout(Stdio::null())
            .stderr(fs::File::create(&log).unwrap())
            .spawn()
            .unwrap(),
    );
    let began = Instant::now();
    while !until() {
        assert!(
            began.elapsed() < Duration::from_secs(60),
            "{}",
            fs::read_to_string(&log).unwrap()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(server);
}

#[test]
fn spec_authz_010_an_updated_gateway_lets_its_window_do_what_is_new() {
    let (root, registry, token) = set_up(&[]);
    assert!(holding(&read(&registry)).iter().all(|(_, held)| !held));

    start(&root.path().join("data"), || {
        holding(&read(&registry))
            .iter()
            .filter(|(principal, _)| principal != "surface:nessa-mcp")
            .all(|(_, held)| *held)
    });

    let panel = root.path().join("data/ci/auth/surfaces/nessa-panel.token");
    assert_eq!(fs::read_to_string(panel).unwrap(), token);
}

#[test]
fn spec_authz_010_a_window_given_less_on_purpose_stays_so() {
    let (root, registry, _) = set_up(&["--chat-grants", "machines.read"]);
    start(&root.path().join("data"), || {
        holding(&read(&registry))
            .iter()
            .any(|(principal, held)| !principal.starts_with("surface:") && *held)
    });
    let window = holding(&read(&registry))
        .into_iter()
        .find(|(principal, _)| principal == "surface:nessa-panel")
        .unwrap();
    assert!(!window.1);
}
