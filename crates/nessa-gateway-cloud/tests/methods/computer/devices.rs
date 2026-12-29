use super::*;
use crate::methods::the_page_after;
use crate::nessa_cloud::directory::application::{AccountDeviceView, NamedDevice, NamedKind};

const LIST: &str = "cloudDevices.list";
const SIGN_OUT: &str = "cloudDevices.signOut";
const PHONE: &str = "device_phone";

async fn a_computer_and_a_phone() -> Computer {
    let (_, first, _) = two_computers().await;
    first.names.lists(&first.device(), "Old name", NOW_MS - 1);
    first.names.lists(PHONE, "Pixel", NOW_MS);
    first
}

#[tokio::test]
async fn spec_ndev_070_a_device_is_signed_out_from_settings() {
    let first = a_computer_and_a_phone().await;
    let shown = first.asks(LIST, json!({})).await;
    let phone = json!({"deviceId": PHONE, "name": "Pixel", "kind": "computer", "thisDevice": false, "signedInAtMs": NOW_MS});
    let own = json!({"deviceId": first.device(), "name": "Laptop 1", "kind": "computer", "thisDevice": true, "signedInAtMs": NOW_MS - 1});
    assert_eq!(shown, json!({"items": [phone, own]}));

    let asked = json!({"requestId": "out", "deviceId": PHONE});
    let done = first.asks(SIGN_OUT, asked).await;
    assert_eq!(done, json!({"requestId": "out", "deviceId": PHONE}));
    let left = first.asks(LIST, json!({})).await;
    assert_eq!(left, json!({"items": [own]}));
    let own = json!({"requestId": "own", "deviceId": first.device()});
    let refused = first.answers(SIGN_OUT, own).await;
    assert_eq!(
        refused["error"],
        json!({"code": "invalid_request", "applied": "unknown"})
    );
}

#[tokio::test]
async fn spec_ndev_071_a_colleague_signs_no_device_out_and_that_is_on_record() {
    let mut first = a_computer_and_a_phone().await;
    first.is_used_by_a_colleague();
    let asked = json!({"requestId": "out", "deviceId": PHONE});
    has_code(&first, SIGN_OUT, asked, "not_allowed").await;
    assert_eq!(first.names.listed.lock().unwrap().len(), 2);
    let refused = CloudAuditEvent::DeviceRemovalFailed {
        device: PHONE.into(),
        cause: "not_allowed",
    };
    assert_eq!(
        first.cloud_audit.events.lock().unwrap().last(),
        Some(&refused)
    );
}

#[tokio::test]
async fn spec_ndev_080_each_refusal_has_its_own_code() {
    let mut first = a_computer_and_a_phone().await;
    let out = || json!({"requestId": "out", "deviceId": PHONE});
    for (method, params) in [
        (LIST, json!({"extra": 1})),
        (LIST, json!({"after": ""})),
        (LIST, json!({"after": "not a cursor"})),
        (SIGN_OUT, json!({"requestId": "", "deviceId": PHONE})),
        (
            SIGN_OUT,
            json!({"requestId": "x".repeat(257), "deviceId": PHONE}),
        ),
        (SIGN_OUT, json!({"requestId": "out", "deviceId": "b c"})),
    ] {
        has_code(&first, method, params, "invalid_request").await;
    }
    first.connections.disconnect(cloud_caller()).await.unwrap();
    has_code(&first, LIST, json!({}), "cloud_not_connected").await;
    has_code(&first, SIGN_OUT, out(), "cloud_not_connected").await;
    first.vault.lock(&first.window.lease()).unwrap();
    has_code(&first, LIST, json!({}), "vault_locked").await;
    has_code(&first, SIGN_OUT, out(), "vault_locked").await;
    first.front.devices = None;
    has_code(&first, LIST, json!({}), "cloud_not_set_up").await;
}

#[tokio::test]
async fn spec_csign_001_a_sign_out_whose_history_failed_still_ends_the_answers() {
    let first = a_computer_and_a_phone().await;
    first
        .cloud_audit
        .refuses_the_end
        .store(true, Ordering::SeqCst);
    assert!(first.connections.disconnect(cloud_caller()).await.is_err());
    assert!(first.token().await.is_none());
    has_code(&first, LIST, json!({}), "cloud_not_connected").await;
}

#[tokio::test]
async fn spec_csign_001_no_list_is_given_after_signing_out_while_names_were_read() {
    let first = a_computer_and_a_phone().await;
    first.names.at_list.store(true, Ordering::SeqCst);
    let (refused, ()) = tokio::join!(first.refuses(LIST, json!({})), async {
        first.names.reached.notified().await;
        first.connections.disconnect(cloud_caller()).await.unwrap();
        first.names.go_on.notify_one();
    });
    assert_eq!(refused, "cloud_not_connected");
}

#[test]
fn spec_ndev_082_a_list_longer_than_a_page_is_read_once_each() {
    let rows: Vec<_> = (0..120)
        .rev()
        .map(|number| AccountDeviceView {
            named: NamedDevice {
                device: format!("device_{number}"),
                name: format!("Computer {number}"),
                kind: NamedKind::Computer,
            },
            is_this_one: false,
            signed_in_at_ms: number,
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
