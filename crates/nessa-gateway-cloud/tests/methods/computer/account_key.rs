use super::*;
use crate::methods::the_page_after;
use crate::nessa_cloud::account_key::application::{AccountDeviceView, NamedDevice, NamedKind};
use crate::nessa_cloud::publish::AccountPageKeys;
use nessa_cloud_contract::KeyRef;
use nessa_cloud_sealing::SealingSecret;
use nessa_publish::application::{Caller as Publisher, KeyProblem, PageKeys};
use nessa_shared_docs::domain::key_for_room;
use zeroize::Zeroizing;

#[tokio::test]
async fn spec_keyrun_005_a_second_computer_is_let_in_with_the_number_both_show() {
    let (first, second, _) = two_computers().await;
    assert_eq!(first.state().await["state"], "none");
    has_a_key(&first).await;
    assert_eq!(second.state().await["state"], "missing");
    first.names.calls(&second.device(), "Studio");
    let (approval, number) = shows_numbers(&first, &second).await;
    let listed = first.asks("accountKey.listApprovals", json!({})).await;
    let row = &listed["items"][0];
    assert_eq!(row["approvalId"], approval);
    assert_eq!(row["number"], number);
    assert_eq!(row["deviceName"], "Studio");
    assert_eq!(row["kind"], "computer");
    assert_eq!(row["askedAtMs"], NOW_MS);
    assert!(listed.get("next").is_none());
    assert!(listed.get("numberPending").is_none());

    let wrong = if number == "000000" {
        "000001"
    } else {
        "000000"
    };
    let guessed = json!({"requestId": "guess", "approvalId": approval, "number": wrong});
    assert_eq!(
        first.refuses("accountKey.approve", guessed).await,
        "approval_number_wrong"
    );
    let said = json!({"requestId": "yes", "approvalId": approval, "number": number});
    second.asks("accountKey.confirmRequest", said.clone()).await;
    first.asks("accountKey.approve", said).await;
    assert_eq!(second.state().await["state"], "changing");
    second.settles().await;

    let devices = first.asks("accountKey.listDevices", json!({})).await["items"].clone();
    let find = |computer: &Computer| {
        let rows = devices.as_array().unwrap().iter();
        rows.filter(|one| one["deviceId"] == computer.device())
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(devices.as_array().unwrap().len(), 2);
    let own = json!({"deviceId": first.device(), "name": "Laptop 1", "kind": "computer", "thisDevice": true, "opens": true, "signedIn": false});
    let other = json!({"deviceId": second.device(), "name": "Studio", "kind": "computer", "thisDevice": false, "opens": true, "signedIn": true});
    assert_eq!(find(&first), [own]);
    assert_eq!(find(&second), [other]);
}

#[tokio::test]
async fn spec_keyrun_005_the_vault_of_a_new_computer_takes_the_persons_code() {
    let (first, second, code) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    let half = |computer: &Computer| computer.vault.recovery().unwrap().unwrap().public_key;
    assert_eq!(half(&first), half(&second));
    let read = RecoveryCode::read(&code).unwrap();
    assert!(nessa_vault::infrastructure::RecoveryKey::of(&read).is_ok());
}

#[tokio::test]
async fn spec_keyrun_005_a_lost_computer_leaves_only_the_recovery_code() {
    let (first, second, code) = two_computers().await;
    has_a_key(&first).await;
    drop(first);
    let typed = |code: &str| json!({"requestId": code, "recoveryCode": code});
    let other = "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG";
    let wrong = second.refuses("accountKey.recover", typed(other)).await;
    assert_eq!(wrong, "recovery_code_wrong");
    second.asks("accountKey.recover", typed(&code)).await;
    second.settles().await;
}

#[tokio::test]
async fn spec_keyrun_005_each_refusal_has_its_own_code() {
    let (mut first, second, _) = two_computers().await;
    let make = json!({"requestId": "make"});
    assert_eq!(
        second.refuses("accountKey.create", make.clone()).await,
        "recovery_code_missing"
    );
    has_a_key(&first).await;
    let again = json!({"requestId": "again"});
    assert_eq!(
        first.refuses("accountKey.create", again).await,
        "account_key_exists"
    );
    let none = json!({"requestId": "none", "approvalId": "appr_none", "number": "123456"});
    assert_eq!(
        first.refuses("accountKey.approve", none).await,
        "approval_not_found"
    );
    let gone = "device_00000000000000000000000000000009";
    let stranger = json!({"requestId": "gone", "deviceId": gone});
    assert_eq!(
        first.refuses("accountKey.removeDevice", stranger).await,
        "device_not_found"
    );
    let itself = json!({"requestId": "self", "deviceId": first.device()});
    assert_eq!(
        first.refuses("accountKey.removeDevice", itself).await,
        "last_device"
    );
    let without_the_key = second.asks("accountKey.listDevices", json!({})).await;
    assert_eq!(without_the_key["items"], json!([]));
    first.service.fail_next([Fault::Offline]);
    assert_eq!(
        first.refuses("accountKey.getStatus", json!({})).await,
        "cloud_unreachable"
    );
    first.vault.lock(&first.window.lease()).unwrap();
    assert_eq!(
        first.refuses("accountKey.getStatus", json!({})).await,
        "vault_locked"
    );
    first.front.account_key = None;
    has_code(
        &first,
        "accountKey.getStatus",
        json!({}),
        "cloud_not_set_up",
    )
    .await;
}

#[tokio::test]
async fn a_computer_that_may_be_let_in_already_cannot_be_turned_away() {
    let (clouds, first, second, _) = computers_and_clouds().await;
    has_a_key(&first).await;
    let (approval, number) = shows_numbers(&first, &second).await;
    clouds.keys.hold_back_saves(true);
    let yes = json!({"requestId": "yes", "approvalId": approval, "number": number});
    let refused = first.answers("accountKey.approve", yes).await;
    assert_eq!(refused["error"]["applied"], "unknown");
    let no = json!({"requestId": "no", "approvalId": approval});
    has_code(&first, "accountKey.deny", no, "recovery_code_needed").await;
}

#[tokio::test]
async fn spec_keyrun_005_params_outside_the_contract_are_refused() {
    let (first, _, _) = two_computers().await;
    let long = "x".repeat(257);
    let number = |number: &str| json!({"requestId": "a", "approvalId": "b", "number": number});
    for (method, params) in [
        ("accountKey.getStatus", json!({"extra": 1})),
        ("accountKey.create", json!({"requestId": ""})),
        ("accountKey.create", json!({"requestId": long})),
        ("accountKey.approve", number("12345")),
        ("accountKey.confirmRequest", number("12345a")),
        (
            "accountKey.deny",
            json!({"requestId": "a", "approvalId": "b c"}),
        ),
        (
            "accountKey.recover",
            json!({"requestId": "a", "recoveryCode": "short"}),
        ),
        ("accountKey.listDevices", json!({"after": "not a cursor"})),
        ("accountKey.listApprovals", json!({"after": ""})),
        (
            "accountKey.removeDevice",
            json!({"requestId": "a", "deviceId": "b", "code": "short"}),
        ),
        (
            "accountKey.replaceCode",
            json!({"requestId": "a", "code": "short"}),
        ),
        (
            "accountKey.acceptReplaced",
            json!({"requestId": "a", "version": 0}),
        ),
    ] {
        has_code(&first, method, params, "invalid_request").await;
    }
}

#[tokio::test]
async fn spec_keyrun_012_a_computer_is_removed_with_the_code_of_the_vault() {
    let (first, second, code) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    let removes = |request: &str| json!({"requestId": request, "deviceId": second.device()});
    let method = "accountKey.removeDevice";
    has_code(&first, method, removes("a"), "recovery_code_needed").await;
    let mut params = removes("b");
    params["code"] = json!("AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG");
    has_code(&first, method, params.clone(), "recovery_code_wrong").await;
    params["requestId"] = json!("c");
    params["code"] = json!(code);
    first.asks(method, params).await;
    first.settles().await;
    assert_eq!(second.state().await["state"], "missing");
}

#[tokio::test]
async fn spec_keyrun_012_a_lost_code_is_replaced_and_the_other_computer_says_yes() {
    let (first, second, old) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    assert!(first.state().await.get("newCodeWaiting").is_none());
    let new = first.makes_a_code();
    assert_eq!(first.state().await["newCodeWaiting"], true);
    let lost = json!({"requestId": "lost"});
    first.asks("accountKey.replaceCode", lost).await;
    first.settles().await;
    assert!(first.state().await.get("newCodeWaiting").is_none());

    let shown = second.state().await;
    assert_eq!(
        (&shown["state"], &shown["version"]),
        (&json!("replaced"), &json!(2))
    );
    second.names.calls("device_phone", "Pixel");
    let listed = second.asks("accountKey.listDevices", json!({})).await["items"].clone();
    let phone = json!({"deviceId": "device_phone", "name": "Pixel", "kind": "computer", "thisDevice": false, "signedIn": true});
    assert_eq!(
        listed,
        json!([phone]),
        "nothing tells here who holds the new key"
    );
    let yes = json!({"requestId": "me", "version": 2});
    second.asks("accountKey.acceptReplaced", yes).await;
    second.settles().await;
    let half = |computer: &Computer| computer.vault.recovery().unwrap().unwrap().public_key;
    assert_eq!(half(&first), half(&second));

    let back = json!({"requestId": "back", "recoveryCode": old});
    first.asks("accountKey.recover", back).await;
    assert_eq!(second.state().await["state"], "missing");
    for computer in [&first, &second] {
        for path in files(&computer.root.path().join("audit")) {
            let text = std::fs::read_to_string(path).unwrap();
            assert!(!text.contains(&old) && !text.contains(&new));
        }
    }
}

#[tokio::test]
async fn spec_keyrun_012_a_new_code_with_the_old_one_asks_nobody() {
    let (first, second, old) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    first.makes_a_code();
    let changes = json!({"requestId": "change", "code": old});
    first.asks("accountKey.replaceCode", changes).await;
    first.settles().await;
    assert_eq!(second.state().await["state"], "changing");
    second.settles().await;
    let records = first.records();
    let mut replaced = records
        .iter()
        .filter(|one| one["action"] == "replace-recovery-code");
    assert_eq!(replaced.next().unwrap()["target"]["withTheOldCode"], true);
}

#[tokio::test]
async fn spec_keyrun_006_a_request_sent_twice_changes_the_key_once() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    has_a_key(&first).await;
    let made = first.records();
    let made = made
        .iter()
        .filter(|one| one["action"] == "make-account-key");
    assert_eq!(made.count(), 2);
    let other = json!({"requestId": "make", "on": false, "confirmed": true});
    has_code(
        &first,
        "accountKey.setServerAccess",
        other,
        "request_reused",
    )
    .await;
}

