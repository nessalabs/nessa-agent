use super::support::*;
use nessa_agent_domain::common::value_objects::MediaType;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::{
    application::{
        Arrange, ArrangeAsk, ArtifactStoreError, ArtifactWrite, FacetsBound, LibraryOrder,
        LibraryWalk,
    },
    domain::{FirstLine, FoldedName, Opening, Refusal},
};

#[derive(serde::Deserialize)]
struct Case {
    markdown: String,
    line: Option<String>,
}

#[test]
fn spec_artstore_031_a_document_is_named_by_its_first_line_with_words() {
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("../fixtures/first-lines.json")).unwrap();
    assert!(!cases.is_empty());
    for Case { markdown, line } in cases {
        let found = FirstLine::of("text/markdown", &Opening::of(markdown.as_bytes()));
        let found = found.as_ref().map(FirstLine::as_str);
        assert_eq!(found, line.as_deref(), "{markdown:?}");
    }
}

fn markdown(mut write: ArtifactWrite) -> ArtifactWrite {
    write.version.media_type = MediaType::parse("text/markdown").unwrap();
    write
}

async fn document(world: &World, called: &str, text: &str) -> ArtifactId {
    let write = markdown(publish(1, called));
    world.store.write(text.into(), write).await.unwrap().id
}

async fn next_version(world: &World, id: ArtifactId, base: u32, text: &str) {
    let write = markdown(revise(id, base));
    assert!(world.store.write(text.into(), write).await.unwrap().added);
}

async fn rename(
    world: &World,
    id: ArtifactId,
    expected: &str,
    called: &str,
) -> Result<bool, ArtifactStoreError> {
    let ask = ArrangeAsk {
        arrange: Arrange::RenameArtifact {
            id,
            expected: name(expected),
            name: name(called),
            same_kind: true,
        },
        by: by(&fresh().to_string()),
        at_ms: 2_000,
    };
    Ok(world.store.arrange(ask).await?.applied)
}

async fn titles(world: &World, id: ArtifactId) -> Option<String> {
    let opened = world.store.artifact(id).await.unwrap().unwrap();
    let linked = world.store.in_chat(chat(1)).await.unwrap();
    let in_chat = linked.iter().find(|row| row.artifact.id == id).unwrap();
    let walk = LibraryWalk {
        organization: None,
        person: "ann".into(),
        order: LibraryOrder::Newest { below: None },
        limit: 10,
    };
    let page = world.store.walk(walk).await.unwrap();
    let listed = page.rows.iter().find(|row| row.id == id).unwrap();
    assert_eq!(opened.title(), listed.title.as_ref(), "{}", world.kind);
    assert_eq!(opened.title(), in_chat.artifact.title(), "{}", world.kind);
    opened.title().map(|title| title.as_str().to_owned())
}

async fn found(world: &World, part: &str) -> usize {
    let bound = FacetsBound {
        artifacts: 10,
        facets: 10,
    };
    let part = Some(FoldedName::of(part));
    world
        .store
        .facets(None, part, bound)
        .await
        .unwrap()
        .unwrap()
        .len()
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_031_a_new_version_brings_its_own_first_line() {
    for world in worlds() {
        let id = document(&world, "plan.md", "# First plan\n").await;
        assert_eq!(titles(&world, id).await.as_deref(), Some("First plan"));
        next_version(&world, id, 1, "# Second *plan*\n").await;
        assert_eq!(titles(&world, id).await.as_deref(), Some("Second plan"));
        next_version(&world, id, 2, " \n").await;
        assert_eq!(titles(&world, id).await, None);
        next_version(&world, id, 3, "# \u{fffd}\0 back\n").await;
        assert_eq!(titles(&world, id).await.as_deref(), Some("\u{fffd} back"));
        let artifact = world.store.artifact(id).await.unwrap().unwrap();
        assert_eq!(artifact.name.as_str(), "plan.md", "{}", world.kind);
        let kept: Vec<_> = world.store.versions(id).await.unwrap();
        let kept: Vec<_> = kept
            .iter()
            .map(|version| {
                version
                    .first_line
                    .as_ref()
                    .map(|first_line| first_line.as_str())
            })
            .collect();
        assert_eq!(
            kept[..3],
            [Some("First plan"), Some("Second plan"), None],
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_032_a_given_name_stays_over_a_later_first_line() {
    for world in worlds() {
        let id = document(&world, "plan.md", "# First plan\n").await;
        assert_eq!(rename(&world, id, "plan.md", "Roadmap.md").await, Ok(true));
        assert_eq!(titles(&world, id).await, None, "{}", world.kind);
        next_version(&world, id, 1, "# Second plan\n").await;
        assert_eq!(titles(&world, id).await, None, "{}", world.kind);
        assert_eq!(
            rename(&world, id, "Roadmap.md", "Roadmap.md").await,
            Ok(false)
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_032_the_name_it_has_can_be_given_over_its_first_line() {
    for world in worlds() {
        let id = document(&world, "plan.md", "# First plan\n").await;
        assert_eq!(rename(&world, id, "plan.md", "plan.md").await, Ok(true));
        assert_eq!(titles(&world, id).await, None, "{}", world.kind);
        assert_eq!(rename(&world, id, "plan.md", "plan.md").await, Ok(false));
        let plain = document(&world, "notes.md", " \n").await;
        assert_eq!(
            rename(&world, plain, "notes.md", "notes.md").await,
            Ok(false)
        );
        next_version(&world, plain, 1, "# Notes at last\n").await;
        assert_eq!(
            titles(&world, plain).await.as_deref(),
            Some("Notes at last")
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_032_a_refused_rename_keeps_the_first_line() {
    for world in worlds() {
        let id = document(&world, "plan.md", "# First plan\n").await;
        assert_eq!(
            rename(&world, id, "older.md", "Roadmap.md").await,
            Err(refused(Refusal::Stale)),
            "{}",
            world.kind
        );
        assert_eq!(titles(&world, id).await.as_deref(), Some("First plan"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_033_a_search_finds_the_shown_title_and_the_name() {
    for world in worlds() {
        let id = document(&world, "plan.md", "# ΟΔΟΣ map\n").await;
        document(&world, "notes.md", "Only text\n").await;
        for (part, count) in [("οδος", 1), ("MAP", 1), ("plan", 1), ("%", 0)] {
            assert_eq!(found(&world, part).await, count, "{} {part}", world.kind);
        }
        rename(&world, id, "plan.md", "Roads.md").await.unwrap();
        for (part, count) in [("οδος", 0), ("plan", 0), ("roads", 1)] {
            assert_eq!(found(&world, part).await, count, "{} {part}", world.kind);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_031_a_document_made_to_be_hard_to_read_is_recorded() {
    for world in worlds() {
        let half_typed = "# Setup\n\n1. Run\n   ```sh\n- then this\n";
        let id = document(&world, "setup.md", half_typed).await;
        assert_eq!(titles(&world, id).await.as_deref(), Some("Setup"));
        next_version(&world, id, 1, &">".repeat(16 * 1024)).await;
        assert_eq!(titles(&world, id).await, None, "{}", world.kind);
        let joined = format!("# {}a\n", "\u{200d}".repeat(86));
        next_version(&world, id, 2, &joined).await;
        assert_eq!(titles(&world, id).await, None, "{}", world.kind);
    }
}
