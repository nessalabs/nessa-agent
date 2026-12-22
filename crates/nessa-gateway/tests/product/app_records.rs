use super::*;
use crate::installed_apps::application::{
    AppsAudit, AppsEvent, AppsRecord, AuditUnavailable, SetupChoice,
};
use crate::installed_apps::infrastructure::{CedarAppVersionPolicy, SqliteAppStore};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_app_package::{InlineAsset, InlinePackage, MAX_PAGE_RECORDS, MAX_RECORD_KEY_BYTES};
use nessa_apps_core::record::MAX_RECORD_BYTES;
use nessa_auth::application::app_credential::AppCapability;
use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Kept {
    events: Mutex<Vec<AppsEvent>>,
    refuses: Mutex<bool>,
}

impl AppsAudit for Kept {
    fn record(&self, record: &AppsRecord) -> Result<(), AuditUnavailable> {
        if *self.refuses.lock().unwrap() {
            return Err(AuditUnavailable);
        }
        self.events.lock().unwrap().push(record.event.clone());
        Ok(())
    }
}

fn package(id: &str) -> InlinePackage {
    let page = b"<p>lab</p>";
    let manifest = json!({
        "schemaVersion": 1, "appId": id, "packageVersion": "1.0.0",
        "entrypoint": "index.html",
        "assets": [{
            "path": "index.html",
            "sizeBytes": page.len(),
            "sha256": hex::encode(Sha256::digest(page)),
        }],
        "requestedCapabilities": ["records"],
    });
    InlinePackage {
        manifest_base64: STANDARD.encode(serde_json::to_vec(&manifest).unwrap()),
        assets: vec![InlineAsset {
            path: "index.html".into(),
            bytes_base64: STANDARD.encode(page),
        }],
    }
}

fn person() -> AppsCaller {
    AppsCaller {
        organization_id: "org".into(),
        principal_id: "owner".into(),
        credential_id: "desktop".into(),
        audience_id: "gateway".into(),
    }
}

struct Lab {
    _folder: tempfile::TempDir,
    apps: InstalledApps,
    audit: Arc<Kept>,
}

async fn lab(ids: &[&str]) -> Lab {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    let audit = Arc::new(Kept::default());
    let apps = InstalledApps::new(
        Box::new(SqliteAppStore::open(&root.join("apps.sqlite3")).unwrap()),
        audit.clone(),
        Arc::new(CedarAppVersionPolicy::new().unwrap()),
        crate::product::listing_fits,
        crate::product::catalogue_fits,
    );
    for id in ids {
        let package = package(id);
        let digest = apps.review(&package).await.unwrap().digest;
        apps.install_new(
            person(),
            format!("install-{id}"),
            &package,
            &digest,
            SetupChoice::default(),
        )
        .await
        .unwrap();
    }
    audit.events.lock().unwrap().clear();
    Lab {
        _folder: folder,
        apps,
        audit,
    }
}

impl Lab {
    async fn sent(&self, app: &str, method: &str, params: Value) -> OutgoingMessage {
        let frame = RequestFrame::new("1", method, &params).unwrap();
        let app = ExtensionAppId::new(app).unwrap();
        answer(&self.apps, &app, person(), frame).await
    }

    async fn call(&self, app: &str, method: &str, params: Value) -> Value {
        let OutgoingMessage::Response(response) = self.sent(app, method, params).await else {
            panic!("not a response");
        };
        match response.error {
            Some(error) => json!({"code": error.code, "details": error.details}),
            None => response.payload.unwrap(),
        }
    }
}