#[tokio::test]
async fn spec_keyrun_007_servers_open_things_only_after_the_person_confirmed() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    let on = |request: &str, confirmed: bool| json!({"requestId": request, "on": true, "confirmed": confirmed});
    has_code(
        &first,
        "accountKey.setServerAccess",
        on("a", false),
        "not_confirmed",
    )
    .await;
    assert_eq!(first.state().await["serverAccess"], false);
    first
        .asks("accountKey.setServerAccess", on("b", true))
        .await;
    assert_eq!(first.state().await["serverAccess"], true);
}

#[tokio::test]
async fn spec_keyrun_007_nessa_helps_only_after_the_person_confirmed() {
    let (cloud, first, second, code) = computers_and_clouds().await;
    let nessas = SealingSecret::from_bytes(Zeroizing::new([9; 32]));
    cloud.keys.helps(Some(nessas));
    has_a_key(&first).await;
    assert_eq!(first.state().await["nessaHelps"], false);
    let gets_in = |request: &str| json!({ "requestId": request });
    has_code(
        &second,
        "accountKey.recoverWithNessa",
        gets_in("early"),
        "nessa_cannot_help",
    )
    .await;
    let on = |request: &str, confirmed: bool| json!({"requestId": request, "on": true, "confirmed": confirmed});
    has_code(
        &first,
        "accountKey.setNessaHelp",
        on("a", false),
        "not_confirmed",
    )
    .await;
    assert_eq!(first.state().await["nessaHelps"], false);
    first.asks("accountKey.setNessaHelp", on("b", true)).await;
    assert_eq!(first.state().await["nessaHelps"], true);

    second
        .asks("accountKey.recoverWithNessa", gets_in("in"))
        .await;
    second.settles().await;
    let listed = first.asks("accountKey.listDevices", json!({})).await;
    let items = listed["items"].as_array().unwrap();
    let let_in: Vec<_> = items
        .iter()
        .filter(|one| one.get("letInByNessaAtMs").is_some())
        .map(|one| one["deviceId"].clone())
        .collect();
    assert_eq!(let_in, [json!(second.device())]);
    let done = |computer: &Computer, action: &str| {
        let records = computer.records();
        let of = |one: &&Value| one["action"] == action && one["outcome"] == "done";
        records.iter().filter(of).count()
    };
    assert_eq!(done(&first, "set-nessa-help"), 1);
    assert_eq!(done(&second, "get-in-with-nessa"), 1);

    let removes = json!({"requestId": "out", "deviceId": second.device(), "code": code});
    first.asks("accountKey.removeDevice", removes).await;
    first.settles().await;
    assert_eq!(first.state().await["nessaHelps"], false);
    has_code(
        &second,
        "accountKey.recoverWithNessa",
        gets_in("back"),
        "nessa_cannot_help",
    )
    .await;
}

