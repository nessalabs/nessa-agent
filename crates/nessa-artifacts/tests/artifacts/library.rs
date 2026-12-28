use crate::support::*;
use nessa_agent_domain::common::value_objects::{MediaType, Sha256Digest};
use nessa_agent_ports::agent_execution::sessions::{ArtifactId, ArtifactSource, PublishedFile};
use nessa_artifacts::application::{
    ArtifactStoreError, ArtifactWrite, ChatArtifacts, FacetsBound, LibraryOrder, LibraryPlace,
    LibraryWalk, ListedArtifact, Marked, OpenedMark, RecordsError, UnlinkBy,
};
use nessa_artifacts::domain::{FoldedName, Refusal};
use nessa_types::app_identity::ExtensionAppId;

const MINUTE: u64 = 60_000;

const ROOMY: FacetsBound = FacetsBound {
    artifacts: 100,
    facets: 100,
};

fn at(write: ArtifactWrite, at_ms: u64) -> ArtifactWrite {
    let mut write = write;
    write.version.recorded_at_ms = at_ms;
    write
}

async fn publish_at(world: &World, chat: u8, name: &str, at_ms: u64) -> ArtifactId {
    let write = at(publish(chat, name), at_ms);
    world.store.write(name.into(), write).await.unwrap().id
}

async fn walk(
    world: &World,
    person: &str,
    order: LibraryOrder,
    limit: usize,
) -> Vec<ListedArtifact> {
    let walk = LibraryWalk {
        organization: None,
        person: person.into(),
        order,
        limit,
    };
    let page = world.store.walk(walk).await.unwrap();
    assert!(page.rows.len() == limit || !page.more);
    page.rows
}

async fn recents(world: &World, person: &str) -> Vec<ArtifactId> {
    let rows = walk(world, person, LibraryOrder::Recent { below: None }, 100).await;
    rows.iter().map(|row| row.id).collect()
}

