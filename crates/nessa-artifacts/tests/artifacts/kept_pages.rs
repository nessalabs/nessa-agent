use crate::support::*;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::application::{
    ArtifactStoreError, ChatArtifacts, Keeping, PageKeep, RecordsError,
};
use nessa_artifacts::domain::Refusal;

const MOST: usize = 3;

fn keep(person: &str, artifact: ArtifactId, version: u32) -> PageKeep {
    PageKeep {
        person: person.into(),
        artifact,
        version,
        title: format!("Page {version}"),
        most: MOST,
    }
}

async fn page(world: &World, n: u8) -> ArtifactId {
    let name = format!("page-{n}.html");
    let write = publish(1, &name);
    world.store.write(name.into(), write).await.unwrap().id
}

async fn listed(world: &World, person: &str) -> Vec<(ArtifactId, u32)> {
    let pages = world.store.kept_pages(person.into()).await.unwrap();
    assert!(pages.iter().all(|page| page.file.size() > 0));
    pages
        .iter()
        .map(|page| {
            assert_eq!(page.title, format!("Page {}", page.version));
            (page.artifact, page.version)
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_chatview_027_pages_stay_in_the_order_they_were_kept_and_one_more_is_refused() {
    for world in worlds() {
        let mut made = Vec::new();
        for n in 0..4 {
            made.push(page(&world, n).await);
        }
        for id in &made[..3] {
            let kept = world.store.keep_page(keep("ann", *id, 1)).await.unwrap();
            assert_eq!(kept, Keeping::Kept, "{}", world.kind);
        }
        let more = world.store.keep_page(keep("ann", made[3], 1)).await;
        assert_eq!(more.unwrap(), Keeping::Full, "{}", world.kind);
        let revised = revise(made[0], 1);
        world.store.write("again".into(), revised).await.unwrap();
        assert_eq!(listed(&world, "ann").await[0], (made[0], 1));
        let newer = world.store.keep_page(keep("ann", made[0], 2)).await;
        assert_eq!(newer.unwrap(), Keeping::Kept, "{}", world.kind);
        assert_eq!(
            listed(&world, "ann").await,
            [(made[0], 2), (made[1], 1), (made[2], 1)],
            "{}",
            world.kind
        );
        assert_eq!(listed(&world, "bob").await, [], "{}", world.kind);
        let other = world.store.keep_page(keep("bob", made[3], 1)).await;
        assert_eq!(other.unwrap(), Keeping::Kept);
        for _ in 0..2 {
            world.store.drop_page("ann".into(), made[1]).await.unwrap();
        }
        world
            .store
            .keep_page(keep("ann", made[3], 1))
            .await
            .unwrap();
        assert_eq!(
            listed(&world, "ann").await,
            [(made[0], 2), (made[2], 1), (made[3], 1)],
            "{}",
            world.kind
        );
        assert_eq!(listed(&world, "bob").await, [(made[3], 1)]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_chatview_026_a_deleted_page_leaves_every_list_and_cannot_be_kept() {
    for world in worlds() {
        let (first, second) = (page(&world, 1).await, page(&world, 2).await);
        for (person, artifact) in [("ann", first), ("ann", second), ("bob", first)] {
            world
                .store
                .keep_page(keep(person, artifact, 1))
                .await
                .unwrap();
        }
        let missing = world.store.keep_page(keep("ann", first, 9)).await;
        assert!(matches!(
            missing,
            Err(ArtifactStoreError::Records(RecordsError::Refused(
                Refusal::NotFound
            )))
        ));
        world
            .store
            .delete(first, by("delete"), 5_000)
            .await
            .unwrap();
        assert_eq!(listed(&world, "ann").await, [(second, 1)], "{}", world.kind);
        assert_eq!(listed(&world, "bob").await, [], "{}", world.kind);
        let gone = world.store.keep_page(keep("ann", first, 1)).await;
        assert!(gone.is_err(), "{}", world.kind);
        world
            .store
            .release_chat(chat(1), ann(), ChatArtifacts::Delete, by("gone"), 9_000)
            .await
            .unwrap();
        assert_eq!(listed(&world, "ann").await, [], "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_chatview_026_every_change_of_a_list_wakes_who_follows() {
    for world in worlds() {
        let first = page(&world, 1).await;
        let mut changes = world.store.changes();
        changes.mark_unchanged();
        world.store.keep_page(keep("ann", first, 1)).await.unwrap();
        assert!(changes.has_changed().unwrap(), "{}", world.kind);
        changes.mark_unchanged();
        world.store.drop_page("ann".into(), first).await.unwrap();
        assert!(changes.has_changed().unwrap(), "{}", world.kind);
        changes.mark_unchanged();
        world
            .store
            .delete(first, by("delete"), 5_000)
            .await
            .unwrap();
        assert!(changes.has_changed().unwrap(), "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_chatview_027_pages_kept_at_once_never_pass_the_limit() {
    for world in worlds() {
        let mut asks = Vec::new();
        for n in 0..6 {
            let id = page(&world, n).await;
            let store = world.store.clone();
            asks.push(tokio::spawn(async move {
                store.keep_page(keep("ann", id, 1)).await.unwrap()
            }));
        }
        let mut kept = 0;
        for ask in asks {
            kept += usize::from(ask.await.unwrap() == Keeping::Kept);
        }
        assert_eq!(kept, MOST, "{}", world.kind);
        assert_eq!(listed(&world, "ann").await.len(), MOST, "{}", world.kind);
    }
}