#[tokio::test]
async fn spec_keyrun_007_where_nessa_offers_no_help_no_key_is_made_for_it() {
    let (first, _, _) = two_computers().await;
    assert!(first.state().await.get("nessaHelps").is_none());
    let asked = json!({"requestId": "make", "nessaHelps": true});
    has_code(&first, "accountKey.create", asked, "nessa_cannot_help").await;
    assert_eq!(first.state().await["state"], "none");
}

#[tokio::test]
async fn spec_keyrun_008_the_history_names_who_did_what_and_holds_no_secret() {
    let (first, second, code) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    let records = first.records();
    let context = first.session.context();
    for action in ["make-account-key", "let-in"] {
        let of: Vec<_> = records
            .iter()
            .filter(|one| one["action"] == action)
            .collect();
        let outcomes: Vec<_> = of
            .iter()
            .map(|one| one["outcome"].as_str().unwrap())
            .collect();
        assert_eq!(of.len(), 2, "{action}");
        assert!(outcomes.contains(&"requested") && outcomes.contains(&"done"));
        assert_eq!(of[0]["operationId"], of[1]["operationId"]);
        for one in of {
            assert_eq!(
                one["initiator"]["principalId"],
                context.principal_id().as_str()
            );
            assert_eq!(
                one["initiator"]["credentialId"],
                context.credential_id().as_str()
            );
            assert_eq!(one["account"], USER);
            assert_eq!(one["observedAtMs"], NOW_MS);
        }
    }
    let let_in = records
        .iter()
        .find(|one| one["action"] == "let-in")
        .unwrap();
    assert_eq!(let_in["target"]["device"], second.device());
    for computer in [&first, &second] {
        let token = computer.token().await.unwrap();
        let texts = files(&computer.root.path().join("audit"));
        for path in texts {
            let text = std::fs::read_to_string(path).unwrap();
            assert!(!text.contains(token.as_str()) && !text.contains(&code));
        }
    }
}

