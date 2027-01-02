use crate::support::*;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_artifacts::{
    application::{
        Arrange, ArrangeAsk, Arranged, ArtifactStoreError, AuditAction, ChatArtifacts,
        FolderAction, FolderWalk, LibraryOrder, LibraryWalk, WriteRequest, WriteTarget,
    },
    domain::{FolderId, Place, ProjectId, Refusal, MAX_FOLDERS, MAX_FOLDER_DEPTH},
    infrastructure::{RecordsFault, SqlArtifactRecords},
};
use nessa_auth_ports::{
    application::group_admin::GroupResources,
    domain::{GroupRefusal, OrganizationId, Owner, PrincipalId},
};

type Answer = Result<Arranged, ArtifactStoreError>;

fn project(id: &str) -> ProjectId {
    ProjectId::new(id).unwrap()
}

fn in_project(id: &str) -> Place {
    Place::Project(project(id))
}

async fn ask(world: &World, request: &str, arrange: Arrange) -> Answer {
    world
        .store
        .arrange(ArrangeAsk {
            arrange,
            by: by(request),
            at_ms: 7,
        })
        .await
}

fn new_folder(called: &str, place: Place) -> Arrange {
    Arrange::NewFolder {
        owner: ann().owner,
        name: name(called),
        place,
        fresh: FolderId::fresh(),
    }
}

async fn make(world: &World, called: &str, place: Place) -> FolderId {
    let made = ask(world, &format!("make {called}"), new_folder(called, place))
        .await
        .unwrap();
    FolderId::parse(&made.item).unwrap()
}

fn move_folder(id: FolderId, place: Place) -> Arrange {
    Arrange::MoveFolder { id, place }
}

fn move_artifact(id: ArtifactId, place: Place) -> Arrange {
    Arrange::MoveArtifact { id, place }
}

fn rename_artifact(id: ArtifactId, expected: &str, called: &str, same_kind: bool) -> Arrange {
    Arrange::RenameArtifact {
        id,
        expected: name(expected),
        name: name(called),
        same_kind,
    }
}

async fn place_of(world: &World, id: ArtifactId) -> Place {
    world.store.artifact(id).await.unwrap().unwrap().place
}