#[tokio::test]
async fn spec_plugrec_003_page_writes_and_lists() {
    let lab = lab(&["lab"]).await;
    let written = lab
        .call(
            "lab",
            "record.write",
            json!({"key": "experiments/a", "json": "{\"name\":\"A\"}", "ifRevision": 0}),
        )
        .await;
    assert_eq!(written, json!({"revision": 1}));
    let listed = lab
        .call("lab", "record.list", json!({"prefix": "experiments/"}))
        .await;
    assert_eq!(
        listed,
        json!({
            "records": [{"key": "experiments/a", "json": "{\"name\":\"A\"}", "revision": 1}],
            "cursor": {"revision": 1, "deletions": 0},
            "more": false,
            "restarted": false,
        })
    );
    let changed = lab
        .call("lab", "record.list", json!({"after": listed["cursor"]}))
        .await;
    assert_eq!(changed["records"], json!([]));
    let conflict = lab
        .call(
            "lab",
            "record.write",
            json!({"key": "experiments/a", "json": "1", "ifRevision": 0}),
        )
        .await;
    assert_eq!(
        conflict,
        json!({"code": "app_record_conflict", "details": {"revision": 1}})
    );
    let deleted = lab
        .call(
            "lab",
            "record.delete",
            json!({"key": "experiments/a", "ifRevision": 1}),
        )
        .await;
    assert_eq!(deleted, json!({"deleted": true}));
    let read = lab
        .call("lab", "record.read", json!({"key": "experiments/a"}))
        .await;
    assert_eq!(read, json!({}));
}

#[tokio::test]
async fn spec_plugrec_003_other_app_sees_nothing() {
    let lab = lab(&["lab", "notes"]).await;
    lab.call("lab", "record.write", json!({"key": "a", "json": "1"}))
        .await;
    let listed = lab.call("notes", "record.list", json!({})).await;
    assert_eq!(listed["records"], json!([]));
    assert_eq!(
        lab.call("notes", "record.read", json!({"key": "a"})).await,
        json!({})
    );
    assert_eq!(
        lab.call("notes", "record.delete", json!({"key": "a"}))
            .await,
        json!({"deleted": false})
    );
    assert_eq!(
        lab.call("lab", "record.read", json!({"key": "a"})).await["record"]["json"],
        "1"
    );
}

#[tokio::test]
async fn spec_plugrec_004_invalid_refused() {
    let lab = lab(&["lab"]).await;
    for (method, params) in [
        ("record.write", json!({"key": "a//b", "json": "1"})),
        ("record.write", json!({"key": "a", "json": "nope"})),
        (
            "record.write",
            json!({"key": "a", "json": " ".repeat(MAX_RECORD_BYTES as usize) + "1"}),
        ),
        ("record.write", json!({"key": "a", "json": "1", "app": "x"})),
        ("record.read", json!({"key": ""})),
        ("record.delete", json!({"key": "/"})),
        ("record.list", json!({"prefix": "a"})),
    ] {
        let refused = lab.call("lab", method, params).await;
        assert_eq!(refused["code"], "invalid_request", "{method}");
    }
    assert_eq!(
        lab.call("lab", "record.list", json!({})).await["records"],
        json!([])
    );
    assert_eq!(
        lab.call("gone", "record.write", json!({"key": "a", "json": "1"}))
            .await["code"],
        "app_not_installed"
    );
}

#[tokio::test]
async fn spec_plugrec_004_the_widest_write_and_page_fit_one_frame() {
    let lab = lab(&["lab"]).await;
    let widest = format!("\"{}\"", "\\\"".repeat((MAX_RECORD_BYTES as usize - 2) / 2));
    for at in 0..3 {
        let key = format!("{at}{}", "k".repeat(MAX_RECORD_KEY_BYTES - 1));
        let params = json!({"key": key, "json": widest, "ifRevision": 0});
        let frame = RequestFrame::new(&"i".repeat(256), "record.write", &params).unwrap();
        assert!(serde_json::to_string(&frame).unwrap().len() <= MAX_PAYLOAD_BYTES as usize);
        assert_eq!(
            lab.call("lab", "record.write", params).await["revision"],
            at + 1
        );
    }
    for at in 0..300 {
        lab.call(
            "lab",
            "record.write",
            json!({"key": format!("s/{at}{}", "k".repeat(200)), "json": "\"\""}),
        )
        .await;
    }
    let mut after = Value::Null;
    let mut seen = 0;
    loop {
        let params = match &after {
            Value::Null => json!({}),
            after => json!({"after": after}),
        };
        let sent = lab.sent("lab", "record.list", params.clone()).await;
        let text = sent.to_wire_text().unwrap();
        assert!(sent.is_success(), "{text}");
        assert!(text.len() + 256 <= MAX_PAYLOAD_BYTES as usize);
        let page = lab.call("lab", "record.list", params).await;
        seen += page["records"].as_array().unwrap().len();
        if page["more"] == false {
            break;
        }
        after = page["cursor"].clone();
    }
    assert_eq!(seen, 303);
}

