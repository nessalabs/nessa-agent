use std::collections::BTreeMap;

use nessa_app_package::{
    lent_call_params, parse_manifest, verify_package, AssetIntegrityError, CommandSubject,
    DesktopRequest, InputRefused, InputType, LentTool, PackageError, PackageManifest,
    ServerRuntime, ViewOpens, ViewPlace, MAX_COMMANDS, MAX_FILES, MAX_MANIFEST_BYTES, MAX_TOOLS,
    MAX_VIEWS, MAX_VIEW_TITLE_CHARS,
};
use nessa_types::app_identity::ExtensionAppIdError;
use nessa_types::app_rights::PluginRight;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn declaration(path: &str, bytes: &[u8]) -> Value {
    json!({"path": path, "sizeBytes": bytes.len(), "sha256": hex::encode(Sha256::digest(bytes))})
}

fn manifest(assets: Vec<Value>) -> Value {
    json!({"schemaVersion": 1, "appId": "calendar", "packageVersion": "1.0.0", "entrypoint": "index.html", "requestedCapabilities": [], "assets": assets})
}

fn held() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([("index.html".into(), b"abc".to_vec())])
}

fn encoded(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

#[test]
fn returns_one_owned_record_with_the_exact_declared_assets() {
    let mut assets = held();
    assets.insert("assets/app.css".into(), b"body{}".to_vec());
    let manifest = encoded(&manifest(
        assets
            .iter()
            .map(|(path, bytes)| declaration(path, bytes))
            .collect(),
    ));
    let record = verify_package(manifest.clone(), assets).unwrap();
    assert_eq!(record.manifest().app_id().as_str(), "calendar");
    assert_eq!(record.manifest().entrypoint(), "index.html");
    assert_eq!(record.manifest().json(), manifest);
    assert_eq!(
        record.asset(record.manifest().entrypoint()),
        Some(b"abc".as_slice())
    );
    assert_eq!(record.asset("assets/app.css"), Some(b"body{}".as_slice()));
    assert_eq!(record.assets().count(), 2);
}

#[test]
fn refuses_unknown_fields_at_both_levels_and_duplicate_fields() {
    let baseline = manifest(vec![declaration("index.html", b"abc")]);
    for field in ["permissions", "credentials", "command", "grants"] {
        let mut input = baseline.clone();
        input[field] = json!([]);
        assert_eq!(
            verify_package(encoded(&input), held()).unwrap_err(),
            PackageError::MalformedManifest
        );
    }
    let mut input = baseline;
    input["assets"][0]["live"] = json!(true);
    assert_eq!(
        verify_package(encoded(&input), held()).unwrap_err(),
        PackageError::MalformedManifest
    );
    let duplicate = br#"{"schemaVersion":1,"schemaVersion":1,"appId":"calendar","packageVersion":"1","entrypoint":"index.html","requestedCapabilities":[],"assets":[]}"#;
    assert_eq!(
        verify_package(duplicate.to_vec(), held()).unwrap_err(),
        PackageError::MalformedManifest
    );
}

#[test]
fn refuses_an_unsupported_version_and_the_reserved_app_id() {
    let mut input = manifest(vec![declaration("index.html", b"abc")]);
    input["schemaVersion"] = json!(2);
    assert_eq!(
        verify_package(encoded(&input), held()).unwrap_err(),
        PackageError::UnsupportedVersion(2)
    );
    input["schemaVersion"] = json!(1);
    input["appId"] = json!("nessa");
    assert_eq!(
        verify_package(encoded(&input), held()).unwrap_err(),
        PackageError::InvalidAppId(ExtensionAppIdError::Reserved)
    );
}

#[test]
fn rejects_path_aliases_and_file_directory_conflicts() {
    for path in [
        "/x.js", "../x.js", "a/./x.js", "a//x.js", "x\\y.js", "x%2fy.js", "x.js?y", "A.js",
        "con.html", "x.",
    ] {
        let input = manifest(vec![
            declaration("index.html", b"abc"),
            declaration(path, b""),
        ]);
        assert_eq!(
            verify_package(encoded(&input), held()).unwrap_err(),
            PackageError::InvalidPath,
            "{path}"
        );
    }
    for path in ["index.html", "index.html/nested.js"] {
        let input = manifest(vec![
            declaration("index.html", b"abc"),
            declaration(path, b""),
        ]);
        assert_eq!(
            verify_package(encoded(&input), held()).unwrap_err(),
            PackageError::ConflictingPaths
        );
    }
}

#[test]
fn requires_a_declared_html_entrypoint_without_path_normalization() {
    let mut input = manifest(vec![
        declaration("index.html", b"abc"),
        declaration("app.js", b""),
    ]);
    for entry in ["missing.html", "app.js", "./index.html"] {
        input["entrypoint"] = json!(entry);
        assert_eq!(
            verify_package(encoded(&input), held()).unwrap_err(),
            PackageError::InvalidEntrypoint
        );
    }
}

#[test]
fn rejects_missing_extra_short_and_tampered_assets() {
    let input = encoded(&manifest(vec![declaration("index.html", b"abc")]));
    for (assets, expected) in [
        (BTreeMap::new(), PackageError::MissingAsset),
        (
            BTreeMap::from([
                ("index.html".into(), b"abc".to_vec()),
                ("extra.js".into(), vec![]),
            ]),
            PackageError::UndeclaredAsset,
        ),
        (
            BTreeMap::from([("index.html".into(), b"ab".to_vec())]),
            PackageError::AssetIntegrity(AssetIntegrityError::LengthMismatch),
        ),
        (
            BTreeMap::from([("index.html".into(), b"abd".to_vec())]),
            PackageError::AssetIntegrity(AssetIntegrityError::DigestMismatch),
        ),
    ] {
        assert_eq!(verify_package(input.clone(), assets).unwrap_err(), expected);
    }
}

#[test]
fn rejects_bad_digest_encoding() {
    let mut input = manifest(vec![declaration("index.html", b"abc")]);
    for digest in ["ab".to_string(), "g".repeat(64), "A".repeat(64)] {
        input["assets"][0]["sha256"] = json!(digest);
        assert_eq!(
            verify_package(encoded(&input), held()).unwrap_err(),
            PackageError::InvalidDigest
        );
    }
}

#[test]
fn applies_the_byte_ceiling_to_the_manifest_and_not_to_held_assets() {
    let mut assets =
        BTreeMap::from([("index.html".to_string(), vec![b'x'; MAX_MANIFEST_BYTES + 1])]);
    assets.extend((1..MAX_FILES).map(|i| (format!("asset-{i}.css"), vec![])));
    let input = encoded(&manifest(
        assets
            .iter()
            .map(|(path, bytes)| declaration(path, bytes))
            .collect(),
    ));
    assert!(verify_package(input.clone(), assets.clone()).is_ok());

    assets.insert("extra.css".into(), vec![]);
    assert_eq!(
        verify_package(input, assets).unwrap_err(),
        PackageError::TooManyFiles
    );
    assert_eq!(
        parse_manifest(vec![b' '; MAX_MANIFEST_BYTES + 1]).unwrap_err(),
        PackageError::ManifestTooLarge
    );
}

#[test]
fn parses_version_icon_and_unique_capability_declarations_before_assets() {
    let mut input = manifest(vec![
        declaration("index.html", b"abc"),
        declaration("icon.svg", b"icon"),
    ]);
    input["icon"] = json!("icon.svg");
    input["requestedCapabilities"] = json!([
        "sessions.read",
        "sessions.change",
        "issues.read",
        "records.change",
        "window.change"
    ]);
    let parsed = parse_manifest(encoded(&input)).unwrap();
    assert_eq!(parsed.package_version(), "1.0.0");
    assert_eq!(parsed.icon(), Some("icon.svg"));
    assert_eq!(parsed.requested_capabilities().len(), 5);
    assert!(parsed
        .requested_capabilities()
        .contains(&PluginRight::RecordsChange));
    assert_eq!(
        parsed.verify_held(held()).unwrap_err(),
        PackageError::MissingAsset
    );

    for invalid in [
        json!(["sessions.read", "sessions.read"]),
        json!(["list"]),
        json!(["admin"]),
        json!(["sessions.read", "sessions.change", "sessions.read"]),
    ] {
        input["requestedCapabilities"] = invalid;
        assert_eq!(
            parse_manifest(encoded(&input)).unwrap_err(),
            PackageError::InvalidRequestedCapabilities
        );
    }
    input["requestedCapabilities"] = json!([]);
    input["icon"] = json!("other.svg");
    assert_eq!(
        parse_manifest(encoded(&input)).unwrap_err(),
        PackageError::InvalidIcon
    );
}

#[test]
fn bounds_path_bytes_components_and_depth() {
    let longest = format!(
        "{}/{}/{}/{}",
        "a".repeat(64),
        "b".repeat(64),
        "c".repeat(64),
        "d".repeat(45)
    );
    let deepest = "a/b/c/d/e/f/g/h";
    for path in [&longest, deepest] {
        let input = manifest(vec![
            declaration("index.html", b"abc"),
            declaration(path, b""),
        ]);
        assert!(parse_manifest(encoded(&input)).is_ok());
    }
    for path in [
        format!("{longest}d"),
        "a".repeat(65),
        format!("{deepest}/i"),
    ] {
        let input = manifest(vec![
            declaration("index.html", b"abc"),
            declaration(&path, b""),
        ]);
        assert_eq!(
            parse_manifest(encoded(&input)).unwrap_err(),
            PackageError::InvalidPath
        );
    }
}

#[test]
fn refuses_positional_manifest_and_asset_arrays() {
    let asset = declaration("index.html", b"abc");
    let positional_manifest = json!([1, "calendar", "1", "index.html", null, [], [asset]]);
    let positional_asset = json!(["index.html", 3, asset["sha256"]]);
    for input in [positional_manifest, manifest(vec![positional_asset])] {
        assert_eq!(
            parse_manifest(encoded(&input)).unwrap_err(),
            PackageError::MalformedManifest
        );
    }
}

#[test]
fn refuses_more_than_128_manifest_declarations_before_held_verification() {
    let mut assets = vec![declaration("index.html", b"")];
    assets.extend((1..128).map(|index| declaration(&format!("{index}.css"), b"")));
    assert!(parse_manifest(encoded(&manifest(assets.clone()))).is_ok());
    assets.push(declaration("extra.css", b""));
    assert_eq!(
        parse_manifest(encoded(&manifest(assets))).unwrap_err(),
        PackageError::TooManyFiles
    );
}

fn with_server(entry: &str, runtime: &str) -> (Vec<u8>, BTreeMap<String, Vec<u8>>) {
    let mut assets = held();
    assets.insert("server/main.mjs".into(), b"export {}".to_vec());
    assets.insert("server/main.ts".into(), b"export {}".to_vec());
    assets.insert("server/notes.txt".into(), b"hi".to_vec());
    let mut input = manifest(
        assets
            .iter()
            .map(|(path, bytes)| declaration(path, bytes))
            .collect(),
    );
    input["server"] = json!({"entry": entry, "runtime": runtime});
    input["requestedCapabilities"] = json!(["sessions.read"]);
    (encoded(&input), assets)
}

#[test]
fn reads_a_declared_server_entry_run_by_node_or_bun() {
    let (manifest, assets) = with_server("server/main.mjs", "node");
    let record = verify_package(manifest, assets).unwrap();
    let server = record.manifest().server().unwrap();
    assert_eq!(server.entry(), "server/main.mjs");
    assert_eq!(server.runtime(), ServerRuntime::Node);
    let (manifest, assets) = with_server("server/main.ts", "bun");
    let record = verify_package(manifest, assets).unwrap();
    assert_eq!(
        record.manifest().server().unwrap().runtime(),
        ServerRuntime::Bun
    );
    let plain = encoded(&manifest_of_held());
    assert!(verify_package(plain, held())
        .unwrap()
        .manifest()
        .server()
        .is_none());
}

fn manifest_of_held() -> Value {
    manifest(vec![declaration("index.html", b"abc")])
}

#[test]
fn refuses_a_server_that_is_not_a_declared_script_for_its_runtime() {
    for (entry, runtime) in [
        ("server/main.mjs", "deno"),
        ("server/main.mjs", "Node"),
        ("server/main.ts", "node"),
        ("server/notes.txt", "node"),
        ("server/missing.mjs", "node"),
        ("index.html", "node"),
    ] {
        let (manifest, assets) = with_server(entry, runtime);
        assert_eq!(
            verify_package(manifest, assets).unwrap_err(),
            PackageError::InvalidServer,
            "{entry} {runtime}"
        );
    }
    let (manifest, assets) = with_server("server/main.mjs", "node");
    let mut input: Value = serde_json::from_slice(&manifest).unwrap();
    input["requestedCapabilities"] = json!([]);
    assert_eq!(
        verify_package(encoded(&input), assets).unwrap_err(),
        PackageError::InvalidServer
    );
    let (manifest, assets) = with_server("server/main.mjs", "node");
    let mut input: Value = serde_json::from_slice(&manifest).unwrap();
    input["server"]["args"] = json!(["--inspect"]);
    assert_eq!(
        verify_package(encoded(&input), assets).unwrap_err(),
        PackageError::MalformedManifest
    );
}

#[test]
fn a_dynamic_starter_holds_its_server_and_asks_for_what_it_uses() {
    let starter = nessa_app_package::scaffold_package(
        "notes".into(),
        "1.0.0".into(),
        Some(ServerRuntime::Bun),
    )
    .unwrap();
    let server = starter.manifest().server().unwrap();
    assert_eq!(server.runtime(), ServerRuntime::Bun);
    let main = std::str::from_utf8(starter.asset(server.entry()).unwrap()).unwrap();
    assert!(main.contains("from \"@nessa/client\""));
    assert!(main.contains("sessions.create({ sessionId: id })"));
    assert!(!main.contains("conversation"));
    assert_eq!(
        starter
            .manifest()
            .requested_capabilities()
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [PluginRight::SessionsChange,]
    );
    assert!(starter
        .manifest()
        .desktop()
        .contains(&DesktopRequest::LocalCode));
    let plain_asks = nessa_app_package::scaffold_package("notes".into(), "1.0.0".into(), None)
        .unwrap()
        .manifest()
        .desktop()
        .clone();
    assert!(plain_asks.is_empty());
    nessa_app_package::scaffold_inline_package(
        "notes".into(),
        "1.0.0".into(),
        Some(ServerRuntime::Node),
    )
    .unwrap();
    let plain = nessa_app_package::scaffold_package("notes".into(), "1.0.0".into(), None).unwrap();
    assert!(plain.manifest().server().is_none());
    assert!(plain.manifest().requested_capabilities().is_empty());
}

#[test]
fn a_manifest_may_ask_for_notifications_and_a_tray_item_and_nothing_else() {
    let mut input = manifest(vec![declaration("index.html", b"abc")]);
    assert!(parse_manifest(encoded(&input))
        .unwrap()
        .desktop()
        .is_empty());
    input["desktop"] = json!(["tray", "notifications"]);
    let parsed = parse_manifest(encoded(&input)).unwrap();
    assert_eq!(
        parsed.desktop().iter().copied().collect::<Vec<_>>(),
        [DesktopRequest::Notifications, DesktopRequest::Tray]
    );
    for invalid in [
        json!(["tray", "tray"]),
        json!(["camera"]),
        json!(["localCode"]),
        json!("tray"),
    ] {
        input["desktop"] = invalid.clone();
        let refused = parse_manifest(encoded(&input)).unwrap_err();
        assert!(
            matches!(
                refused,
                PackageError::InvalidDesktopRequests | PackageError::MalformedManifest
            ),
            "{invalid}: {refused:?}"
        );
    }
}

#[test]
fn spec_apppane_001_a_manifest_names_its_views_and_their_places() {
    let mut input = manifest(vec![declaration("index.html", b"abc")]);
    let plain = parse_manifest(encoded(&input)).unwrap();
    let [whole] = plain.views() else {
        panic!("an app that declares no views has one")
    };
    assert_eq!(
        (whole.id(), whole.title(), whole.places(), whole.opens()),
        ("main", None, &[ViewPlace::Pane][..], ViewOpens::Here)
    );
    assert!(!plain.asks_for_sidebar());

    input["views"] = json!([
        {"id": "home", "title": "Semester", "places": ["sidebar", "pane"]},
        {"id": "aside", "title": "Side chat", "places": ["pane"], "opens": "beside"},
        {"id": "start", "title": "New tab", "places": ["newTab"]},
    ]);
    assert!(matches!(
        parse_manifest(encoded(&input)),
        Err(PackageError::InvalidViews)
    ));
    input["requestedCapabilities"] = json!(["sessions.change"]);
    let parsed = parse_manifest(encoded(&input)).unwrap();
    let named: Vec<_> = parsed
        .views()
        .iter()
        .map(|view| {
            (
                view.id(),
                view.title(),
                view.places().to_vec(),
                view.opens(),
            )
        })
        .collect();
    assert_eq!(
        named,
        [
            (
                "home",
                Some("Semester"),
                vec![ViewPlace::Sidebar, ViewPlace::Pane],
                ViewOpens::Here
            ),
            (
                "aside",
                Some("Side chat"),
                vec![ViewPlace::Pane],
                ViewOpens::Beside
            ),
            (
                "start",
                Some("New tab"),
                vec![ViewPlace::NewTab],
                ViewOpens::Here
            ),
        ]
    );
    assert!(parsed.asks_for_sidebar());
}

#[test]
fn spec_companion_005_a_view_may_stand_beside_a_chat_and_only_there() {
    let mut input = manifest(vec![declaration("index.html", b"abc")]);
    input["views"] = json!([{"id": "phone", "title": "Phone", "places": ["focus"]}]);
    let parsed = parse_manifest(encoded(&input)).unwrap();
    assert_eq!(parsed.views()[0].places(), [ViewPlace::Focus]);
    assert!(!parsed.asks_for_sidebar());
}

fn tap() -> Value {
    json!({
        "name": "tap",
        "description": "Tap the screen",
        "input": {
            "x": {"type": "number", "description": "From the left, 0 to 1"},
            "hold": {"type": "boolean", "description": "Keep the finger down", "optional": true}
        },
        "call": {"method": "simulators.tap", "params": {"fingers": 1}, "at": "deviceId"}
    })
}

fn lending(places: &[&str], tools: Value) -> Result<PackageManifest, PackageError> {
    let mut input = manifest(vec![declaration("index.html", b"abc")]);
    input["views"] = json!([{"id": "phone", "title": "Phone", "places": places, "tools": tools}]);
    parse_manifest(encoded(&input))
}

#[test]
fn spec_lent_001_a_view_beside_a_chat_may_lend_tools() {
    let parsed = lending(&["focus"], json!([tap()])).unwrap();
    let [tool] = parsed.views()[0].tools() else {
        panic!("one tool");
    };
    assert_eq!((tool.name(), tool.method()), ("tap", "simulators.tap"));
    assert_eq!(tool.description(), "Tap the screen");
    assert!(tool.needs_place());
    assert!(tool.input()["hold"].optional && !tool.input()["x"].optional);
}

#[test]
fn spec_lent_001_tools_nessa_cannot_lend_are_refused() {
    let with = |change: &dyn Fn(&mut Value)| {
        let mut tool = tap();
        change(&mut tool);
        json!([tool])
    };
    let many = |count: usize| {
        let named = |at: usize| {
            let mut tool = tap();
            tool["name"] = json!(format!("tap-{at}"));
            tool
        };
        json!((0..count).map(named).collect::<Vec<_>>())
    };
    assert_eq!(
        lending(&["focus"], many(MAX_TOOLS)).unwrap().views()[0]
            .tools()
            .len(),
        MAX_TOOLS
    );
    for invalid in [
        json!([]),
        many(MAX_TOOLS + 1),
        json!([tap(), tap()]),
        with(&|tool| tool["name"] = json!("Tap")),
        with(&|tool| tool["name"] = json!("1tap")),
        with(&|tool| tool["name"] = json!("")),
        with(&|tool| tool["name"] = json!("t".repeat(33))),
        with(&|tool| tool["description"] = json!("")),
        with(&|tool| tool["description"] = json!("a\u{202e}b")),
        with(&|tool| tool["description"] = json!("a\nb")),
        with(&|tool| tool["input"]["x"]["type"] = json!("object")),
        with(&|tool| tool["input"]["x"]["description"] = json!(" ")),
        with(&|tool| tool["input"]["fingers"] = tool["input"]["x"].clone()),
        with(&|tool| tool["input"]["deviceId"] = tool["input"]["x"].clone()),
        with(&|tool| tool["call"]["params"]["deviceId"] = json!("other")),
        with(&|tool| tool["call"]["method"] = json!("tap")),
        with(&|tool| tool["call"]["method"] = json!("simulators.")),
        with(&|tool| tool["call"]["method"] = json!("simulators.tap now")),
    ] {
        assert_eq!(
            lending(&["focus"], invalid.clone()).unwrap_err(),
            PackageError::InvalidTools,
            "{invalid}"
        );
    }
    for places in [&["pane"][..], &["sidebar"][..]] {
        assert_eq!(
            lending(places, json!([tap()])).unwrap_err(),
            PackageError::InvalidTools
        );
    }
}

#[test]
fn spec_lent_001_a_name_given_twice_in_a_tool_is_refused() {
    let mut tool = tap();
    tool["call"]["params"] = json!({"fingers": {"left": 1, "least": [{"right": null}]}});
    let mut input = manifest(vec![declaration("index.html", b"abc")]);
    input["views"] =
        json!([{"id": "phone", "title": "Phone", "places": ["focus"], "tools": [tool]}]);
    let written = input.to_string();
    let hold = tap()["input"]["hold"].to_string();
    assert!(parse_manifest(written.clone().into_bytes()).is_ok());
    for (once, twice) in [
        (r#""fingers":"#, r#""fingers":2,"fingers":"#.to_owned()),
        (r#""left":"#, r#""left":2,"left":"#.to_owned()),
        (r#""right":"#, r#""right":2,"right":"#.to_owned()),
        (r#""hold":"#, format!(r#""hold":{hold},"hold":"#)),
    ] {
        assert_eq!(written.matches(once).count(), 1, "{once}");
        assert_eq!(
            parse_manifest(written.replace(once, &twice).into_bytes()).unwrap_err(),
            PackageError::MalformedManifest,
            "{once}"
        );
    }
}

#[test]
fn spec_lent_003_what_a_tool_sends_is_its_own_then_the_agents() {
    let parsed = lending(&["focus"], json!([tap()])).unwrap();
    let tool = &parsed.views()[0].tools()[0];
    let sends = |place, added: Value| {
        let added = added.as_object().unwrap().clone();
        lent_call_params(tool, place, added).map(Value::Object)
    };
    assert_eq!(
        sends(Some("udid-1"), json!({"x": 0.5, "hold": true})),
        Ok(json!({"x": 0.5, "hold": true, "fingers": 1, "deviceId": "udid-1"}))
    );
    assert!(sends(Some("udid-1"), json!({"x": 1})).is_ok());
    for (place, added, refused) in [
        (None, json!({"x": 0.5}), InputRefused::NoPlace),
        (Some("a"), json!({}), InputRefused::Missing("x".into())),
        (
            Some("a"),
            json!({"x": 0.5, "deviceId": "b"}),
            InputRefused::NotTaken("deviceId".into()),
        ),
        (
            Some("a"),
            json!({"x": 0.5, "fingers": 9}),
            InputRefused::NotTaken("fingers".into()),
        ),
        (
            Some("a"),
            json!({"x": "0.5"}),
            InputRefused::WrongType("x".into(), InputType::Number),
        ),
    ] {
        assert_eq!(sends(place, added), Err(refused));
    }
}

#[test]
fn spec_lent_001_an_input_may_be_sent_under_another_name_or_as_a_part() {
    let whole =
        |sent_as: &str| json!({"type": "integer", "description": "A number", "as": sent_as});
    let tool = |input: Value| {
        let mut tool = tap();
        tool["input"] = input;
        json!([tool])
    };
    let spot = json!({"x": whole("spot.x"), "y": whole("spot.y"), "id": whole("elementId")});
    let parsed = lending(&["focus"], tool(spot)).unwrap();
    let added = json!({"x": 1, "y": 2, "id": 3});
    let sent = lent_call_params(
        &parsed.views()[0].tools()[0],
        Some("udid-1"),
        added.as_object().unwrap().clone(),
    );
    assert_eq!(
        sent.map(Value::Object),
        Ok(json!({"spot": {"x": 1, "y": 2}, "elementId": 3, "fingers": 1, "deviceId": "udid-1"}))
    );
    for invalid in [
        json!({"x": whole("spot.x"), "y": whole("spot.x")}),
        json!({"x": whole("spot"), "y": whole("spot.y")}),
        json!({"x": whole("y"), "y": {"type": "integer", "description": "Another"}}),
        json!({"x": whole("deviceId")}),
        json!({"x": whole("fingers.x")}),
        json!({"x": whole("spot.")}),
        json!({"x": whole(".x")}),
        json!({"x": whole("spot.x.y")}),
        json!({"x": whole("")}),
    ] {
        assert_eq!(
            lending(&["focus"], tool(invalid.clone())).unwrap_err(),
            PackageError::InvalidTools,
            "{invalid}"
        );
    }
}

#[test]
fn spec_apppane_001_views_nessa_cannot_offer_are_refused() {
    let view =
        |id: &str, title: &str, places: Value| json!({"id": id, "title": title, "places": places});
    let pane = || json!(["pane"]);
    let long_title = "a".repeat(MAX_VIEW_TITLE_CHARS + 1);
    let mut input = manifest(vec![declaration("index.html", b"abc")]);
    input["requestedCapabilities"] = json!(["sessions.change"]);
    for invalid in [
        json!([]),
        json!([view("a", "A", json!([]))]),
        json!([view("a", "A", json!(["dock"]))]),
        json!([view("a", "A", json!(["pane", "pane"]))]),
        json!([view("a", "A", pane()), view("a", "B", pane())]),
        json!([
            view("a", "A", json!(["sidebar"])),
            view("b", "B", json!(["sidebar"]))
        ]),
        json!([
            view("a", "A", json!(["sidebar", "newTab"])),
            view("b", "B", json!(["newTab"]))
        ]),
        json!([view("a", "A", pane()), view("b", "B", json!(["newTab"]))]),
        json!([view("", "A", pane())]),
        json!([view("A", "A", pane())]),
        json!([view("a:b", "A", pane())]),
        json!([view(&"a".repeat(33), "A", pane())]),
        json!([view("a", "", pane())]),
        json!([view("a", " A", pane())]),
        json!([view("a", "A\u{202e}B", pane())]),
        json!([view("a", &long_title, pane())]),
        json!([{"id": "a", "title": "A", "places": ["pane"], "opens": "over"}]),
        json!((0..=MAX_VIEWS)
            .map(|at| view(&format!("v{at}"), "A", pane()))
            .collect::<Vec<_>>()),
    ] {
        input["views"] = invalid.clone();
        assert_eq!(
            parse_manifest(encoded(&input)).unwrap_err(),
            PackageError::InvalidViews,
            "{invalid}"
        );
    }
    input["views"] = json!((0..MAX_VIEWS)
        .map(|at| view(&format!("v{at}"), &"é".repeat(MAX_VIEW_TITLE_CHARS), pane()))
        .collect::<Vec<_>>());
    assert_eq!(
        parse_manifest(encoded(&input)).unwrap().views().len(),
        MAX_VIEWS
    );
}

#[test]
fn spec_plugcmd_001_a_manifest_names_its_commands_and_what_they_are_for() {
    let mut input = manifest(vec![declaration("index.html", b"abc")]);
    assert!(parse_manifest(encoded(&input))
        .unwrap()
        .commands()
        .is_empty());

    input["commands"] = json!([{"id": "open", "title": "Open", "on": ["session"], "view": "main"}]);
    let whole = parse_manifest(encoded(&input)).unwrap();
    assert_eq!(whole.commands()[0].view(), "main");

    input["views"] = json!([
        {"id": "home", "title": "Semester", "places": ["sidebar"]},
        {"id": "aside", "title": "Side chat", "places": ["pane"], "opens": "beside"},
    ]);
    input["commands"] = json!([
        {"id": "side-chat", "title": "Start side chat", "on": ["session"], "view": "aside"},
        {"id": "quiz", "title": "Quiz me", "on": ["session"], "view": "aside"},
    ]);
    let parsed = parse_manifest(encoded(&input)).unwrap();
    let named: Vec<_> = parsed
        .commands()
        .iter()
        .map(|command| (command.id(), command.title(), command.on(), command.view()))
        .collect();
    let chat = &[CommandSubject::Session][..];
    assert_eq!(
        named,
        [
            ("side-chat", "Start side chat", chat, "aside"),
            ("quiz", "Quiz me", chat, "aside"),
        ]
    );
}

#[test]
fn spec_plugcmd_001_commands_nessa_cannot_offer_are_refused() {
    let command = |id: &str, title: &str, on: Value, view: &str| json!({"id": id, "title": title, "on": on, "view": view});
    let chat = || json!(["session"]);
    let long_title = "a".repeat(MAX_VIEW_TITLE_CHARS + 1);
    let mut input = manifest(vec![declaration("index.html", b"abc")]);
    input["views"] = json!([
        {"id": "home", "title": "Semester", "places": ["sidebar"]},
        {"id": "aside", "title": "Side chat", "places": ["pane"]},
    ]);
    for invalid in [
        json!([]),
        json!([command("a", "A", json!([]), "aside")]),
        json!([command("a", "A", json!(["issue"]), "aside")]),
        json!([command("a", "A", json!(["session", "session"]), "aside")]),
        json!([command("a", "A", chat(), "home")]),
        json!([command("a", "A", chat(), "gone")]),
        json!([
            command("a", "A", chat(), "aside"),
            command("a", "B", chat(), "aside")
        ]),
        json!([command("", "A", chat(), "aside")]),
        json!([command("A", "A", chat(), "aside")]),
        json!([command(&"a".repeat(33), "A", chat(), "aside")]),
        json!([command("a", "", chat(), "aside")]),
        json!([command("a", "A ", chat(), "aside")]),
        json!([command("a", "A\u{202e}B", chat(), "aside")]),
        json!([command("a", &long_title, chat(), "aside")]),
        json!((0..=MAX_COMMANDS)
            .map(|at| command(&format!("c{at}"), "A", chat(), "aside"))
            .collect::<Vec<_>>()),
    ] {
        input["commands"] = invalid.clone();
        assert_eq!(
            parse_manifest(encoded(&input)).unwrap_err(),
            PackageError::InvalidCommands,
            "{invalid}"
        );
    }
    input["commands"] = json!((0..MAX_COMMANDS)
        .map(|at| command(
            &format!("c{at}"),
            &"é".repeat(MAX_VIEW_TITLE_CHARS),
            chat(),
            "aside"
        ))
        .collect::<Vec<_>>());
    assert_eq!(
        parse_manifest(encoded(&input)).unwrap().commands().len(),
        MAX_COMMANDS
    );
}

#[test]
fn spec_plugcmd_001_an_app_that_runs_a_program_has_no_commands() {
    let mut input = manifest(vec![
        declaration("index.html", b"abc"),
        declaration("main.mjs", b"run"),
    ]);
    input["server"] = json!({"entry": "main.mjs", "runtime": "node"});
    input["requestedCapabilities"] = json!(["sessions.read"]);
    parse_manifest(encoded(&input)).unwrap();
    input["commands"] = json!([{"id": "a", "title": "A", "on": ["session"], "view": "main"}]);
    assert_eq!(
        parse_manifest(encoded(&input)).unwrap_err(),
        PackageError::InvalidCommands
    );
}

#[test]
fn spec_space_006_an_app_keeps_sessions_when_it_asks_to_start_or_change_them() {
    let keeps = |asked: Value| {
        let mut input = manifest_of_held();
        input["requestedCapabilities"] = asked;
        parse_manifest(encoded(&input)).unwrap().keeps_sessions()
    };
    assert!(keeps(json!(["sessions.change"])));
    assert!(keeps(json!([
        "artifacts.change",
        "sessions.change.everywhere"
    ])));
    assert!(keeps(json!(["everything"])));
    assert!(!keeps(json!([])));
    assert!(!keeps(json!(["sessions.read.everywhere", "window.change"])));
}

fn find() -> Value {
    json!({
        "name": "find",
        "description": "Find a person",
        "input": {"words": {"type": "string", "description": "Their name"}},
        "call": {"method": "messages.findPeople"}
    })
}

#[test]
fn spec_lent_013_a_plugin_may_lend_tools_that_belong_to_no_view() {
    let with = |tools: Value| {
        let mut input = manifest(vec![declaration("index.html", b"abc")]);
        input["views"] =
            json!([{"id": "phone", "title": "Phone", "places": ["focus"], "tools": [tap()]}]);
        input["tools"] = tools;
        parse_manifest(encoded(&input))
    };
    let parsed = with(json!([find()])).unwrap();
    let names = |tools: &[LentTool]| {
        let names = tools.iter().map(|tool| tool.name().to_owned());
        names.collect::<Vec<_>>()
    };
    assert_eq!(names(parsed.tools()), ["find"]);
    assert_eq!(names(parsed.views()[0].tools()), ["tap"]);
    let mut placed = find();
    placed["call"]["at"] = json!("chat");
    let mut named_as_the_views = find();
    named_as_the_views["name"] = json!("tap");
    for refused in [
        json!([]),
        json!([placed]),
        json!([named_as_the_views]),
        json!([find(), find()]),
    ] {
        let read = with(refused.clone()).unwrap_err();
        assert_eq!(read, PackageError::InvalidTools, "{refused}");
    }
}