async fn folder_place(world: &World, id: FolderId) -> Place {
    world.store.folder(id).await.unwrap().unwrap().place
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_001_no_folder_goes_into_itself_or_what_it_holds() {
    for world in worlds() {
        let a = make(&world, "a", Place::Top).await;
        let b = make(&world, "b", Place::Folder(a)).await;
        let c = make(&world, "c", Place::Folder(b)).await;
        for (request, into) in [("itself", a), ("child", b), ("grandchild", c)] {
            assert_eq!(
                ask(&world, request, move_folder(a, Place::Folder(into))).await,
                Err(refused(Refusal::FolderLoop)),
                "{} {request}",
                world.kind
            );
        }
        assert_eq!(folder_place(&world, a).await, Place::Top);
        assert_eq!(folder_place(&world, c).await, Place::Folder(b));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_001_two_moves_that_close_a_loop_end_with_one_made() {
    for world in worlds() {
        for round in 0..8 {
            let a = make(&world, &format!("a{round}"), Place::Top).await;
            let b = make(&world, &format!("b{round}"), Place::Top).await;
            let (one, two) = (format!("one{round}"), format!("two{round}"));
            let (first, second) = tokio::join!(
                ask(&world, &one, move_folder(a, Place::Folder(b))),
                world.store.arrange(ArrangeAsk {
                    arrange: move_folder(b, Place::Folder(a)),
                    by: nessa_agent_ports::agent_execution::permissions::ActionContext::new(
                        "bo", "desktop", two,
                    )
                    .unwrap(),
                    at_ms: 7,
                }),
            );
            let refusals: Vec<_> = [first, second]
                .into_iter()
                .filter_map(Result::err)
                .collect();
            assert_eq!(refusals, [refused(Refusal::FolderLoop)], "{}", world.kind);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_002_deleting_a_folder_puts_what_it_held_where_it_was() {
    for world in worlds() {
        let outer = make(&world, "outer", in_project("ch_one")).await;
        let gone = make(&world, "gone", Place::Folder(outer)).await;
        let inner = make(&world, "inner", Place::Folder(gone)).await;
        let plan = world.publish(1, "plan.md", "text").await.id;
        let deep = world.publish(1, "deep.md", "text").await.id;
        ask(&world, "in", move_artifact(plan, Place::Folder(gone)))
            .await
            .unwrap();
        ask(&world, "deep", move_artifact(deep, Place::Folder(inner)))
            .await
            .unwrap();
        let before = world.store.artifact(plan).await.unwrap().unwrap().change;
        let deleted = ask(&world, "delete", Arrange::DeleteFolder { id: gone })
            .await
            .unwrap();
        assert_eq!(deleted.emptied.len(), 1, "{}", world.kind);
        assert_eq!(deleted.emptied[0].id, plan);
        assert_eq!(deleted.emptied[0].change, before + 1);
        assert_eq!(place_of(&world, plan).await, Place::Folder(outer));
        assert_eq!(place_of(&world, deep).await, Place::Folder(inner));
        assert_eq!(folder_place(&world, inner).await, Place::Folder(outer));
        assert_eq!(world.store.folder(gone).await.unwrap(), None);
        let again = ask(&world, "delete", Arrange::DeleteFolder { id: gone })
            .await
            .unwrap();
        assert!(again.applied && again.emptied.is_empty(), "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_002_nothing_goes_into_a_folder_that_is_gone() {
    for world in worlds() {
        let gone = make(&world, "gone", Place::Top).await;
        let other = make(&world, "other", Place::Top).await;
        let plan = world.publish(1, "plan.md", "text").await.id;
        ask(&world, "delete", Arrange::DeleteFolder { id: gone })
            .await
            .unwrap();
        for (request, arrange) in [
            ("artifact", move_artifact(plan, Place::Folder(gone))),
            ("folder", move_folder(other, Place::Folder(gone))),
            ("new", new_folder("new", Place::Folder(gone))),
        ] {
            assert_eq!(
                ask(&world, request, arrange).await,
                Err(refused(Refusal::FolderGone)),
                "{} {request}",
                world.kind
            );
        }
        let files = world.files().await;
        let mut write = publish(1, "unused");
        write.target = WriteTarget::Unlinked {
            owner: ann(),
            name: name("made.md"),
            fresh: fresh(),
            place: Place::Folder(gone),
        };
        assert_eq!(
            world.store.write(b"text".to_vec(), write).await,
            Err(refused(Refusal::FolderGone)),
            "{}",
            world.kind
        );
        assert_eq!(world.files().await, files, "{}", world.kind);
        assert_eq!(place_of(&world, plan).await, Place::Top);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_002_a_move_and_a_deletion_at_once_lose_nothing() {
    for world in worlds() {
        for round in 0..8 {
            let folder = make(&world, &format!("f{round}"), Place::Top).await;
            let plan = world
                .publish(1, &format!("plan{round}.md"), "text")
                .await
                .id;
            let (into, away) = (format!("into{round}"), format!("away{round}"));
            let (moved, deleted) = tokio::join!(
                ask(&world, &into, move_artifact(plan, Place::Folder(folder))),
                ask(&world, &away, Arrange::DeleteFolder { id: folder }),
            );
            deleted.unwrap();
            assert!(
                matches!(&moved, Ok(moved) if moved.applied)
                    || moved == Err(refused(Refusal::FolderGone)),
                "{} {moved:?}",
                world.kind
            );
            assert_eq!(place_of(&world, plan).await, Place::Top, "{}", world.kind);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_003_two_windows_moving_one_artifact_end_the_same() {
    for world in worlds() {
        let a = make(&world, "a", Place::Top).await;
        let b = make(&world, "b", Place::Top).await;
        let plan = world.publish(1, "plan.md", "text").await.id;
        let (one, two) = tokio::join!(
            ask(&world, "one", move_artifact(plan, Place::Folder(a))),
            ask(&world, "two", move_artifact(plan, Place::Folder(b))),
        );
        let (one, two) = (one.unwrap(), two.unwrap());
        assert_ne!(one.change, two.change, "{}", world.kind);
        let last = if one.change > two.change { one } else { two };
        let stands = world.store.artifact(plan).await.unwrap().unwrap();
        assert_eq!(
            (stands.place, stands.change),
            (last.place, last.change),
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_004_a_request_sent_again_gets_its_first_answer() {
    for world in worlds() {
        let folder = make(&world, "folder", Place::Top).await;
        let plan = world.publish(1, "plan.md", "text").await.id;
        let into = move_artifact(plan, Place::Folder(folder));
        let first = ask(&world, "into", into.clone()).await.unwrap();
        ask(&world, "out", move_artifact(plan, Place::Top))
            .await
            .unwrap();
        assert_eq!(ask(&world, "into", into).await.unwrap(), first);
        assert_eq!(place_of(&world, plan).await, Place::Top, "{}", world.kind);
        assert_eq!(
            ask(&world, "into", move_artifact(plan, in_project("ch_one"))).await,
            Err(refused(Refusal::RequestConflict)),
            "{}",
            world.kind
        );
        let made = ask(&world, "new", new_folder("new", Place::Top))
            .await
            .unwrap();
        let again = ask(&world, "new", new_folder("new", Place::Top))
            .await
            .unwrap();
        assert_eq!(made, again, "{}", world.kind);
        assert_eq!(folders(&world, None).await.len(), 2, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_004_every_folder_change_sent_again_gets_its_first_answer() {
    for world in worlds() {
        let shelf = make(&world, "shelf", Place::Top).await;
        let folder = make(&world, "folder", Place::Top).await;
        let rename = |expected: &str, called: &str| Arrange::RenameFolder {
            id: folder,
            expected: name(expected),
            name: name(called),
        };
        let changes = [
            (
                new_folder("more", Place::Folder(shelf)),
                vec![
                    new_folder("other", Place::Folder(shelf)),
                    new_folder("more", Place::Top),
                ],
            ),
            (
                rename("folder", "renamed"),
                vec![rename("folder", "other"), rename("other", "renamed")],
            ),
            (
                move_folder(folder, Place::Folder(shelf)),
                vec![
                    move_folder(folder, in_project("ch_one")),
                    move_folder(shelf, Place::Folder(shelf)),
                ],
            ),
            (
                Arrange::DeleteFolder { id: folder },
                vec![Arrange::DeleteFolder { id: shelf }],
            ),
        ];
        let mut firsts = Vec::new();
        for (at, (change, _)) in changes.iter().enumerate() {
            let first = ask(&world, &format!("{at}"), change.clone()).await.unwrap();
            assert!(first.applied, "{change:?} {}", world.kind);
            firsts.push(first);
        }
        let after = folders(&world, None).await;
        for (at, ((change, others), first)) in changes.into_iter().zip(firsts).enumerate() {
            let request = format!("{at}");
            let again = ask(&world, &request, change.clone()).await.unwrap();
            assert_eq!(again, first, "{change:?} {}", world.kind);
            for other in others {
                assert_eq!(
                    ask(&world, &request, other.clone()).await,
                    Err(refused(Refusal::RequestConflict)),
                    "{other:?} {}",
                    world.kind
                );
            }
        }
        assert_eq!(folders(&world, None).await, after, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_004_one_id_makes_an_artifact_or_arranges_never_both() {
    for world in worlds() {
        let make = |request: &str| {
            let mut write = publish(1, "unused");
            write.target = WriteTarget::Unlinked {
                owner: ann(),
                name: name("made.md"),
                fresh: fresh(),
                place: Place::Top,
            };
            write.request = Some(WriteRequest::new(request, b"made.md").unwrap());
            write
        };
        let new = || new_folder("folder", Place::Top);
        ask(&world, "folder first", new()).await.unwrap();
        assert_eq!(
            world
                .store
                .write(b"text".to_vec(), make("folder first"))
                .await,
            Err(refused(Refusal::RequestConflict)),
            "{}",
            world.kind
        );
        world
            .store
            .write(b"text".to_vec(), make("artifact first"))
            .await
            .unwrap();
        assert_eq!(
            ask(&world, "artifact first", new()).await,
            Err(refused(Refusal::RequestConflict)),
            "{}",
            world.kind
        );
        assert_eq!(folders(&world, None).await.len(), 1, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_004_a_lost_answer_is_given_again() {
    for world in worlds() {
        let plan = world.publish(1, "plan.md", "text").await.id;
        let into = move_artifact(plan, in_project("ch_one"));
        world.records_faults.next(RecordsFault::OutcomeLost);
        assert!(ask(&world, "into", into.clone()).await.is_err());
        let given = ask(&world, "into", into).await.unwrap();
        assert!(given.applied, "{}", world.kind);
        assert_eq!(
            world.store.artifact(plan).await.unwrap().unwrap().change,
            given.change,
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_005_a_name_is_given_only_to_what_was_read() {
    for world in worlds() {
        let plan = world.publish(1, "plan.md", "text").await;
        let named = |request, expected, called, same_kind| {
            ask(
                &world,
                request,
                rename_artifact(plan.id, expected, called, same_kind),
            )
        };
        assert_eq!(
            named("stale", "seen.md", "trip.md", true).await,
            Err(refused(Refusal::Stale))
        );
        assert_eq!(
            named("kind", "plan.md", "plan.html", false).await,
            Err(refused(Refusal::KindChanged))
        );
        let renamed = named("name", "plan.md", "Trip.md", true).await.unwrap();
        assert_eq!(renamed.name, name("Trip.md"), "{}", world.kind);
        let linked = world.store.in_chat(chat(1)).await.unwrap();
        assert_eq!(linked[0].link.name, Some(name("plan.md")), "{}", world.kind);
        assert_eq!(linked[0].artifact.name, name("Trip.md"));
        let next = world.publish(1, "plan.md", "more").await;
        assert_eq!((next.id, next.version), (plan.id, 2), "{}", world.kind);

        ask(
            &world,
            "moved",
            move_artifact(plan.id, in_project("ch_one")),
        )
        .await
        .unwrap();
        let after = named("after", "Trip.md", "Road.md", true).await.unwrap();
        assert_eq!(after.name, name("Road.md"), "{}", world.kind);

        let folder = make(&world, "folder", Place::Top).await;
        let rename = |expected| Arrange::RenameFolder {
            id: folder,
            expected: name(expected),
            name: name("trips"),
        };
        assert_eq!(
            ask(&world, "old", rename("seen")).await,
            Err(refused(Refusal::Stale))
        );
        let renamed = ask(&world, "new", rename("folder")).await.unwrap();
        assert_eq!((renamed.change, renamed.name), (2, name("trips")));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_006_a_folder_holds_only_its_owners_things() {
    for world in worlds() {
        let ours = make(&world, "ours", in_project("ch_one")).await;
        let theirs = ask(
            &world,
            "theirs",
            Arrange::NewFolder {
                owner: team().owner,
                name: name("theirs"),
                place: Place::Top,
                fresh: FolderId::fresh(),
            },
        )
        .await
        .unwrap();
        let theirs = FolderId::parse(&theirs.item).unwrap();
        let plan = world.publish(1, "plan.md", "text").await.id;
        for (request, arrange) in [
            ("artifact", move_artifact(plan, Place::Folder(theirs))),
            ("folder", move_folder(ours, Place::Folder(theirs))),
            ("new", new_folder("new", Place::Folder(theirs))),
        ] {
            assert_eq!(
                ask(&world, request, arrange).await,
                Err(refused(Refusal::OtherOwner)),
                "{} {request}",
                world.kind
            );
        }
        ask(&world, "in", move_artifact(plan, Place::Folder(ours)))
            .await
            .unwrap();
        let moved = world
            .store
            .move_owner(chat(1), team().owner, by("give"), 9)
            .await
            .unwrap();
        let given = world.store.artifact(plan).await.unwrap().unwrap();
        assert_eq!(given.owner, team(), "{}", world.kind);
        assert_eq!(given.place, in_project("ch_one"), "{}", world.kind);
        assert_eq!(given.change, moved[0].change, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_006_a_team_with_a_folder_is_kept() {
    for world in worlds() {
        let Some(sql) = world.sql.clone() else {
            continue;
        };
        ask(
            &world,
            "theirs",
            Arrange::NewFolder {
                owner: team().owner,
                name: name("theirs"),
                place: Place::Top,
                fresh: FolderId::fresh(),
            },
        )
        .await
        .unwrap();
        let keeps =
            tokio::task::spawn_blocking(move || SqlArtifactRecords::new(sql).keeps(&team().owner))
                .await
                .unwrap();
        assert_eq!(
            keeps,
            Ok(Some(GroupRefusal::OwnsResources)),
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_006_a_restore_gives_folders_with_what_they_hold() {
    for world in worlds() {
        let Some(sql) = world.sql.clone() else {
            continue;
        };
        let folder = make(&world, "folder", Place::Top).await;
        let plan = world.publish(1, "plan.md", "text").await.id;
        ask(&world, "in", move_artifact(plan, Place::Folder(folder)))
            .await
            .unwrap();
        tokio::task::spawn_blocking(move || {
            SqlArtifactRecords::new(sql).restored(&[], Some(&team().owner), &by("accept"), 9)
        })
        .await
        .unwrap()
        .unwrap();
        assert_eq!(place_of(&world, plan).await, Place::Folder(folder));
        let given = world.store.folder(folder).await.unwrap().unwrap();
        assert_eq!(given.owner, team().owner, "{}", world.kind);
        let kept = world.store.folder_audit(folder).await.unwrap();
        assert_eq!(kept.last().unwrap().action, FolderAction::OwnerMoved);
    }
}

async fn folders(world: &World, project: Option<ProjectId>) -> Vec<String> {
    let mut found = Vec::new();
    let mut after = 0;
    loop {
        let page = world
            .store
            .folders(FolderWalk {
                organization: None,
                project: project.clone(),
                after,
                limit: 2,
            })
            .await
            .unwrap();
        let Some(last) = page.last() else {
            return found;
        };
        after = last.seq;
        found.extend(
            page.iter()
                .map(|listed| listed.folder.name.as_str().to_owned()),
        );
    }
}

async fn project_listed(world: &World, id: ArtifactId) -> Option<ProjectId> {
    let page = world
        .store
        .walk(LibraryWalk {
            organization: None,
            person: "ann".into(),
            order: LibraryOrder::Recent { below: None },
            limit: 10,
        })
        .await
        .unwrap();
    page.rows
        .into_iter()
        .find(|row| row.id == id)
        .unwrap()
        .project
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_007_what_is_in_a_folder_is_in_its_project() {
    for world in worlds() {
        let outer = make(&world, "outer", in_project("ch_one")).await;
        let inner = make(&world, "inner", Place::Folder(outer)).await;
        make(&world, "loose", Place::Top).await;
        let plan = world.publish(1, "plan.md", "text").await.id;
        assert_eq!(project_listed(&world, plan).await, None, "{}", world.kind);
        ask(&world, "in", move_artifact(plan, Place::Folder(inner)))
            .await
            .unwrap();
        assert_eq!(project_listed(&world, plan).await, Some(project("ch_one")));
        ask(&world, "other", move_folder(outer, in_project("ch_two")))
            .await
            .unwrap();
        assert_eq!(project_listed(&world, plan).await, Some(project("ch_two")));
        assert!(folders(&world, Some(project("ch_one"))).await.is_empty());
        assert_eq!(
            folders(&world, Some(project("ch_two"))).await,
            ["outer", "inner"],
            "{}",
            world.kind
        );
        assert_eq!(folders(&world, None).await, ["outer", "inner", "loose"]);
        ask(&world, "top", move_folder(inner, Place::Top))
            .await
            .unwrap();
        assert_eq!(project_listed(&world, plan).await, None, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_007_an_artifact_stays_in_its_chats_project_without_the_chat() {
    for world in worlds() {
        let mut write = publish(1, "plan.md");
        if let WriteTarget::Named {
            project: made_in, ..
        } = &mut write.target
        {
            *made_in = Some(project("ch_one"));
        }
        let plan = world.store.write(b"text".to_vec(), write).await.unwrap().id;
        world
            .store
            .release_chat(chat(1), ann(), ChatArtifacts::Keep, by("gone"), 9)
            .await
            .unwrap();
        assert_eq!(
            place_of(&world, plan).await,
            in_project("ch_one"),
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_008_folders_have_a_most_and_a_deepest() {
    for world in worlds() {
        let mut chain = vec![make(&world, "0", Place::Top).await];
        for depth in 1..MAX_FOLDER_DEPTH {
            let into = Place::Folder(*chain.last().unwrap());
            chain.push(make(&world, &depth.to_string(), into).await);
        }
        let deepest = Place::Folder(*chain.last().unwrap());
        assert_eq!(
            ask(&world, "deeper", new_folder("deeper", deepest)).await,
            Err(refused(Refusal::FoldersFull)),
            "{}",
            world.kind
        );
        let tall = make(&world, "tall", Place::Top).await;
        make(&world, "in tall", Place::Folder(tall)).await;
        let into = |at: u32| move_folder(tall, Place::Folder(chain[at as usize]));
        assert_eq!(
            ask(&world, "too deep", into(MAX_FOLDER_DEPTH - 2)).await,
            Err(refused(Refusal::FoldersFull)),
            "{}",
            world.kind
        );
        ask(&world, "fits", into(MAX_FOLDER_DEPTH - 3))
            .await
            .unwrap();
        for more in chain.len() as u64 + 2..MAX_FOLDERS {
            make(&world, &format!("more {more}"), Place::Top).await;
        }
        assert_eq!(
            ask(&world, "one more", new_folder("one more", Place::Top)).await,
            Err(refused(Refusal::FoldersFull)),
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_010_every_change_keeps_what_was_before() {
    for world in worlds() {
        let folder = make(&world, "folder", Place::Top).await;
        let plan = world.publish(1, "plan.md", "text").await;
        ask(&world, "in", move_artifact(plan.id, Place::Folder(folder)))
            .await
            .unwrap();
        ask(
            &world,
            "name",
            rename_artifact(plan.id, "plan.md", "trip.md", true),
        )
        .await
        .unwrap();
        ask(&world, "delete", Arrange::DeleteFolder { id: folder })
            .await
            .unwrap();
        let place = Place::Folder(folder).to_string();
        let kept: Vec<_> = world
            .store
            .audit(plan.id)
            .await
            .unwrap()
            .into_iter()
            .filter(|entry| matches!(entry.action, AuditAction::Moved | AuditAction::Renamed))
            .map(|entry| {
                (
                    entry.by.request_id().to_owned(),
                    entry.before.unwrap(),
                    entry.after.unwrap(),
                )
            })
            .collect();
        assert_eq!(
            kept,
            [
                ("in".into(), "top".into(), place.clone()),
                ("name".into(), "plan.md".into(), "trip.md".into()),
                ("delete".into(), place, "top".into()),
            ],
            "{}",
            world.kind
        );
        let kept: Vec<_> = world
            .store
            .folder_audit(folder)
            .await
            .unwrap()
            .into_iter()
            .map(|entry| (entry.action, entry.change, entry.before, entry.after))
            .collect();
        assert_eq!(
            kept,
            [
                (FolderAction::Made, 1, None, Some("top folder".into())),
                (FolderAction::Deleted, 2, Some("top folder".into()), None),
            ],
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_002_what_was_in_a_removed_project_is_at_the_top_of_the_library() {
    for world in worlds() {
        let outer = make(&world, "outer", in_project("ch_gone")).await;
        let inner = make(&world, "inner", Place::Folder(outer)).await;
        let stays = make(&world, "stays", in_project("ch_other")).await;
        let plan = world.publish(1, "plan.md", "text").await.id;
        let held = world.publish(1, "held.md", "text").await.id;
        ask(&world, "plan", move_artifact(plan, in_project("ch_gone")))
            .await
            .unwrap();
        ask(&world, "held", move_artifact(held, Place::Folder(inner)))
            .await
            .unwrap();
        for request in ["remove", "again"] {
            world
                .store
                .leave_project(project("ch_gone"), by(request), 9)
                .await
                .unwrap();
        }
        assert_eq!(place_of(&world, plan).await, Place::Top, "{}", world.kind);
        assert_eq!(place_of(&world, held).await, Place::Folder(inner));
        assert_eq!(folder_place(&world, outer).await, Place::Top);
        assert_eq!(folder_place(&world, inner).await, Place::Folder(outer));
        assert_eq!(folder_place(&world, stays).await, in_project("ch_other"));
        for folder in [outer, inner] {
            let folder = world.store.folder(folder).await.unwrap().unwrap();
            assert_eq!(folder.project, None);
        }
        let kept = world.store.folder_audit(outer).await.unwrap();
        let last = kept.last().unwrap();
        assert_eq!(kept.len(), 2, "{}", world.kind);
        assert_eq!(last.action, FolderAction::Moved);
        assert_eq!(last.before.as_deref(), Some("project:ch_gone"));
        assert_eq!(last.after.as_deref(), Some("top"));
        assert_eq!(last.by, by("remove"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_folder_011_walk_isolates_organizations() {
    let other_org = OrganizationId::new("org_other").unwrap();
    let other_owner = Owner::person(other_org.clone(), PrincipalId::new("bob").unwrap());
    for world in worlds() {
        make(&world, "org-one-top", Place::Top).await;
        make(&world, "org-one-proj", in_project("ch_shared")).await;
        ask(
            &world,
            "other-top",
            Arrange::NewFolder {
                owner: other_owner.clone(),
                name: name("org-two-top"),
                place: Place::Top,
                fresh: FolderId::fresh(),
            },
        )
        .await
        .unwrap();
        ask(
            &world,
            "other-proj",
            Arrange::NewFolder {
                owner: other_owner.clone(),
                name: name("org-two-proj"),
                place: in_project("ch_shared"),
                fresh: FolderId::fresh(),
            },
        )
        .await
        .unwrap();

        let walk_org = |org: Option<OrganizationId>, proj: Option<ProjectId>| {
            let store = &world.store;
            async move {
                store
                    .folders(FolderWalk {
                        organization: org,
                        project: proj,
                        after: 0,
                        limit: 20,
                    })
                    .await
                    .unwrap()
                    .into_iter()
                    .map(|listed| listed.folder.name.as_str().to_owned())
                    .collect::<Vec<_>>()
            }
        };

        let org_one = ann().owner.organization().clone();
        assert_eq!(
            walk_org(Some(org_one.clone()), None).await,
            ["org-one-top", "org-one-proj"],
            "{}",
            world.kind
        );
        assert_eq!(
            walk_org(Some(org_one), Some(project("ch_shared"))).await,
            ["org-one-proj"],
            "{}",
            world.kind
        );
        assert_eq!(
            walk_org(Some(other_org.clone()), None).await,
            ["org-two-top", "org-two-proj"],
            "{}",
            world.kind
        );
        assert_eq!(
            walk_org(Some(other_org.clone()), Some(project("ch_shared"))).await,
            ["org-two-proj"],
            "{}",
            world.kind
        );
        assert_eq!(walk_org(None, None).await.len(), 4, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn new_folder_receipt_conflicts_across_different_owners() {
    for world in worlds() {
        let personal = ann().owner;
        let group = Owner::new(
            personal.organization().clone(),
            nessa_auth_ports::domain::OwnerRef::Group(
                nessa_auth_ports::domain::GroupId::new("grp-eng").unwrap(),
            ),
        );
        let first = ask(
            &world,
            "same-req-id",
            Arrange::NewFolder {
                owner: personal,
                name: name("Shared"),
                place: Place::Top,
                fresh: FolderId::fresh(),
            },
        )
        .await
        .unwrap();
        assert!(first.applied, "{}", world.kind);

        let second = ask(
            &world,
            "same-req-id",
            Arrange::NewFolder {
                owner: group,
                name: name("Shared"),
                place: Place::Top,
                fresh: FolderId::fresh(),
            },
        )
        .await;
        assert_eq!(
            second,
            Err(refused(Refusal::RequestConflict)),
            "{}",
            world.kind
        );
    }
}