#[tokio::test]
async fn spec_keyrun_001_signing_out_ends_what_the_methods_answer_for() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    first.connections.disconnect(cloud_caller()).await.unwrap();
    has_code(
        &first,
        "accountKey.getStatus",
        json!({}),
        "cloud_not_connected",
    )
    .await;
}

#[tokio::test]
async fn spec_keyrun_001_a_sign_out_whose_history_failed_still_ends_the_answers() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    first
        .cloud_audit
        .refuses_the_end
        .store(true, Ordering::SeqCst);
    assert!(first.connections.disconnect(cloud_caller()).await.is_err());
    assert!(first.token().await.is_none());
    has_code(
        &first,
        "accountKey.getStatus",
        json!({}),
        "cloud_not_connected",
    )
    .await;
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_009_names_never_hold_up_an_approval_and_are_asked_for_sparingly() {
    let (first, second, _) = two_computers().await;
    has_a_key(&first).await;
    shows_numbers(&first, &second).await;
    first.names.asked.store(0, Ordering::SeqCst);
    let name = |rows: &Value| rows["items"][0]["deviceName"].as_str().unwrap().to_owned();
    let device = second.device();
    let fallback = format!("Device {}", &device[device.len() - 4..]);
    let asks = || first.asks("accountKey.listApprovals", json!({}));
    let asked = || first.names.asked.load(Ordering::SeqCst);
    assert_eq!(name(&asks().await), fallback);
    assert_eq!(asked(), 0);
    first.names.calls(&second.device(), "Studio");
    first.time.set(NOW_MS + 30_000);
    assert_eq!(name(&asks().await), "Studio");
    first.time.set(NOW_MS + 300_000);
    assert_eq!(name(&asks().await), "Studio");
    assert_eq!(asked(), 1);
    first.names.never_answers.store(true, Ordering::SeqCst);
    first.time.set(NOW_MS + 330_000);
    assert_eq!(name(&asks().await), "Studio");
    assert_eq!(asked(), 2);
    first
        .cloud_audit
        .never_answers
        .store(true, Ordering::SeqCst);
    let slow_sign_out = first.connections.disconnect(cloud_caller());
    let listing = async {
        tokio::task::yield_now().await;
        tokio::time::timeout(Duration::from_secs(4), asks()).await
    };
    tokio::select! {
        biased;
        _ = slow_sign_out => panic!("the sign-out ended"),
        rows = listing => assert_eq!(name(&rows.unwrap()), "Studio"),
    }
}

