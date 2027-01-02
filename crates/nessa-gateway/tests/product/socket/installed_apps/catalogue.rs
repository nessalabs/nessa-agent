use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_apps_core::shipped::{
    MAX_SHIPPED_DESCRIPTION_BYTES, MAX_SHIPPED_NAME_BYTES, MAX_SHIPPED_VERSIONS, SHIPPED,
};
use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;

async fn admin() -> (Window, AuthenticatedSession, Arc<Kept>, tempfile::TempDir) {
    owner(&nessa_types::permissions::owner(), MembershipRole::Admin).await
}

async fn call(
    state: &Window,
    session: &AuthenticatedSession,
    method: &str,
    params: Value,
) -> OutgoingMessage {
    dispatch(state, session, with("1", method, params)).await
}

async fn shaped(
    state: &Window,
    session: &AuthenticatedSession,
    app: &str,
    version: &str,
    shape: impl FnOnce(&mut Value),
) -> (Value, String) {
    let made = payload(
        call(
            state,
            session,
            "plugins.createStarter",
            json!({ "pluginId": app, "packageVersion": version }),
        )
        .await,
    );
    let mut manifest: Value = serde_json::from_slice(
        &STANDARD
            .decode(made["package"]["manifest"].as_str().unwrap())
            .unwrap(),
    )
    .unwrap();
    manifest["source"] = json!("apps.example.org");
    shape(&mut manifest);
    let mut package = made["package"].clone();
    package["manifest"] = json!(STANDARD.encode(serde_json::to_vec(&manifest).unwrap()));
    let review = payload(
        call(
            state,
            session,
            "plugins.review",
            json!({ "package": package }),
        )
        .await,
    );
    (package, review["digest"].as_str().unwrap().to_owned())
}

async fn catalogue(state: &Window, session: &AuthenticatedSession) -> Vec<Value> {
    payload(call(state, session, "plugins.listCatalog", json!({})).await)["items"]
        .as_array()
        .unwrap()
        .clone()
}