#[tokio::test]
async fn spec_plugrec_007_delete_audited() {
    let lab = lab(&["lab"]).await;
    lab.call("lab", "record.write", json!({"key": "a", "json": "1"}))
        .await;
    assert_eq!(*lab.audit.events.lock().unwrap(), []);
    lab.call("lab", "record.delete", json!({"key": "a"})).await;
    assert_eq!(
        *lab.audit.events.lock().unwrap(),
        [
            AppsEvent::RecordDeleteRequested {
                key: "a".into(),
                revision: 1
            },
            AppsEvent::RecordDeleted {
                key: "a".into(),
                revision: Some(1)
            },
        ]
    );
    lab.call("lab", "record.write", json!({"key": "b", "json": "1"}))
        .await;
    lab.audit.events.lock().unwrap().clear();
    let refused = lab
        .call("lab", "record.delete", json!({"key": "b", "ifRevision": 1}))
        .await;
    assert_eq!(refused["details"], json!({"revision": 2}));
    assert_eq!(
        lab.audit.events.lock().unwrap().last(),
        Some(&AppsEvent::RecordDeleteFailed {
            key: "b".into(),
            revision: 2,
            reason: "conflict"
        })
    );
}

#[tokio::test]
async fn spec_plugrec_007_delete_without_audit_refused() {
    let lab = lab(&["lab"]).await;
    lab.call("lab", "record.write", json!({"key": "a", "json": "1"}))
        .await;
    *lab.audit.refuses.lock().unwrap() = true;
    let refused = lab.call("lab", "record.delete", json!({"key": "a"})).await;
    assert_eq!(refused["code"], "apps_audit_unavailable");
    let kept = lab.call("lab", "record.read", json!({"key": "a"})).await;
    assert_eq!(kept["record"]["revision"], 1);
}

#[tokio::test]
async fn spec_plugrec_003_what_an_app_holds_is_what_the_person_left_on() {
    let lab = lab(&["lab"]).await;
    let app = ExtensionAppId::new("lab").unwrap();
    assert_eq!(
        lab.apps.holds(&app).await.unwrap(),
        [AppCapability::Records]
    );
    lab.call("lab", "record.write", json!({"key": "a", "json": "1"}))
        .await;
    for (request, on, held) in [
        ("off", false, &[][..]),
        ("on", true, &[AppCapability::Records][..]),
    ] {
        lab.apps
            .set_permission(
                person(),
                None,
                request.into(),
                app.clone(),
                AppCapability::Records,
                on,
            )
            .await
            .unwrap();
        assert_eq!(lab.apps.holds(&app).await.unwrap(), held);
    }
    let kept = lab.call("lab", "record.read", json!({"key": "a"})).await;
    assert_eq!(kept["record"]["revision"], 1);
    let gone = ExtensionAppId::new("gone").unwrap();
    assert_eq!(lab.apps.holds(&gone).await.unwrap(), []);
}

#[test]
fn spec_plugrec_004_the_schema_states_the_limits_the_store_holds() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
    let of = |name: &str| schema["$defs"][name]["properties"].clone();
    let write = of("AppRecordWriteParams");
    assert_eq!(write["key"]["maxLength"], MAX_RECORD_KEY_BYTES);
    assert_eq!(write["json"]["x-utf8MaxBytes"], MAX_RECORD_BYTES);
    assert_eq!(
        of("AppRecordListResult")["records"]["maxItems"],
        MAX_PAGE_RECORDS
    );
}