#[tokio::test]
async fn spec_ndev_070_a_device_without_the_key_is_signed_out_from_settings() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    first.names.calls("device_phone", "Pixel");
    let shown = first.asks("accountKey.listDevices", json!({})).await["items"].clone();
    let phone = json!({"deviceId": "device_phone", "name": "Pixel", "kind": "computer", "thisDevice": false, "opens": false, "signedIn": true});
    assert_eq!(shown.as_array().unwrap().len(), 2);
    assert_eq!(shown[1], phone);

    let asked = json!({"requestId": "out", "deviceId": "device_phone"});
    let done = first.asks("accountKey.signOutDevice", asked).await;
    assert_eq!(done["requestId"], "out");
    assert_eq!(done["status"]["state"], "ready");
    let left = first.asks("accountKey.listDevices", json!({})).await["items"].clone();
    assert_eq!(left.as_array().unwrap().len(), 1);
    let own = json!({"requestId": "own", "deviceId": first.device()});
    let refused = first.answers("accountKey.signOutDevice", own).await;
    assert_eq!(
        refused["error"],
        json!({"code": "invalid_request", "applied": "unknown"})
    );
}

#[tokio::test]
async fn spec_ndev_071_a_colleague_signs_no_device_out_and_that_is_on_record() {
    let (mut first, _, _) = two_computers().await;
    has_a_key(&first).await;
    first.names.calls("device_phone", "Pixel");
    first.is_used_by_a_colleague();
    let asked = json!({"requestId": "out", "deviceId": "device_phone"});
    has_code(&first, "accountKey.signOutDevice", asked, "not_allowed").await;
    assert_eq!(first.names.listed.lock().unwrap().len(), 1);
    let refused = CloudAuditEvent::DeviceRemovalFailed {
        device: "device_phone".into(),
        cause: "not_allowed",
    };
    assert_eq!(
        first.cloud_audit.events.lock().unwrap().last(),
        Some(&refused)
    );
}

