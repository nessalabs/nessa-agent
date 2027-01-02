use super::*;

const LOG: &[u8] = b"start\nopen\nitems[0]: missing ownBranches\nclose\nend\n";

async fn record(fixture: &Published, artifact: &str) -> Value {
    let id = ArtifactId::parse(artifact).unwrap();
    let newest = fixture.store.artifact(id).await.unwrap().unwrap().newest;
    let (_, bytes) = fixture
        .store
        .read(id, newest.number, 0, 512 * 1024)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn quote(text: &str, path: &str) -> Value {
    json!({"claims": [{
        "id": "c1",
        "say": "The list is refused.",
        "evidence": [{"kind": "quote", "text": text, "path": path}],
    }]})
}

fn with(mut update: Value, artifact: &str) -> Value {
    update["artifactId"] = json!(artifact);
    update
}

async fn start(tools: &mut Tools, name: &str) -> String {
    let started = tools
        .call(
            "show_investigation",
            json!({"name": name, "question": "Why do three checks fail?", "now": "the logs"}),
        )
        .await;
    assert_eq!(structured(&started)["version"], 1, "{started}");
    structured(&started)["artifactId"]
        .as_str()
        .unwrap()
        .to_owned()
}

struct Room {
    fixture: Published,
    tools: Tools,
    artifact: String,
    _turn: tokio::sync::oneshot::Sender<()>,
}

impl Room {
    async fn open(name: &str) -> Self {
        let fixture = published().await;
        let turn = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
        let mut tools = client(&fixture).await;
        fs::write(fixture.folder.path().join("run.log"), LOG).unwrap();
        let artifact = start(&mut tools, name).await;
        Self {
            fixture,
            tools,
            artifact,
            _turn: turn,
        }
    }

    async fn update(&mut self, update: Value) -> Value {
        let update = with(update, &self.artifact);
        self.tools.call("show_investigation", update).await
    }

    async fn kept(&self) -> Value {
        record(&self.fixture, &self.artifact).await
    }

    async fn refuses(&mut self, update: Value, code: &str, at: &str) {
        let before = self.kept().await;
        let told = self.update(update).await;
        assert_eq!(refused(&told), code, "{told}");
        assert_eq!(told["structuredContent"]["at"], at);
        assert_eq!(self.kept().await, before);
    }
}

fn absent(text: &str) -> Value {
    json!({"ruledOut": [{
        "say": "A timeout",
        "why": "The log has none.",
        "evidence": [{"kind": "absent", "text": text, "path": "run.log"}],
    }]})
}

#[tokio::test]
async fn spec_investigate_001_nothing_is_written() {
    let mut room = Room::open("Three checks fail").await;
    room.refuses(
        json!({"state": "found", "summary": "Kept out."}),
        "answer_needed",
        "answer",
    )
    .await;
    assert_eq!(linked(&room.fixture).await[0].artifact.newest.number, 1);
}

#[tokio::test]
async fn spec_investigate_002_quote_is_kept_with_its_place() {
    let mut room = Room::open("Three checks fail").await;
    assert_eq!(
        outputs(&room.fixture).await[0].0,
        "Three checks fail.investigation.json"
    );
    assert_eq!(
        linked(&room.fixture).await[0]
            .artifact
            .newest
            .file
            .media_type()
            .as_str(),
        "application/vnd.nessa.investigation+json"
    );
    let told = room.update(quote("missing ownBranches", "run.log")).await;
    assert_eq!(structured(&told)["version"], 2, "{told}");
    let kept = room.kept().await;
    assert_eq!(kept["now"], "the logs");
    assert_eq!(
        kept["claims"][0]["evidence"][0]["lookedUp"],
        json!({"lines": 5, "found": {
            "line": 3,
            "times": 1,
            "before": ["start", "open"],
            "hit": "items[0]: missing ownBranches",
            "after": ["close", "end"],
        }})
    );
}

#[tokio::test]
async fn spec_investigate_002_quote_that_is_not_there_is_refused() {
    let mut room = Room::open("Three checks fail").await;
    let at = "claims.c1.evidence.0";
    room.refuses(quote("missing owner", "run.log"), "quote_not_found", at)
        .await;
    room.refuses(quote("missing ownBranches", "gone.log"), "not_found", at)
        .await;
}

#[tokio::test]
async fn spec_investigate_002_absent_words_that_are_there_are_refused() {
    let mut room = Room::open("Three checks fail").await;
    room.refuses(
        absent("close"),
        "not_absent",
        "ruledOut.0.evidence.0 (line 4 of run.log)",
    )
    .await;
    let told = room.update(absent("timeout")).await;
    assert_eq!(structured(&told)["version"], 2);
    assert_eq!(
        room.kept().await["ruledOut"][0]["evidence"][0]["lookedUp"],
        json!({"lines": 5})
    );
}

#[tokio::test]
async fn spec_investigate_002_a_file_outside_the_folder_is_refused() {
    let mut room = Room::open("Three checks fail").await;
    let outside = tempfile::NamedTempFile::new().unwrap();
    fs::write(outside.path(), LOG).unwrap();
    room.refuses(
        quote("missing ownBranches", outside.path().to_str().unwrap()),
        "outside_folder",
        "claims.c1.evidence.0",
    )
    .await;
}

#[tokio::test]
async fn a_file_that_is_not_text_is_refused_and_a_tab_is_text() {
    let mut room = Room::open("Three checks fail").await;
    let log = room.fixture.folder.path().join("run.log");
    fs::write(&log, b"\x1f\x8b\x08\x00packed").unwrap();
    room.refuses(absent("timeout"), "not_text", "ruledOut.0.evidence.0")
        .await;
    fs::write(&log, b"FAIL\tpkg/x\n").unwrap();
    let told = room.update(quote("FAIL\tpkg/x", "run.log")).await;
    assert_eq!(structured(&told)["version"], 2, "{told}");
}

#[tokio::test]
async fn spec_investigate_003_evidence_outlives_its_file() {
    let mut room = Room::open("Three checks fail").await;
    let log = room.fixture.folder.path().join("run.log");
    let said = || quote("missing ownBranches", "run.log");
    let mut both = said();
    both["ruledOut"] = absent("timeout")["ruledOut"].clone();
    room.update(both.clone()).await;
    let first = room.kept().await;

    fs::write(&log, [b"new\n", LOG].concat()).unwrap();
    room.update(said()).await;
    let moved = room.kept().await;
    assert_eq!(
        moved["claims"][0]["evidence"][0]["lookedUp"]["found"]["line"],
        4
    );

    fs::write(&log, b"timeout\n").unwrap();
    room.refuses(
        absent("timeout"),
        "not_absent",
        "ruledOut.0.evidence.0 (line 1 of run.log)",
    )
    .await;
    room.update(said()).await;
    assert_eq!(room.kept().await["claims"], moved["claims"]);

    fs::write(&log, b"").unwrap();
    room.update(said()).await;
    assert_eq!(room.kept().await["claims"], moved["claims"]);

    fs::remove_file(&log).unwrap();
    let told = room.update(both).await;
    assert!(structured(&told)["version"].is_u64(), "{told}");
    let kept = room.kept().await;
    assert_eq!(kept["claims"], moved["claims"]);
    assert_eq!(kept["ruledOut"], first["ruledOut"]);
}

#[tokio::test]
async fn spec_investigate_003_a_taken_name_is_refused() {
    let mut room = Room::open("Slow start").await;
    let again = json!({"name": "Slow start", "question": "Why again?"});
    let taken = room.tools.call("show_investigation", again).await;
    assert_eq!(refused(&taken), "name_taken");
    assert_eq!(taken["structuredContent"]["artifactId"], room.artifact);
    assert_eq!(linked(&room.fixture).await.len(), 1);
}

#[tokio::test]
async fn spec_investigate_003_an_agent_reads_it_back() {
    let mut room = Room::open("Slow start").await;
    room.update(quote("missing ownBranches", "run.log")).await;
    let asked = json!({"artifactId": room.artifact});
    let back = room.tools.call("read_artifact", asked).await;
    let text = structured(&back)["content"].as_str().unwrap();
    let read: Value = serde_json::from_str(text).unwrap();
    assert_eq!(read, room.kept().await);
}

#[tokio::test]
async fn spec_investigate_003_updates_at_once_all_land() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let mut other = client(&fixture).await;
    let id = start(&mut tools, "Slow start").await;
    let claim = |name: &str| {
        json!({"artifactId": id, "claims": [{
            "id": name,
            "say": "It is slow.",
            "evidence": [{"kind": "said", "text": "counted"}],
        }]})
    };
    let (one, two) = tokio::join!(
        tools.call("show_investigation", claim("one")),
        other.call("show_investigation", claim("two")),
    );
    let mut versions = [&one, &two].map(|told| structured(told)["version"].as_u64().unwrap());
    versions.sort_unstable();
    assert_eq!(versions, [2, 3]);
    let kept = record(&fixture, &id).await;
    let mut names: Vec<_> = kept["claims"]
        .as_array()
        .unwrap()
        .iter()
        .map(|claim| claim["id"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["one", "two"]);
    let _ = release.send(());
}

#[tokio::test]
async fn spec_investigate_003_a_repeat_answers_the_first_version() {
    use nessa_chat_artifacts::investigation::Given;
    use nessa_chat_artifacts::InvestigationTarget;
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    fs::write(fixture.folder.path().join("run.log"), LOG).unwrap();
    let admitted = fixture
        .service
        .admit_agent_tool(
            fixture.source.clone(),
            "call".into(),
            "show_investigation".into(),
            None,
            nessa_conversation::application::AgentToolRequest {
                logical: "call".into(),
                command: "command".into(),
            },
            tokio::sync::watch::channel(false).1,
        )
        .await
        .unwrap();
    let source = chat_source(admitted);
    let mut asked = quote("missing ownBranches", "run.log");
    asked["question"] = json!("Why?");
    let show = || {
        let given: Given = serde_json::from_value(asked.clone()).unwrap();
        let target = InvestigationTarget::Start { name: "Why".into() };
        fixture
            .artifacts
            .show_investigation(source.clone(), target, given, &asked)
    };
    let first = show().await.unwrap();
    fs::remove_file(fixture.folder.path().join("run.log")).unwrap();
    let again = show().await.unwrap();
    assert_eq!((again.id, again.version), (first.id, first.version));
    assert!(first.added && !again.added);
    assert_eq!(linked(&fixture).await.len(), 1);
    let _ = release.send(());
}

#[tokio::test]
async fn spec_investigate_004_a_published_file_is_plain_data() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let name = "Why.investigation.json";
    fs::write(fixture.folder.path().join(name), b"{}").unwrap();
    let told = tools.call("publish_file", json!({"path": name})).await;
    assert_eq!(structured(&told)["mediaType"], "application/json");
    let plain = structured(&told)["artifactId"].as_str().unwrap().to_owned();
    let over = json!({"artifactId": plain, "now": "the logs"});
    let told = tools.call("show_investigation", over).await;
    assert_eq!(refused(&told), "not_an_investigation");

    let id = start(&mut tools, "Real one").await;
    let same = json!({"path": name, "name": "Real one.investigation.json"});
    let told = tools.call("publish_file", same).await;
    assert_eq!(refused(&told), "name_of_investigation", "{told}");
    let over = json!({"path": name, "artifactId": id, "baseVersion": 1, "replace": true});
    let told = tools.call("publish_file", over).await;
    let kinds: Vec<_> = linked(&fixture)
        .await
        .iter()
        .filter(|entry| entry.artifact.id.to_string() == id)
        .map(|entry| entry.artifact.newest.file.media_type().as_str().to_owned())
        .collect();
    assert_eq!(kinds, ["application/json"], "{told}");
    let _ = release.send(());
}

#[tokio::test]
async fn an_investigation_needs_a_name_and_a_question_and_a_turn() {
    let fixture = published().await;
    let release = hold_turn(&fixture.service, &fixture.provider, &fixture.source, "turn").await;
    let mut tools = client(&fixture).await;
    let cases = [
        (json!({"question": "Why?"}), "name_needed"),
        (json!({"name": "Why"}), "question_needed"),
        (json!({"name": " ", "question": "Why?"}), "empty_text"),
        (json!({"name": "a/b", "question": "Why?"}), "invalid_name"),
        (
            json!({"artifactId": "0".repeat(32), "now": "the logs"}),
            "artifact_not_found",
        ),
    ];
    for (asked, code) in cases {
        let told = tools.call("show_investigation", asked).await;
        assert_eq!(refused(&told), code, "{told}");
    }
    assert!(linked(&fixture).await.is_empty());
    let _ = release.send(());
}
