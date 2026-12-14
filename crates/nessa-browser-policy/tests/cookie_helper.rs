use nessa_browser_policy::{
    decode_enterprise_auth, encode_cookie_audit, EnterpriseFault, Finished, HelperDesk, HelperHost,
    Navigated, RunFault, RunId, SameSite, HELPER_RETRY_MS,
};

const TOKEN: &str = "tok-7f3a9c1e";

fn helper_json(host: &str) -> serde_json::Value {
    serde_json::json!({
        "hosts": [host],
        "command": "/usr/local/bin/posture-helper",
        "args": ["token"],
        "cookie": { "name": "device_posture", "sameSite": "none", "httpOnly": false },
        "cacheSeconds": 900
    })
}

fn desk_for(hosts: &[&str]) -> HelperDesk<&'static str> {
    let entries: Vec<_> = hosts.iter().map(|host| helper_json(host)).collect();
    let text = serde_json::json!({ "cookieHelpers": entries }).to_string();
    let decoded = decode_enterprise_auth(&text);
    assert!(decoded.faults().is_empty(), "{:?}", decoded.faults());
    let mut desk = HelperDesk::new();
    desk.replace(decoded.cookie_helpers().clone());
    desk
}

fn started(answer: Navigated) -> RunId {
    match answer {
        Navigated::Start(run) => {
            assert_eq!(run.command, "/usr/local/bin/posture-helper");
            assert_eq!(run.args, vec!["token".to_owned()]);
            run.run
        }
        other => panic!("expected a start, got {other:?}"),
    }
}

#[test]
fn spec_bcookie_001_helper_config_shape() {
    let text = serde_json::json!({ "cookieHelpers": [helper_json("sso.example.com")] }).to_string();
    let decoded = decode_enterprise_auth(&text);
    assert!(decoded.faults().is_empty());
    let helpers = decoded.cookie_helpers().helpers();
    assert_eq!(helpers.len(), 1);
    assert_eq!(helpers[0].hosts()[0].as_str(), "sso.example.com");
    assert_eq!(helpers[0].cookie().name(), "device_posture");
    assert_eq!(helpers[0].cookie().same_site(), SameSite::None);
    assert!(!helpers[0].cookie().http_only());
    assert_eq!(helpers[0].cache_seconds(), 900);

    let bad = |change: &dyn Fn(&mut serde_json::Value)| {
        let mut entry = helper_json("sso.example.com");
        change(&mut entry);
        let text = serde_json::json!({ "cookieHelpers": [entry] }).to_string();
        let decoded = decode_enterprise_auth(&text);
        assert!(decoded.cookie_helpers().helpers().is_empty(), "{entry}");
        assert_eq!(
            decoded.faults(),
            &[EnterpriseFault::CookieHelper { index: 0 }]
        );
        assert!(!format!("{:?}", decoded.faults()).contains("posture"));
    };
    bad(&|entry| entry["hosts"] = serde_json::json!(["*.example.com"]));
    bad(&|entry| entry["hosts"] = serde_json::json!(["SSO.example.com"]));
    bad(&|entry| entry["hosts"] = serde_json::json!(["sso.example.com:443"]));
    bad(&|entry| entry["hosts"] = serde_json::json!([]));
    bad(&|entry| entry["command"] = serde_json::json!("posture-helper"));
    bad(&|entry| entry["command"] = serde_json::json!("./bin/posture-helper"));
    bad(&|entry| entry["args"] = serde_json::json!([1]));
    bad(&|entry| entry["cookie"]["name"] = serde_json::json!("device posture"));
    bad(&|entry| entry["cookie"]["sameSite"] = serde_json::json!("sometimes"));
    bad(&|entry| entry["cookie"]["httpOnly"] = serde_json::json!("no"));
    bad(&|entry| entry["cacheSeconds"] = serde_json::json!(5));
    bad(&|entry| entry["cacheSeconds"] = serde_json::json!(86_401));
    bad(&|entry| entry["env"] = serde_json::json!({ "TOKEN": TOKEN }));

    let repeated = serde_json::json!({
        "cookieHelpers": [helper_json("sso.example.com"), helper_json("sso.example.com")]
    })
    .to_string();
    let decoded = decode_enterprise_auth(&repeated);
    assert_eq!(decoded.cookie_helpers().helpers().len(), 1);
    assert_eq!(
        decoded.faults(),
        &[EnterpriseFault::CookieHelperRepeatsHost { index: 1 }]
    );

    let windows = serde_json::json!({ "cookieHelpers": [{
        "hosts": ["sso.example.com"],
        "command": "C:\\Program Files\\Posture\\helper.exe",
        "cookie": { "name": "device_posture", "sameSite": "lax", "httpOnly": true },
        "cacheSeconds": 60
    }] })
    .to_string();
    assert_eq!(
        decode_enterprise_auth(&windows)
            .cookie_helpers()
            .helpers()
            .len(),
        1
    );
}

