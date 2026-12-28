use std::sync::{Arc, Mutex};

use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_app_package::{
    read_record_value, InlineAsset, InlinePackage, RecordKey, RecordWriter, MAX_PAGE_RECORDS,
    MAX_RECORD_KEY_BYTES,
};
use nessa_apps_core::record::{MAX_RECORDS, MAX_RECORD_BYTES};
use nessa_auth_ports::domain::PrincipalId;
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{AdmittedAs, LaneSizes, Lanes, Refusal, WayIn};
use nessa_gateway_frame_core::Happened;
use nessa_gateway_work::installed_apps::{CedarAppVersionPolicy, SqliteAppStore};
use nessa_gateway_work::records::RecordsArea;
use nessa_installed_apps::application::{
    caller_of, AppsAudit, AppsCaller, AppsEvent, AppsRecord, AuditUnavailable, InstalledApps,
    SetupChoice,
};
use nessa_installed_apps::record::Expected;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, ResponseFrame, MAX_PAYLOAD_BYTES};
use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::PluginRight;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[derive(Default)]
struct Kept {
    events: Mutex<Vec<AppsEvent>>,
    asked: Mutex<Vec<(String, AppsCaller)>>,
    refuses: Mutex<bool>,
}

impl AppsAudit for Kept {
    fn record(&self, record: &AppsRecord) -> Result<(), AuditUnavailable> {
        if *self.refuses.lock().unwrap() {
            return Err(AuditUnavailable);
        }
        self.events.lock().unwrap().push(record.event.clone());
        self.asked
            .lock()
            .unwrap()
            .push((record.request_id.clone(), record.caller.clone()));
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
        "requestedCapabilities": ["records.change"],
    });
    InlinePackage {
        manifest_base64: STANDARD.encode(serde_json::to_vec(&manifest).unwrap()),
        assets: vec![InlineAsset {
            path: "index.html".into(),
            bytes_base64: STANDARD.encode(page),
        }],
    }
}

fn installer() -> AppsCaller {
    AppsCaller {
        organization_id: "org".into(),
        principal_id: "owner".into(),
        credential_id: "desktop".into(),
        audience_id: "gateway".into(),
    }
}

struct Lab {
    folder: tempfile::TempDir,
    apps: Arc<InstalledApps>,
    area: WayIn<StandInWire>,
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
        |_| true,
        |_| true,
    );
    for id in ids {
        let package = package(id);
        let digest = apps.review(&package).await.unwrap().digest;
        apps.install_new(
            installer(),
            format!("install-{id}"),
            &package,
            &digest,
            SetupChoice::default(),
        )
        .await
        .unwrap();
    }
    audit.events.lock().unwrap().clear();
    let apps = Arc::new(apps);
    let area = RecordsArea {
        apps: Some(apps.clone()),
    };
    Lab {
        folder,
        apps,
        area: WayIn::new(area.routes(), StandInWire::default()),
        audit,
    }
}

async fn asked(area: &WayIn<StandInWire>, admits: AdmittedAs, method: &str, params: Value) -> Told {
    let ends = Arc::new(KeptEnds::default());
    let session = person("lab-sign-in", "org");
    let request = area
        .request(method, "frame".into(), params, connected(session), ends)
        .expect("the area has the method");
    let lanes = Lanes::new(LaneSizes {
        requests: 1,
        controls: 1,
        record_reads: 1,
        upload_begins: 1,
        artifact_reads: 1,
        change_reads: 1,
        deletions: 1,
    });
    let admitted = area.admit(&lanes, request).expect("the lanes are free");
    let mut gate = StandInGate::default();
    gate.admits = Some(admits);
    area.answer(admitted, &gate).await
}

fn as_app(app: &str) -> AdmittedAs {
    AdmittedAs::App {
        app: ExtensionAppId::new(app).unwrap(),
        person: PrincipalId::new("owner").unwrap(),
        project: None,
    }
}

impl Lab {
    async fn told(&self, app: &str, method: &str, params: Value) -> Told {
        asked(&self.area, as_app(app), method, params).await
    }

