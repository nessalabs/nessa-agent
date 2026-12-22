use crate::world::{agent, asks, fails_after, merges, person, World, CAP};
use nessa_docs::application::{NewText, Save};
use nessa_docs::domain::{Author, DocRefusal, NoRoom, ThreadId};
use nessa_docs_core::edits::EditRefusal;
use nessa_docs_core::saved_log::VersionBy;

fn whole(request: &str, author: Author, base: u32, text: &str) -> Save {
    Save {
        author,
        request: asks(request),
        new: NewText::Whole {
            base,
            text: text.into(),
        },
        thread: None,
    }
}

fn replacement(request: &str, base: u32, text: &str) -> Save {
    Save {
        new: NewText::Replacement {
            base,
            text: text.into(),
        },
        ..whole(request, agent("ana"), base, text)
    }
}

#[tokio::test]
async fn spec_livedoc_017_seen_while_someone_has_it_open() {
    for merge in merges() {
        let world = World::new(merge, "one two three");
        let mut ben = world.join("ben").await;
        let save = replacement("r1", 1, "one 2 three");
        assert_eq!(world.live.save(&world.doc, &save).await, Ok(2));
        assert_eq!(ben.catch_up().await, None);
        assert_eq!(ben.text(), "one 2 three");
        world.types(&mut ben, "three", " four").await;
        assert_eq!(world.live.done(ben.live()).await, Ok(3));
        let mine = whole("r2", person("ana"), 3, "one");
        assert_eq!(world.live.save(&world.doc, &mine).await, Ok(4));
        ben.catch_up().await;
        assert_eq!(ben.text(), "one");
        let made = world.versions.recorded(&world.doc);
        let by: Vec<_> = made.iter().map(|version| version.by).collect();
        assert_eq!(
            by,
            [VersionBy::Replacement, VersionBy::Typing, VersionBy::Edit]
        );
        assert_eq!(made[2].contributors, [person("ana")]);
    }
}

#[tokio::test]
async fn spec_livedoc_017_typing_since_the_version_read() {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "one", " typed").await;
        for author in [agent("ana"), person("ben")] {
            let save = whole("r1", author, 1, "mine");
            let refused = world.live.save(&world.doc, &save).await;
            assert_eq!(refused, Err(DocRefusal::Stale));
            assert_eq!(world.text().await, "one typed");
            assert_eq!(world.versions.texts(&world.doc), ["one", "one typed"]);
        }
        let save = replacement("r1", 2, "one typed, mine");
        assert_eq!(world.live.save(&world.doc, &save).await, Ok(3));
        ana.catch_up().await;
        assert_eq!(ana.text(), "one typed, mine");
    }
}

#[tokio::test]
async fn spec_livedoc_017_an_older_or_unknown_version() {
    for merge in merges() {
        let world = World::new(merge, "one");
        assert_eq!(world.agent("r1", &[("one", "two")]).await, Ok(2));
        for base in [0, 1, 3] {
            let save = replacement("r2", base, "mine");
            let refused = world.live.save(&world.doc, &save).await;
            assert_eq!(refused, Err(DocRefusal::Stale));
        }
        world.versions.publish(&world.doc, "elsewhere");
        let save = replacement("r2", 2, "mine");
        let refused = world.live.save(&world.doc, &save).await;
        assert_eq!(refused, Err(DocRefusal::Stale));
        assert_eq!(world.text().await, "elsewhere");
        let save = replacement("r2", 3, "mine");
        assert_eq!(world.live.save(&world.doc, &save).await, Ok(4));
    }
}

#[tokio::test]
async fn spec_livedoc_017_an_unchanged_document() {
    for merge in merges() {
        for save in [
            replacement("r1", 1, "one"),
            whole("r1", person("ana"), 1, "one"),
        ] {
            let mut world = World::new(merge.clone(), "one");
            assert_eq!(world.live.save(&world.doc, &save).await, Ok(1));
            assert_eq!(world.versions.texts(&world.doc), ["one"]);
            assert_eq!(world.agent("r2", &[("one", "two")]).await, Ok(2));
            let mut other = replacement("r1", 2, "three");
            other.request.ask = "another ask".into();
            for _ in 0..2 {
                assert_eq!(world.live.save(&world.doc, &save).await, Ok(1));
                let refused = world.live.save(&world.doc, &other).await;
                assert_eq!(refused, Err(DocRefusal::RequestConflict));
                assert_eq!(world.text().await, "two");
                world.restart().await;
            }
        }
    }
}

#[tokio::test]
async fn spec_livedoc_017_an_unchanged_document_after_typing() {
    for merge in merges() {
        let mut lost = 0;
        for calls in 0..12 {
            for in_the_log in [false, true] {
                let mut world = World::new(merge.clone(), "one");
                let mut ana = world.join("ana").await;
                world.types(&mut ana, "one", " two").await;
                let edits = &[("one two", "one two")];
                let faults = match in_the_log {
                    true => &world.log.faults,
                    false => &world.versions.faults,
                };
                fails_after(faults, calls);
                let first = world.agent("r1", edits).await;
                if first.is_ok() {
                    assert_eq!(first, Ok(2));
                    continue;
                }
                lost += 1;
                world.restart().await;
                assert_eq!(world.agent("r1", edits).await, Ok(2));
                assert_eq!(world.agent("r2", &[("two", "2")]).await, Ok(3));
                assert_eq!(world.agent("r1", edits).await, Ok(2));
                assert_eq!(
                    world.versions.texts(&world.doc),
                    ["one", "one two", "one 2"]
                );
            }
        }
        assert!(lost > 3, "{lost}");
    }
}