#[test]
fn spec_bcookie_002_cold_cache_reload_once() {
    let mut desk = desk_for(&["sso.example.com"]);
    assert_eq!(
        desk.navigate("tab", "https://other.example/login", 0),
        Navigated::Nothing
    );
    assert_eq!(
        desk.navigate("tab", "http://sso.example.com/login", 0),
        Navigated::Nothing
    );
    assert_eq!(
        desk.navigate("tab", "https://sso.example.com.evil.example/", 0),
        Navigated::Nothing
    );
    assert_eq!(
        desk.navigate("tab", "https://a.sso.example.com/", 0),
        Navigated::Nothing
    );
    let run = started(desk.navigate("tab", "https://sso.example.com/login", 0));
    assert_eq!(
        desk.navigate("popup", "https://sso.example.com/start", 10),
        Navigated::Waiting
    );
    assert_eq!(
        desk.navigate("tab", "https://sso.example.com/login", 20),
        Navigated::Waiting
    );
    let line = format!("{TOKEN}\n");
    let Finished::Inject(injection) = desk.finished(run, Ok(line.as_bytes()), 100) else {
        panic!("expected an injection");
    };
    assert_eq!(injection.value, TOKEN);
    assert_eq!(injection.name, "device_posture");
    assert_eq!(injection.max_age, 900);
    assert_eq!(injection.waiting, vec!["tab", "popup"]);
    assert!(!format!("{injection:?}").contains(TOKEN));
    assert_eq!(
        desk.navigate("tab", "https://sso.example.com/login", 200),
        Navigated::Nothing
    );
    assert_eq!(
        desk.finished(run, Ok(line.as_bytes()), 300),
        Finished::Stale
    );
    let again = started(desk.navigate("tab", "https://sso.example.com/login", 100 + 900_000));
    assert_ne!(again, run);
}

#[test]
fn spec_bcookie_002_stale_result_dropped() {
    let mut desk = desk_for(&["sso.example.com"]);
    let run = started(desk.navigate("tab", "https://sso.example.com/", 0));
    desk.replace(desk_for(&["sso.example.com"]).clone_helpers());
    assert_eq!(
        desk.finished(run, Ok(TOKEN.as_bytes()), 10),
        Finished::Stale
    );
    let next = started(desk.navigate("tab", "https://sso.example.com/", 20));
    assert_ne!(next, run);
    assert_eq!(
        desk.finished(run, Ok(TOKEN.as_bytes()), 30),
        Finished::Stale
    );
    assert!(matches!(
        desk.finished(next, Ok(TOKEN.as_bytes()), 40),
        Finished::Inject(_)
    ));
}

#[test]
fn spec_bcookie_002_failure_sets_nothing() {
    let mut desk = desk_for(&["sso.example.com"]);
    for (fault, output) in [
        (RunFault::Timeout, Err(RunFault::Timeout)),
        (RunFault::Output, Ok(&b""[..])),
        (RunFault::Output, Ok(&b"has space"[..])),
        (RunFault::Output, Ok(&b"a;b"[..])),
    ] {
        desk.replace(desk_for(&["sso.example.com"]).clone_helpers());
        let run = started(desk.navigate("tab", "https://sso.example.com/", 0));
        let answer = desk.finished(run, output, 10);
        assert_eq!(
            answer,
            Finished::Failed {
                hosts: vec![HelperHost::parse("sso.example.com").expect("host")],
                name: "device_posture".to_owned(),
                fault,
            }
        );
        assert_eq!(desk.status()[0].last_fault, Some(fault));
        assert_eq!(
            desk.navigate("tab", "https://sso.example.com/", 10 + HELPER_RETRY_MS - 1),
            Navigated::Nothing
        );
        started(desk.navigate("tab", "https://sso.example.com/", 10 + HELPER_RETRY_MS));
    }
    let long = vec![b'a'; nessa_browser_policy::MAX_COOKIE_VALUE_BYTES + 1];
    desk.replace(desk_for(&["sso.example.com"]).clone_helpers());
    let run = started(desk.navigate("tab", "https://sso.example.com/", 0));
    assert!(matches!(
        desk.finished(run, Ok(&long), 1),
        Finished::Failed {
            fault: RunFault::Output,
            ..
        }
    ));
}