    async fn call(&self, app: &str, method: &str, params: Value) -> Value {
        match self.told(app, method, params).await {
            Told::Answer(answer) => answer,
            Told::Refusal(refusal) => panic!("{method} was refused: {refusal:?}"),
        }
    }

    async fn refusal(&self, app: &str, method: &str, params: Value) -> Refusal {
        match self.told(app, method, params).await {
            Told::Refusal(refusal) => refusal,
            Told::Answer(answer) => panic!("{method} was answered: {answer}"),
        }
    }
}

#[tokio::test]
async fn spec_plugrec_003_page_writes_and_lists() {
    let lab = lab(&["lab"]).await;
    let written = lab
        .call(
            "lab",
            "records.set",
            json!({"key": "experiments/a", "json": "{\"name\":\"A\"}", "ifRevision": 0}),
        )
        .await;
    assert_eq!(written, json!({"revision": 1}));
    let listed = lab
        .call("lab", "records.list", json!({"prefix": "experiments/"}))
        .await;
    assert_eq!(
        listed,
        json!({
            "items": [{"key": "experiments/a", "json": "{\"name\":\"A\"}", "revision": 1}],
            "place": {"revision": 1, "deletions": listed["place"]["deletions"]},
            "more": false,
            "restarted": false,
        })
    );
    let changed = lab
        .call("lab", "records.list", json!({"after": listed["place"]}))
        .await;
    assert_eq!(changed["items"], json!([]));
    let conflict = lab
        .refusal(
            "lab",
            "records.set",
            json!({"key": "experiments/a", "json": "1", "ifRevision": 0}),
        )
        .await;
    assert_eq!(conflict.code, "revision_moved");
    assert_eq!(conflict.details, Some(json!({"revision": 1})));
    assert_eq!(conflict.happened, Happened::No);
    let deleted = lab
        .call(
            "lab",
            "records.delete",
            json!({"key": "experiments/a", "ifRevision": 1}),
        )
        .await;
    assert_eq!(deleted, json!({"deleted": true}));
    let read = lab
        .call("lab", "records.get", json!({"key": "experiments/a"}))
        .await;
    assert_eq!(read, json!({}));
}

#[tokio::test]
async fn spec_plugrec_003_other_app_sees_nothing() {
    let lab = lab(&["lab", "notes"]).await;
    lab.call("lab", "records.set", json!({"key": "a", "json": "1"}))
        .await;
    let listed = lab.call("notes", "records.list", json!({})).await;
    assert_eq!(listed["items"], json!([]));
    assert_eq!(
        lab.call("notes", "records.get", json!({"key": "a"})).await,
        json!({})
    );
    assert_eq!(
        lab.call("notes", "records.delete", json!({"key": "a"}))
            .await,
        json!({"deleted": false})
    );
    assert_eq!(
        lab.call("lab", "records.get", json!({"key": "a"})).await["record"]["json"],
        "1"
    );
}

#[tokio::test]
async fn spec_plugrec_004_invalid_refused() {
    let lab = lab(&["lab"]).await;
    for (method, params) in [
        ("records.set", json!({"key": "a//b", "json": "1"})),
        ("records.set", json!({"key": "a", "json": "nope"})),
        (
            "records.set",
            json!({"key": "a", "json": " ".repeat(MAX_RECORD_BYTES as usize) + "1"}),
        ),
        ("records.set", json!({"key": "a", "json": "1", "app": "x"})),
        ("records.get", json!({"key": ""})),
        ("records.delete", json!({"key": "/"})),
        ("records.list", json!({"prefix": "a"})),
    ] {
        let refused = lab.refusal("lab", method, params).await;
        assert_eq!(
            (refused.code, refused.happened),
            ("invalid_request", Happened::No),
            "{method}"
        );
    }
    assert_eq!(
        lab.call("lab", "records.list", json!({})).await["items"],
        json!([])
    );
    let refused = lab
        .refusal("gone", "records.set", json!({"key": "a", "json": "1"}))
        .await;
    assert_eq!(
        (refused.code, refused.happened),
        ("plugin_not_installed", Happened::No)
    );
    let refused = lab.refusal("gone", "records.list", json!({})).await;
    assert_eq!(
        (refused.code, refused.happened),
        ("plugin_not_installed", Happened::No)
    );
}