#[tokio::test]
async fn spec_livedoc_017_asked_again_after_any_lost_answer() {
    for merge in merges() {
        let mut lost = 0;
        for calls in 0..12 {
            for in_the_log in [false, true] {
                let mut world = World::new(merge.clone(), "one");
                let faults = match in_the_log {
                    true => &world.log.faults,
                    false => &world.versions.faults,
                };
                fails_after(faults, calls);
                let save = replacement("r1", 1, "two");
                let first = world.live.save(&world.doc, &save).await;
                if first.is_ok() {
                    continue;
                }
                lost += 1;
                if calls % 2 == 0 {
                    world.restart().await;
                }
                assert_eq!(world.live.save(&world.doc, &save).await, Ok(2));
                assert_eq!(world.versions.texts(&world.doc), ["one", "two"]);
                let made = world.versions.recorded(&world.doc);
                assert_eq!(made[0].by, VersionBy::Replacement);
            }
        }
        assert!(lost > 4, "{lost}");
    }
}

#[tokio::test]
async fn spec_livedoc_017_too_large_or_no_version_left() {
    for merge in merges() {
        let world = World::sized(merge.clone(), "one", 8);
        let save = replacement("r1", 1, "123456789");
        let refused = world.live.save(&world.doc, &save).await;
        assert_eq!(refused, Err(DocRefusal::TooLarge));
        let world = World::new(merge, "one");
        for made in 2..=CAP {
            world.versions.publish(&world.doc, &format!("n{made}"));
        }
        let cap = u32::try_from(CAP).unwrap();
        let save = replacement("r2", cap, "last");
        let refused = world.live.save(&world.doc, &save).await;
        assert_eq!(refused, Err(DocRefusal::NoRoom(NoRoom::Versions)));
        assert_eq!(world.text().await, format!("n{CAP}"));
    }
}

#[tokio::test]
async fn spec_livedoc_005_a_refused_edit_can_be_read_again() {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "on", "li").await;
        let refused = world.agent("r1", &[("one", "1")]).await;
        let missing = EditRefusal::NotFound { edit: 0 };
        assert_eq!(refused, Err(DocRefusal::Edit(missing)));
        assert_eq!(world.versions.texts(&world.doc), ["one", "onlie"]);
        assert_eq!(world.agent("r1", &[("onlie", "1")]).await, Ok(3));
    }
}

#[tokio::test]
async fn spec_livedoc_018_the_thread_it_was_made_for() {
    let thread = ThreadId::new("t1");
    let mut owed = 0;
    for merge in merges() {
        for calls in 0..8 {
            let mut world = World::new(merge.clone(), "one");
            let mut save = replacement("r1", 1, "two");
            save.thread = Some(thread.clone());
            let refused = world.live.save(&world.doc, &save).await;
            assert_eq!(refused, Err(DocRefusal::ThreadGone));
            assert_eq!(world.text().await, "one");
            world.versions.open_thread(&world.doc, &thread);
            fails_after(&world.versions.faults, calls);
            if world.live.save(&world.doc, &save).await.is_err() {
                owed += usize::from(world.text().await == "two");
                world.restart().await;
                assert_eq!(world.live.save(&world.doc, &save).await, Ok(2));
            }
            let made = world.versions.recorded(&world.doc);
            assert_eq!(made[0].thread.as_ref(), Some(&thread), "{calls}");
        }
    }
    assert!(owed > 1, "{owed}");
}

#[tokio::test]
async fn spec_livedoc_017_another_ask_under_the_same_request() {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut save = replacement("r1", 1, "two");
        assert_eq!(world.live.save(&world.doc, &save).await, Ok(2));
        save.request.ask = "another".into();
        let refused = world.live.save(&world.doc, &save).await;
        assert_eq!(refused, Err(DocRefusal::RequestConflict));
        save.author = person("ben");
        let refused = world.live.save(&world.doc, &save).await;
        assert_eq!(refused, Err(DocRefusal::Stale));
        assert_eq!(world.text().await, "two");
    }
}

#[tokio::test]
async fn spec_livedoc_017_an_agents_whole_document_is_a_replacement() {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        let save = || whole("r1", agent("ana"), 1, "two");
        let refused = world.live.save(&world.doc, &save()).await;
        assert_eq!(refused, Err(DocRefusal::ReplaceRequired));
        world.types(&mut ana, "one", "!").await;
        let refused = world.live.save(&world.doc, &save()).await;
        assert_eq!(refused, Err(DocRefusal::Stale));
        assert_eq!(world.text().await, "one!");
    }
}

#[tokio::test]
async fn spec_livedoc_017_an_answer_waits_for_its_version() {
    let mut owed = 0;
    for merge in merges() {
        for calls in 0..8 {
            let world = World::new(merge.clone(), "one");
            let mut told = world.live.versions_made();
            let save = replacement("r1", 1, "two");
            let answered = || {
                let person = &save.author.person;
                world.live.answered(&world.doc, person, &save.request)
            };
            assert_eq!(answered().await, Ok(None));
            fails_after(&world.versions.faults, calls);
            let saved = world.live.save(&world.doc, &save).await;
            if saved.is_ok() || world.text().await != "two" {
                continue;
            }
            owed += 1;
            assert_eq!(answered().await, Ok(Some(2)), "{calls}");
            assert_eq!(told.recv().await, Ok(world.doc.clone()));
        }
    }
    assert!(owed > 1, "{owed}");
}