fn listed(entries: &[Value]) -> Vec<(String, String)> {
    entries
        .iter()
        .map(|entry| {
            (
                entry["pluginId"].as_str().unwrap().to_owned(),
                entry["trust"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn with_shipped(team: &[&str]) -> Vec<(String, String)> {
    let mut listed: Vec<_> = ["experiments", "imessage", "student-workspace", "workflows"]
        .iter()
        .map(|app| ((*app).to_owned(), "nessa".to_owned()))
        .chain(
            team.iter()
                .map(|app| ((*app).to_owned(), "team".to_owned())),
        )
        .collect();
    listed.sort();
    listed
}

#[test]
fn spec_plugin_018_the_catalogue_and_its_read_are_admitted_as_plugins_manage() {
    for method in ["plugins.listCatalog", "plugins.getCatalogPackage"] {
        assert_eq!(
            crate::product::method_list::action_for_method(method),
            Some("plugins.manage"),
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_plugin_018_a_session_without_plugins_manage_reads_no_catalogue() {
    let (state, session, _kept, _folder) =
        owner(&owner_without("plugins.manage"), MembershipRole::Admin).await;
    for (method, params) in [
        ("plugins.listCatalog", json!({})),
        (
            "plugins.getCatalogPackage",
            json!({ "pluginId": SHIPPED[0].app, "digest": SHIPPED[0].digest }),
        ),
    ] {
        assert_eq!(
            code_of(call(&state, &session, method, params).await),
            "not_allowed",
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_plugin_018_shipped_is_made_by_nessa() {
    let (state, session, _kept, _folder) = admin().await;
    let entries = catalogue(&state, &session).await;
    assert_eq!(listed(&entries), with_shipped(&[]));
    let shipped = &entries[2];
    assert_eq!(shipped["name"], json!(SHIPPED[0].name));
    assert_eq!(shipped["description"], json!(SHIPPED[0].description));
    assert_eq!(shipped["digest"], json!(SHIPPED[0].digest));
    assert_eq!(
        shipped["requestedCapabilities"],
        json!(["sessions.change", "issues.change", "artifacts.change"])
    );
    assert_eq!(shipped["desktop"], json!([]));
    let read = payload(
        call(
            &state,
            &session,
            "plugins.getCatalogPackage",
            json!({ "pluginId": SHIPPED[0].app, "digest": SHIPPED[0].digest }),
        )
        .await,
    );
    assert_eq!(read["review"]["trust"], json!("nessa"));
    assert_eq!(read["review"]["digest"], json!(SHIPPED[0].digest));
    assert!(
        read.get("package").is_none(),
        "a page past one frame is a transfer"
    );
    let package = read_back(&state, &session, &read["transfer"]).await;
    let reviewed = payload(
        call(
            &state,
            &session,
            "plugins.review",
            json!({ "package": package }),
        )
        .await,
    );
    assert_eq!(reviewed["trust"], json!("nessa"));
    assert_eq!(reviewed["digest"], json!(SHIPPED[0].digest));
}

#[tokio::test]
async fn spec_plugin_018_approval_keeps_bytes_and_the_catalogue_offers_them() {
    let (state, session, kept, _folder) = admin().await;
    let (package, digest) = shaped(&state, &session, "notes", "1.0.0", |_| {}).await;
    assert_eq!(
        payload(
            call(
                &state,
                &session,
                "plugins.setVersionApproved",
                json!({ "requestId": "a1", "pluginId": "notes", "digest": digest, "approved": true, "package": package }),
            )
            .await
        ),
        json!({ "requestId": "a1", "changed": true })
    );
    let (next, next_digest) = shaped(&state, &session, "notes", "1.1.0", |_| {}).await;
    let transfer = sent(&state, &session, &serde_json::to_vec(&next).unwrap()).await;
    assert_eq!(
        payload(
            call(
                &state,
                &session,
                "plugins.setVersionApproved",
                json!({ "requestId": "a2", "pluginId": "notes", "digest": next_digest, "approved": true, "transfer": transfer }),
            )
            .await
        ),
        json!({ "requestId": "a2", "changed": true })
    );
    let entries = catalogue(&state, &session).await;
    let shipped = |index: usize| {
        nessa_app_package::shipped_package(&SHIPPED[index])
            .unwrap()
            .manifest()
            .package_version()
            .to_string()
    };
    let (workspace, experiments, workflows, messages) =
        (shipped(0), shipped(1), shipped(2), shipped(3));
    assert_eq!(
        entries
            .iter()
            .map(|entry| (
                entry["name"].as_str().unwrap(),
                entry["packageVersion"].as_str().unwrap(),
                entry["trust"].as_str().unwrap()
            ))
            .collect::<Vec<_>>(),
        vec![
            (SHIPPED[1].name, experiments.as_str(), "nessa"),
            (SHIPPED[3].name, messages.as_str(), "nessa"),
            ("notes", "1.0.0", "team"),
            ("notes", "1.1.0", "team"),
            (SHIPPED[0].name, workspace.as_str(), "nessa"),
            (SHIPPED[2].name, workflows.as_str(), "nessa"),
        ]
    );
    assert!(entries[2].get("description").is_none());
    assert_eq!(entries[2]["digest"], json!(digest));
    let read = payload(
        call(
            &state,
            &session,
            "plugins.getCatalogPackage",
            json!({ "pluginId": "notes", "digest": digest }),
        )
        .await,
    );
    assert_eq!(
        read["package"], package,
        "the bytes read are the bytes approved"
    );
    assert_eq!(read["review"]["trust"], json!("team"));
    assert_eq!(kept.0.lock().unwrap().len(), 4);
}

#[tokio::test]
async fn spec_plugin_018_approval_digest_mismatch_keeps_nothing() {
    let (state, session, kept, _folder) = admin().await;
    let (package, digest) = shaped(&state, &session, "notes", "1.0.0", |_| {}).await;
    let (_, other) = shaped(&state, &session, "notes", "1.1.0", |_| {}).await;
    let (calendar, _) = shaped(&state, &session, "calendar", "1.0.0", |_| {}).await;
    for (app, named, bytes) in [
        ("notes", other.as_str(), &package),
        ("notes", digest.as_str(), &calendar),
    ] {
        assert_eq!(
            code_of(
                call(
                    &state,
                    &session,
                    "plugins.setVersionApproved",
                    json!({ "requestId": "a1", "pluginId": app, "digest": named, "approved": true, "package": bytes }),
                )
                .await
            ),
            "plugin_review_stale"
        );
    }
    for params in [
        json!({ "requestId": "a1", "pluginId": "notes", "digest": digest, "approved": true }),
        json!({ "requestId": "a1", "pluginId": "notes", "digest": digest, "approved": false, "package": package }),
        json!({ "requestId": "a1", "pluginId": "notes", "digest": digest, "approved": true, "package": package, "transfer": "00000000-0000-0000-0000-000000000000" }),
    ] {
        assert_eq!(
            code_of(call(&state, &session, "plugins.setVersionApproved", params).await),
            "invalid_request"
        );
    }
    assert!(kept.0.lock().unwrap().is_empty());
    assert_eq!(
        listed(&catalogue(&state, &session).await),
        with_shipped(&[])
    );
    let reviewed = payload(
        call(
            &state,
            &session,
            "plugins.review",
            json!({ "package": package }),
        )
        .await,
    );
    assert_eq!(reviewed["trust"], json!("local"));
}

#[tokio::test]
async fn spec_plugin_018_withdrawal_drops_bytes() {
    let (state, session, _kept, _folder) = admin().await;
    let (package, digest) = shaped(&state, &session, "notes", "1.0.0", |_| {}).await;
    payload(
        call(
            &state,
            &session,
            "plugins.setVersionApproved",
            json!({ "requestId": "a1", "pluginId": "notes", "digest": digest, "approved": true, "package": package }),
        )
        .await,
    );
    assert_eq!(
        payload(
            call(
                &state,
                &session,
                "plugins.setVersionApproved",
                json!({ "requestId": "a2", "pluginId": "notes", "digest": digest, "approved": false }),
            )
            .await
        ),
        json!({ "requestId": "a2", "changed": true })
    );
    assert_eq!(
        listed(&catalogue(&state, &session).await),
        with_shipped(&[])
    );
    let reviewed = payload(
        call(
            &state,
            &session,
            "plugins.review",
            json!({ "package": package }),
        )
        .await,
    );
    assert_eq!(
        reviewed["trust"],
        json!("local"),
        "an approval is one record"
    );
    assert_eq!(
        code_of(
            call(
                &state,
                &session,
                "plugins.getCatalogPackage",
                json!({ "pluginId": "notes", "digest": digest }),
            )
            .await
        ),
        "plugin_not_installed"
    );
}

#[tokio::test]
async fn spec_plugin_018_catalogue_leaves_out_installed_and_blocked() {
    let (state, session, _kept, _folder) = admin().await;
    let (notes, notes_digest) = shaped(&state, &session, "notes", "1.0.0", |_| {}).await;
    let (later, later_digest) = shaped(&state, &session, "notes", "1.1.0", |_| {}).await;
    let (sourced, sourced_digest) = shaped(&state, &session, "calendar", "1.0.0", |manifest| {
        manifest["source"] = json!("apps.example.com");
    })
    .await;
    for (request, package, digest, app) in [
        ("a1", &notes, &notes_digest, "notes"),
        ("a2", &later, &later_digest, "notes"),
        ("a3", &sourced, &sourced_digest, "calendar"),
    ] {
        payload(
            call(
                &state,
                &session,
                "plugins.setVersionApproved",
                json!({ "requestId": request, "pluginId": app, "digest": digest, "approved": true, "package": package }),
            )
            .await,
        );
    }
    payload(
        call(
            &state,
            &session,
            "plugins.setSourceBlocked",
            json!({ "requestId": "b1", "source": "example.com", "blocked": true }),
        )
        .await,
    );
    assert_eq!(
        listed(&catalogue(&state, &session).await),
        with_shipped(&["notes", "notes"])
    );
    payload(
        call(
            &state,
            &session,
            "plugins.install",
            json!({ "requestId": "i1", "package": notes, "reviewedDigest": notes_digest }),
        )
        .await,
    );
    assert_eq!(
        listed(&catalogue(&state, &session).await),
        with_shipped(&[]),
        "an app installed at any version is left out"
    );
    for (digest, app) in [(&later_digest, "notes"), (&sourced_digest, "calendar")] {
        assert_eq!(
            code_of(
                call(
                    &state,
                    &session,
                    "plugins.getCatalogPackage",
                    json!({ "pluginId": app, "digest": digest }),
                )
                .await
            ),
            "plugin_not_installed"
        );
    }
    payload(
        call(
            &state,
            &session,
            "plugins.uninstall",
            json!({ "requestId": "u1", "pluginId": "notes" }),
        )
        .await,
    );
    assert_eq!(
        listed(&catalogue(&state, &session).await).len(),
        SHIPPED.len() + 2
    );
    let read = payload(
        call(
            &state,
            &session,
            "plugins.getCatalogPackage",
            json!({ "pluginId": "notes", "digest": later_digest }),
        )
        .await,
    );
    assert_eq!(read["package"], later);
}

#[tokio::test]
async fn spec_plugin_018_the_largest_catalogue_fits_one_frame() {
    let (state, session, kept, _folder) = admin().await;
    let app = format!("a{}", "b".repeat(63));
    let mut approved = 0;
    let refused = loop {
        assert!(
            approved < nessa_app_package::MAX_APPROVED_VERSIONS,
            "never refused"
        );
        let version = format!("{approved:0>128}");
        let (package, digest) = shaped(&state, &session, &app, &version, |manifest| {
            manifest["requestedCapabilities"] =
                json!(nessa_types::app_rights::PluginRight::ALL
                    .map(|right| right.as_str())
                    .to_vec());
            manifest["desktop"] = json!(["notifications", "tray"]);
        })
        .await;
        let answer = call(
            &state,
            &session,
            "plugins.setVersionApproved",
            json!({ "requestId": format!("a{approved}"), "pluginId": app, "digest": digest, "approved": true, "package": package }),
        )
        .await;
        match answer {
            OutgoingMessage::Response(ref response) if response.ok => approved += 1,
            other => break (code_of(other), digest),
        }
    };
    assert_eq!(refused.0, "plugin_rule_limit_reached");
    assert!(approved > 0);
    let answer = call(&state, &session, "plugins.listCatalog", json!({})).await;
    let text = answer.to_wire_text().unwrap();
    assert!(text.len() <= MAX_PAYLOAD_BYTES as usize, "{}", text.len());
    let schema: Value =
        serde_json::from_str(nessa_product_values::schema::V1_JSON).unwrap();
    let entry = &schema["$defs"]["PluginCatalogueEntry"]["properties"];
    let bound = |field: &str| entry[field]["x-utf8MaxBytes"].as_u64().unwrap() as usize;
    assert_eq!(bound("name"), MAX_SHIPPED_NAME_BYTES);
    assert_eq!(bound("description"), MAX_SHIPPED_DESCRIPTION_BYTES);
    assert_eq!(
        bound("packageVersion"),
        nessa_app_package::MAX_PACKAGE_VERSION_BYTES
    );
    let another =
        bound("pluginId") + bound("name") + bound("description") + bound("packageVersion");
    assert!(
        text.len() + (MAX_SHIPPED_VERSIONS - SHIPPED.len()) * another
            <= MAX_PAYLOAD_BYTES as usize,
        "a full store leaves no room for the versions a later Nessa ships"
    );
    assert_eq!(
        payload(answer)["items"].as_array().unwrap().len(),
        approved + SHIPPED.len()
    );
    let last = kept.0.lock().unwrap().last().unwrap().event.clone();
    assert!(matches!(
        &last,
        nessa_installed_apps::application::AppsEvent::ApprovalChangeFailed {
            digest,
            reason: "team_rules_full",
            ..
        } if *digest == refused.1
    ));
    assert_eq!(
        code_of(
            call(
                &state,
                &session,
                "plugins.getCatalogPackage",
                json!({ "pluginId": app, "digest": refused.1 }),
            )
            .await
        ),
        "plugin_not_installed"
    );
}