#[tokio::test]
async fn spec_plugrec_004_the_widest_write_and_page_fit_one_frame() {
    let lab = lab(&["lab"]).await;
    let widest = format!("\"{}\"", "\\\"".repeat((MAX_RECORD_BYTES as usize - 2) / 2));
    for at in 0..3 {
        let key = format!("{at}{}", "k".repeat(MAX_RECORD_KEY_BYTES - 1));
        let params = json!({"key": key, "json": widest, "ifRevision": 0});
        let frame = RequestFrame::new(&"i".repeat(256), "records.set", &params).unwrap();
        assert!(serde_json::to_string(&frame).unwrap().len() <= MAX_PAYLOAD_BYTES as usize);
        assert_eq!(
            lab.call("lab", "records.set", params).await["revision"],
            at + 1
        );
    }
    for at in 0..300 {
        lab.call(
            "lab",
            "records.set",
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
        let page = lab.call("lab", "records.list", params).await;
        let sent =
            OutgoingMessage::Response(ResponseFrame::success(&"i".repeat(256), &page).unwrap());
        assert!(sent.to_wire_text().unwrap().len() <= MAX_PAYLOAD_BYTES as usize);
        seen += page["items"].as_array().unwrap().len();
        if page["more"] == false {
            break;
        }
        after = page["place"].clone();
    }
    assert_eq!(seen, 303);
}

#[tokio::test]
async fn spec_plugrec_007_delete_audited() {
    let lab = lab(&["lab"]).await;
    lab.call("lab", "records.set", json!({"key": "a", "json": "1"}))
        .await;
    assert_eq!(*lab.audit.events.lock().unwrap(), []);
    lab.audit.asked.lock().unwrap().clear();
    lab.call("lab", "records.delete", json!({"key": "a"})).await;
    let by = caller_of(&person("lab-sign-in", "org"));
    assert_eq!(
        *lab.audit.asked.lock().unwrap(),
        [("frame".to_owned(), by.clone()), ("frame".to_owned(), by)]
    );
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
    lab.call("lab", "records.set", json!({"key": "b", "json": "1"}))
        .await;
    lab.audit.events.lock().unwrap().clear();
    let refused = lab
        .refusal(
            "lab",
            "records.delete",
            json!({"key": "b", "ifRevision": 1}),
        )
        .await;
    assert_eq!(refused.details, Some(json!({"revision": 2})));
    assert_eq!(refused.happened, Happened::No);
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
    lab.call("lab", "records.set", json!({"key": "a", "json": "1"}))
        .await;
    *lab.audit.refuses.lock().unwrap() = true;
    let refused = lab
        .refusal("lab", "records.delete", json!({"key": "a"}))
        .await;
    assert_eq!(
        (refused.code, refused.happened),
        ("audit_unavailable", Happened::Unknown)
    );
    let kept = lab.call("lab", "records.get", json!({"key": "a"})).await;
    assert_eq!(kept["record"]["revision"], 1);
}

#[tokio::test]
async fn spec_plugrec_003_what_an_app_holds_is_what_the_person_left_on() {
    let lab = lab(&["lab"]).await;
    let app = ExtensionAppId::new("lab").unwrap();
    assert_eq!(
        lab.apps.holds(&app).await.unwrap(),
        [PluginRight::RecordsChange]
    );
    lab.call("lab", "records.set", json!({"key": "a", "json": "1"}))
        .await;
    for (request, on, held) in [
        ("off", false, &[][..]),
        ("on", true, &[PluginRight::RecordsChange][..]),
    ] {
        lab.apps
            .set_permission(
                installer(),
                None,
                request.into(),
                app.clone(),
                PluginRight::RecordsChange,
                on,
            )
            .await
            .unwrap();
        assert_eq!(lab.apps.holds(&app).await.unwrap(), held);
    }
    let kept = lab.call("lab", "records.get", json!({"key": "a"})).await;
    assert_eq!(kept["record"]["revision"], 1);
    let gone = ExtensionAppId::new("gone").unwrap();
    assert_eq!(lab.apps.holds(&gone).await.unwrap(), []);
}

#[test]
fn spec_plugrec_004_the_schema_states_the_limits_the_store_holds() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../protocol/product/v1.json")).unwrap();
    let of = |name: &str| schema["$defs"][name]["properties"].clone();
    let write = of("RecordsSetParams");
    assert_eq!(write["key"]["maxLength"], MAX_RECORD_KEY_BYTES);
    assert_eq!(write["json"]["x-utf8MaxBytes"], MAX_RECORD_BYTES);
    assert_eq!(
        of("RecordsListResult")["items"]["maxItems"],
        MAX_PAGE_RECORDS
    );
}