fn mark(person: &str, artifact: ArtifactId, at_ms: u64) -> OpenedMark {
    OpenedMark {
        person: person.into(),
        artifact,
        at_ms,
        forward_ms: MINUTE,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_020_the_walk_gives_each_artifact_once_newest_first() {
    for world in worlds() {
        let mut made = Vec::new();
        for n in 0..5 {
            made.push(publish_at(&world, 1, &format!("{n}.txt"), 1_000).await);
        }
        let mut write = revise(made[1], 1);
        write.version.recorded_at_ms = 500;
        world.store.write("again".into(), write).await.unwrap();
        world
            .store
            .link(made[0], chat(2), by("link"), 2_000)
            .await
            .unwrap();
        let mut seen = Vec::new();
        let mut below = None;
        loop {
            let page = walk(&world, "ann", LibraryOrder::Newest { below }, 2).await;
            let Some(last) = page.last() else { break };
            below = Some(last.at.seq);
            seen.extend(page);
        }
        let ids: Vec<ArtifactId> = seen.iter().map(|row| row.id).collect();
        assert_eq!(
            ids,
            [made[1], made[4], made[3], made[2], made[0]],
            "{}",
            world.kind
        );
        assert_eq!(seen[4].chats, [chat(1), chat(2)]);
        assert_eq!((seen[0].version, seen[4].version), (2, 1));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_020_an_artifact_with_no_chat_stays_in_the_library() {
    for world in worlds() {
        let made = publish_at(&world, 1, "plan.txt", 1_000).await;
        world
            .store
            .release_chat(chat(1), ann(), ChatArtifacts::Keep, by("gone"), 9)
            .await
            .unwrap();
        let rows = walk(&world, "ann", LibraryOrder::Newest { below: None }, 10).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].id, rows[0].chats.len()),
            (made, 0),
            "{}",
            world.kind
        );
        assert_eq!(rows[0].made_in, Some(chat(1)));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_021_an_open_moves_a_row_to_the_front_of_its_persons_recents_only() {
    for world in worlds() {
        let first = publish_at(&world, 1, "first.txt", 1_000).await;
        let second = publish_at(&world, 1, "second.txt", 2_000).await;
        assert_eq!(recents(&world, "ann").await, [second, first]);
        let marked = world.store.mark_opened(mark("ann", first, 3_000)).await;
        assert_eq!(marked, Ok(Marked::Written));
        assert_eq!(
            recents(&world, "ann").await,
            [first, second],
            "{}",
            world.kind
        );
        assert_eq!(recents(&world, "bob").await, [second, first]);
        let rows = walk(&world, "ann", LibraryOrder::Recent { below: None }, 1).await;
        assert_eq!(rows[0].opened_at_ms, Some(3_000));
        let newer = at(revise(second, 1), 4_000);
        world.store.write("two".into(), newer).await.unwrap();
        assert_eq!(recents(&world, "ann").await, [second, first]);
        let older_clock = at(revise(second, 2), 10);
        world
            .store
            .write("three".into(), older_clock)
            .await
            .unwrap();
        assert_eq!(recents(&world, "ann").await, [second, first]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_021_a_mark_moves_only_forward_and_only_on_an_artifact_that_is_there() {
    for world in worlds() {
        let made = publish_at(&world, 1, "plan.txt", 1_000).await;
        for (at_ms, marked) in [
            (100_000, Marked::Written),
            (50_000, Marked::Kept),
            (100_000 + MINUTE - 1, Marked::Kept),
            (100_000 + MINUTE, Marked::Written),
        ] {
            let answer = world.store.mark_opened(mark("ann", made, at_ms)).await;
            assert_eq!(answer, Ok(marked), "{} {at_ms}", world.kind);
        }
        world.store.delete(made, by("delete"), 9).await.unwrap();
        assert_eq!(
            world.store.mark_opened(mark("ann", made, 900_000)).await,
            Err(refused(Refusal::NotFound))
        );
        if let Some(sql) = &world.sql {
            let left: u64 = sql
                .read(|tx| {
                    let row = tx.query_one("SELECT CAST(COUNT(*) AS BIGINT) FROM opened", &[])?;
                    Ok::<_, RecordsError>(row.get(0)?)
                })
                .unwrap();
            assert_eq!(left, 0);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_021_recents_page_through_ties_without_a_repeat_or_a_gap() {
    for world in worlds() {
        let mut made = Vec::new();
        for n in 0..7 {
            made.push(publish_at(&world, 1, &format!("{n}.txt"), 1_000).await);
        }
        for artifact in [made[1], made[4], made[5]] {
            let marked = world.store.mark_opened(mark("ann", artifact, 2_000)).await;
            assert_eq!(marked, Ok(Marked::Written));
        }
        let mut seen = Vec::new();
        let mut below: Option<LibraryPlace> = None;
        loop {
            let page = walk(&world, "ann", LibraryOrder::Recent { below }, 2).await;
            let Some(last) = page.last() else { break };
            below = Some(last.at);
            seen.extend(page.iter().map(|row| row.id));
        }
        let expected = [5, 4, 1, 6, 3, 2, 0].map(|n: usize| made[n]);
        assert_eq!(seen, expected, "{}", world.kind);
        for (limit, more) in [(6, true), (7, false)] {
            let walk = LibraryWalk {
                organization: None,
                person: "ann".into(),
                order: LibraryOrder::Recent { below: None },
                limit,
            };
            assert_eq!(world.store.walk(walk).await.unwrap().more, more);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_022_facets_name_each_kind_and_app_that_exists() {
    for world in worlds() {
        publish_at(&world, 1, "Straße ΟΔΟΣ.txt", 1_000).await;
        publish_at(&world, 1, "other.txt", 1_000).await;
        let mut write = publish(2, "chart.html");
        write.version.media_type = MediaType::parse("text/html").unwrap();
        write.version.source = ArtifactSource::App {
            app: ExtensionAppId::new("charts").unwrap(),
        };
        world.store.write("page".into(), write).await.unwrap();
        let facets = world
            .store
            .facets(None, None, ROOMY)
            .await
            .unwrap()
            .unwrap();
        let mut kinds: Vec<(&str, bool)> = facets
            .iter()
            .map(|facet| (facet.media_type.as_str(), facet.app.is_some()))
            .collect();
        kinds.sort_unstable();
        assert_eq!(
            kinds,
            [("text/html", true), ("text/plain", false)],
            "{}",
            world.kind
        );
        let named = |holds: &str| {
            let holds = FoldedName::of(holds);
            let store = world.store.clone();
            async move {
                store
                    .facets(None, Some(holds), ROOMY)
                    .await
                    .unwrap()
                    .unwrap()
            }
        };
        assert_eq!(named("οδος").await.len(), 1, "{}", world.kind);
        assert_eq!(named("CHART").await.len(), 1);
        assert_eq!(named("missing").await.len(), 0);
        assert_eq!(named("%").await.len(), 0);
        assert_eq!(named("").await.len(), facets.len());
        for bound in [
            FacetsBound {
                artifacts: 2,
                ..ROOMY
            },
            FacetsBound { facets: 1, ..ROOMY },
        ] {
            assert_eq!(world.store.facets(None, None, bound).await.unwrap(), None);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_020_a_place_past_every_row_reads_from_the_start() {
    for world in worlds() {
        publish_at(&world, 1, "plan.txt", 1_000).await;
        let below = Some(LibraryPlace {
            at: u64::MAX,
            seq: u64::MAX,
        });
        for order in [
            LibraryOrder::Newest {
                below: Some(u64::MAX),
            },
            LibraryOrder::Recent { below },
        ] {
            assert_eq!(walk(&world, "ann", order, 10).await.len(), 1);
        }
        let facets = world
            .store
            .facets(None, Some(FoldedName::of("pl\0an")), ROOMY);
        assert_eq!(facets.await.unwrap(), Some(Vec::new()), "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_006_a_chat_reads_only_the_files_of_artifacts_it_links() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        world
            .store
            .write("two".into(), revise(made.id, 1))
            .await
            .unwrap();
        let first = world.store.versions(made.id).await.unwrap()[0].file.clone();
        let read = |n: u8, file: PublishedFile| {
            let store = world.store.clone();
            async move { store.read_published(chat(n), file, 0, 100).await }
        };
        assert_eq!(read(1, first.clone()).await, Ok(b"one".to_vec()));
        assert_eq!(
            read(2, first.clone()).await,
            Err(ArtifactStoreError::NotFound)
        );
        let renamed_type = PublishedFile::new(
            Sha256Digest::parse(&first.digest().to_string()).unwrap(),
            MediaType::parse("text/html").unwrap(),
            first.size(),
        )
        .unwrap();
        assert_eq!(
            read(1, renamed_type).await,
            Err(ArtifactStoreError::NotFound)
        );
        world
            .store
            .unlink(made.id, chat(1), by("unlink"), UnlinkBy::ArtifactOwner, 5)
            .await
            .unwrap();
        assert_eq!(
            read(1, first).await,
            Err(ArtifactStoreError::NotFound),
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_034_walk_and_facets_isolate_organizations() {
    use crate::support::{ann, publish_as};
    use nessa_artifacts::application::ArtifactOwner;
    use nessa_auth_ports::domain::{OrganizationId, Owner, PrincipalId};

    let org_a = OrganizationId::new("org-a").unwrap();
    let org_b = OrganizationId::new("org-b").unwrap();
    let app = ann().app;
    let owner_a = ArtifactOwner {
        owner: Owner::person(org_a.clone(), PrincipalId::new("ann").unwrap()),
        app: app.clone(),
    };
    let owner_b = ArtifactOwner {
        owner: Owner::person(org_b.clone(), PrincipalId::new("bob").unwrap()),
        app,
    };

    for world in worlds() {
        let write_a = at(publish_as(1, "alpha.txt", owner_a.clone()), 1_000);
        let id_a = world.store.write("a".into(), write_a).await.unwrap().id;

        for idx in 0..4_u64 {
            let write_b = at(
                publish_as(2, &format!("beta-{idx}.txt"), owner_b.clone()),
                2_000 + idx,
            );
            world
                .store
                .write(format!("b-{idx}").into(), write_b)
                .await
                .unwrap();
        }

        for order in [
            LibraryOrder::Newest { below: None },
            LibraryOrder::Recent { below: None },
        ] {
            let page = world
                .store
                .walk(LibraryWalk {
                    organization: Some(org_a.clone()),
                    person: "ann".into(),
                    order,
                    limit: 1,
                })
                .await
                .unwrap();
            assert_eq!(
                page.rows.iter().map(|row| row.id).collect::<Vec<_>>(),
                vec![id_a],
                "{}",
                world.kind
            );
            assert!(!page.more, "{}", world.kind);
        }

        let tight = FacetsBound {
            artifacts: 2,
            facets: 10,
        };
        let facets_a = world
            .store
            .facets(Some(org_a.clone()), None, tight)
            .await
            .unwrap();
        assert_eq!(facets_a.as_ref().map(Vec::len), Some(1), "{}", world.kind);
        assert_eq!(
            world
                .store
                .facets(Some(org_b.clone()), None, tight)
                .await
                .unwrap(),
            None,
            "{}",
            world.kind
        );
    }
}