#[tokio::test]
async fn spec_keyrun_001_no_list_is_given_after_signing_out_while_names_were_read() {
    let (first, second, _) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    first.time.set(NOW_MS + 30_000);
    first.names.at_list.store(true, Ordering::SeqCst);
    let (refused, ()) = tokio::join!(first.refuses("accountKey.listDevices", json!({})), async {
        first.names.reached.notified().await;
        first.connections.disconnect(cloud_caller()).await.unwrap();
        first.names.go_on.notify_one();
    });
    assert_eq!(refused, "cloud_not_connected");
}

#[test]
fn spec_keyrun_010_a_list_longer_than_a_page_is_read_once_each() {
    let rows: Vec<_> = (0..120)
        .rev()
        .map(|number| AccountDeviceView {
            named: NamedDevice {
                device: format!("device_{number}"),
                name: format!("Computer {number}"),
                kind: NamedKind::Computer,
            },
            is_this_one: false,
            opens: Some(true),
            let_in_by_nessa_ms: None,
            is_signed_in: true,
        })
        .collect();
    let mut cursor: Option<String> = None;
    let mut read = Vec::new();
    loop {
        let (page, next) = the_page_after(rows.clone(), cursor.as_deref());
        assert!(page.len() <= 50);
        read.extend(page);
        cursor = next;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(read, rows);
    let (exactly, next) = the_page_after(rows[..50].to_vec(), None);
    assert_eq!((exactly.len(), next), (50, None));
}

const ROOM: &str = "room_00000000000000000000000000000001";
const PAGE: &str = "page_00000000000000000000000000000001";
const OTHER_ROOM: &str = "room_00000000000000000000000000000002";

fn publisher() -> Publisher {
    Publisher {
        organization: "organization".into(),
        principal: "person".into(),
        credential: "credential".into(),
        agent: None,
    }
}

fn page_keys(computer: &Computer) -> AccountPageKeys {
    AccountPageKeys::new(Some(computer.keeper.clone()))
}

#[tokio::test]
async fn spec_pagepub_016_every_computer_of_the_person_gets_the_rooms_one_key() {
    let (first, second, _) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    let of = async |computer: &Computer, room: &str| {
        let keys = page_keys(computer);
        keys.ready(&publisher(), USER).await.unwrap();
        keys.key_for_room(&publisher(), USER, room).await.unwrap()
    };
    let made = of(&first, ROOM).await;
    assert_eq!(made.key.key, key_for_room(ROOM));
    for again in [of(&first, ROOM).await, of(&second, ROOM).await] {
        assert_eq!(again.key, made.key);
        assert_eq!(again.secret.expose(), made.secret.expose());
    }
    let other = of(&second, OTHER_ROOM).await;
    assert_ne!(other.key.key, made.key.key);
    assert_ne!(other.secret.expose(), made.secret.expose());

    let makes = first.records();
    let named = makes
        .iter()
        .filter(|record| record.to_string().contains(&made.key.key));
    assert!(named.clone().count() >= 2);
    for record in named {
        assert!(record.to_string().contains("credential"));
    }
}

#[tokio::test]
async fn spec_pagepub_016_without_an_account_key_here_nothing_is_made() {
    let (first, second, _) = two_computers().await;
    let refused = async |computer: &Computer, problem: KeyProblem| {
        let keys = page_keys(computer);
        assert_eq!(keys.ready(&publisher(), USER).await, Err(problem));
        let made = keys.key_for_room(&publisher(), USER, ROOM).await;
        assert_eq!(made.err(), Some(problem));
    };
    refused(&first, KeyProblem::Missing).await;
    has_a_key(&first).await;
    refused(&second, KeyProblem::Missing).await;
    first.vault.lock(&first.window.lease()).unwrap();
    refused(&first, KeyProblem::Locked).await;
    for computer in [&first, &second] {
        let records = computer.records();
        assert!(!records
            .iter()
            .any(|one| one["action"] == "make-artifact-key"));
    }
}

#[tokio::test]
async fn spec_pagepub_023_a_link_has_a_key_of_its_own_on_every_computer() {
    let (first, second, _) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    let keys = page_keys(&first);
    let made = keys
        .key_for_link(&publisher(), USER, PAGE, 3)
        .await
        .unwrap();
    let next = keys
        .key_for_link(&publisher(), USER, PAGE, 4)
        .await
        .unwrap();
    assert_ne!(next.key.key, made.key.key);
    assert_ne!(next.secret.expose(), made.secret.expose());
    let there = page_keys(&second);
    let read = async |page: &str, key: &KeyRef| {
        let found = there.key_in_link(&publisher(), USER, USER, page, key).await;
        found.map(|found| found.secret.expose().to_vec())
    };
    let secret = made.secret.expose().to_vec();
    assert_eq!(read(PAGE, &made.key).await, Ok(secret));
    let of_room = there.key_for_room(&publisher(), USER, ROOM).await.unwrap();
    for (page, key) in [("page_other", &made.key), (PAGE, &of_room.key)] {
        assert_eq!(read(page, key).await, Err(KeyProblem::Unavailable));
    }
}

#[tokio::test]
async fn spec_pagepub_016_a_key_is_only_for_the_account_that_publishes() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    let keys = page_keys(&first);
    let before = first.records().len();
    let someone = "user_someone_else";
    assert_eq!(
        keys.ready(&publisher(), someone).await,
        Err(KeyProblem::NotConnected)
    );
    let made = keys.key_for_room(&publisher(), someone, ROOM).await;
    assert_eq!(made.err(), Some(KeyProblem::NotConnected));
    assert_eq!(first.records().len(), before);
}