#[tokio::test]
async fn spec_workarea_020_only_a_plugin_reaches_records() {
    let lab = lab(&["lab"]).await;
    lab.call("lab", "records.set", json!({"key": "a", "json": "1"}))
        .await;
    let owner = || PrincipalId::new("owner").unwrap();
    for admitted in [
        AdmittedAs::Owner,
        AdmittedAs::Grant {
            receiver: "phone".into(),
            policy_revision: 1,
        },
        AdmittedAs::Share {
            person: "bob".into(),
        },
        AdmittedAs::Visitor { person: owner() },
    ] {
        for (method, params) in [
            ("records.list", json!({})),
            ("records.get", json!({"key": "a"})),
            ("records.set", json!({"key": "a", "json": "2"})),
            ("records.delete", json!({"key": "a"})),
        ] {
            let told = asked(&lab.area, admitted.clone(), method, params).await;
            let Told::Refusal(refused) = told else {
                panic!("{method} was answered: {told:?}");
            };
            assert_eq!(
                (refused.code, refused.happened),
                ("not_allowed", Happened::No),
                "{method}"
            );
        }
    }
    let kept = lab.call("lab", "records.get", json!({"key": "a"})).await;
    assert_eq!(kept["record"]["json"], "1");
}

#[tokio::test]
async fn spec_workarea_020_a_gateway_without_plugins_offers_no_records() {
    let area = RecordsArea { apps: None };
    let area = WayIn::new(area.routes(), StandInWire::default());
    let told = asked(&area, as_app("lab"), "records.list", json!({})).await;
    let Told::Refusal(refused) = told else {
        panic!("it was answered: {told:?}");
    };
    assert_eq!(refused.code, "not_supported");
}

#[tokio::test]
async fn spec_workarea_020_a_store_that_fails_leaves_a_change_unknown() {
    let lab = lab(&["lab"]).await;
    lab.call("lab", "records.set", json!({"key": "a", "json": "1"}))
        .await;
    for file in std::fs::read_dir(lab.folder.path().join("private")).unwrap() {
        let path = file.unwrap().path();
        if path.is_file() {
            let long = std::fs::metadata(&path).unwrap().len() as usize;
            std::fs::write(&path, vec![7_u8; long]).unwrap();
        }
    }
    for (method, params, happened) in [
        ("records.list", json!({}), Happened::No),
        ("records.get", json!({"key": "a"}), Happened::No),
        (
            "records.set",
            json!({"key": "a", "json": "2"}),
            Happened::Unknown,
        ),
        ("records.delete", json!({"key": "a"}), Happened::Unknown),
    ] {
        let refused = lab.refusal("lab", method, params).await;
        assert_eq!(
            (refused.code, refused.happened),
            ("unavailable", happened),
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_plugrec_004_a_full_store_refuses_one_more_record() {
    let lab = lab(&["lab"]).await;
    let app = ExtensionAppId::new("lab").unwrap();
    for at in 0..MAX_RECORDS {
        lab.apps
            .write_record(
                app.clone(),
                RecordKey::new(format!("k/{at}")).unwrap(),
                read_record_value("1").unwrap(),
                Expected::Anything,
                RecordWriter::App,
            )
            .await
            .unwrap();
    }
    let refused = lab
        .refusal("lab", "records.set", json!({"key": "a", "json": "1"}))
        .await;
    assert_eq!(
        (refused.code, refused.happened),
        ("record_limit_reached", Happened::No)
    );
}