#[test]
fn spec_bcookie_002_not_set_counts_as_failed() {
    let mut desk = desk_for(&["sso.example.com"]);
    let run = started(desk.navigate("tab", "https://sso.example.com/", 0));
    assert!(matches!(
        desk.finished(run, Ok(TOKEN.as_bytes()), 10),
        Finished::Inject(_)
    ));
    desk.not_set(run, 20);
    assert_eq!(desk.status()[0].last_fault, Some(RunFault::NotSet));
    started(desk.navigate("tab", "https://sso.example.com/", 20 + HELPER_RETRY_MS));
}

#[test]
fn spec_bcookie_004_audit_without_value() {
    let host = HelperHost::parse("sso.example.com").expect("host");
    let set = encode_cookie_audit(&host, "device_posture", Ok(()));
    let failed = encode_cookie_audit(&host, "device_posture", Err(RunFault::Timeout));
    let parsed: serde_json::Value = serde_json::from_str(&set).expect("json");
    assert_eq!(parsed["host"], "sso.example.com");
    assert_eq!(parsed["cookie"], "device_posture");
    assert_eq!(parsed["result"], "set");
    assert!(failed.contains("\"timeout\""));
    let keys: Vec<_> = parsed
        .as_object()
        .expect("object")
        .keys()
        .cloned()
        .collect();
    assert_eq!(keys, vec!["cookie", "host", "initiator", "result"]);
}

#[test]
fn prop_bcookie_002_desk_follows_the_model() {
    let mut seed: u32 = 0x9e37_79b9;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    for _ in 0..400 {
        let mut desk = desk_for(&["sso.example.com"]);
        let mut now = 0u64;
        let mut flying: Vec<RunId> = Vec::new();
        let mut held: Option<RunId> = None;
        let mut on = [false, false];
        let mut reloads = [0u8, 0u8];
        let names = ["tab", "popup"];
        for _ in 0..30 {
            now += u64::from(next() % 400_000);
            match next() % 5 {
                0 | 1 => {
                    let view = (next() % 2) as usize;
                    let listed = next() % 3 != 0;
                    on[view] = listed;
                    reloads[view] = 0;
                    let url = if listed {
                        "https://sso.example.com/login"
                    } else {
                        "https://other.example/"
                    };
                    match desk.navigate(names[view], url, now) {
                        Navigated::Start(run) => {
                            assert!(held.is_none() || !flying.contains(&held.expect("held")));
                            held = Some(run.run);
                            flying.push(run.run);
                        }
                        Navigated::Waiting => assert!(listed),
                        Navigated::Nothing => {}
                    }
                }
                2 | 3 if !flying.is_empty() => {
                    let pick = next() as usize % flying.len();
                    let run = flying.remove(pick);
                    let ok = next() % 2 == 0;
                    let output = if ok {
                        Ok(TOKEN.as_bytes())
                    } else {
                        Err(RunFault::Exit)
                    };
                    match desk.finished(run, output, now) {
                        Finished::Stale => assert_ne!(Some(run), held),
                        Finished::Inject(injection) => {
                            assert!(ok);
                            assert_eq!(Some(run), held);
                            for view in injection.waiting {
                                let index =
                                    names.iter().position(|name| *name == view).expect("view");
                                if on[index] {
                                    reloads[index] += 1;
                                    assert!(reloads[index] <= 1);
                                }
                            }
                            held = None;
                        }
                        Finished::Failed { .. } => {
                            assert!(!ok);
                            assert_eq!(Some(run), held);
                            held = None;
                        }
                    }
                }
                _ => {
                    desk.replace(desk_for(&["sso.example.com"]).clone_helpers());
                    held = None;
                }
            }
        }
    }
}

trait CloneHelpers {
    fn clone_helpers(&self) -> nessa_browser_policy::CookieHelpers;
}

impl CloneHelpers for HelperDesk<&'static str> {
    fn clone_helpers(&self) -> nessa_browser_policy::CookieHelpers {
        let entries: Vec<_> = self
            .status()
            .iter()
            .map(|status| helper_json(&status.hosts[0]))
            .collect();
        decode_enterprise_auth(&serde_json::json!({ "cookieHelpers": entries }).to_string())
            .cookie_helpers()
            .clone()
    }
}