#[tokio::test]
async fn spec_pagepub_016_what_was_known_before_is_not_enough_to_say_yes() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    let ready = async |computer: &Computer| page_keys(computer).ready(&publisher(), USER).await;
    assert_eq!(ready(&first).await, Ok(()));
    first.service.fail_next([Fault::SignedOut]);
    assert_eq!(ready(&first).await, Err(KeyProblem::NotConnected));
    first.service.fail_next([Fault::SlowDown]);
    for _ in 0..2 {
        assert_eq!(ready(&first).await, Err(KeyProblem::Unavailable));
        assert_eq!(first.state().await["state"], "ready");
    }
    let off = AccountPageKeys::new(None);
    let told = off.ready(&publisher(), USER).await;
    assert_eq!(told, Err(KeyProblem::Unavailable));
}

#[tokio::test]
async fn spec_pagepub_016_a_computer_that_was_removed_makes_no_key() {
    let (first, second, code) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    let removes = json!({"requestId": "gone", "deviceId": first.device(), "code": code});
    second.asks("accountKey.removeDevice", removes).await;
    let keys = page_keys(&first);
    assert_eq!(
        keys.ready(&publisher(), USER).await,
        Err(KeyProblem::Missing)
    );
}

#[tokio::test]
async fn spec_pagepub_016_a_key_is_made_only_on_record_with_the_agent_that_asked() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    let keys = page_keys(&first);
    let agent = Publisher {
        agent: Some("codex".into()),
        ..publisher()
    };
    keys.key_for_room(&agent, USER, ROOM).await.unwrap();
    let makes = first.records();
    let mut makes = makes
        .iter()
        .filter(|record| record["action"] == "make-artifact-key");
    assert!(makes.clone().count() > 0);
    assert!(makes.all(|record| record["initiator"]["agentId"] == "codex"));

    let audit = first.root.path().join("audit");
    std::fs::rename(&audit, first.root.path().join("audit-before")).unwrap();
    std::fs::write(&audit, "in the way").unwrap();
    let told = keys.ready(&agent, USER).await;
    assert_eq!(told, Err(KeyProblem::AuditUnavailable));
    let made = keys.key_for_room(&agent, USER, OTHER_ROOM).await;
    assert_eq!(made.err(), Some(KeyProblem::AuditUnavailable));
}
