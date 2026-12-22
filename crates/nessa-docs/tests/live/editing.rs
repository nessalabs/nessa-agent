use crate::world::{all_agree, edit, merges, sqlite_log, World};
use nessa_docs::application::LiveDocs;
use nessa_docs::domain::DocRefusal;
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs::stand_ins::MemoryDocLog;
use nessa_docs_core::edits::EditRefusal;
use std::sync::Arc;

async fn two_people_and_an_agent(mut world: World) {
    let mut ana = world.join("ana").await;
    let mut ben = world.join("ben").await;
    let from_ana = ana.writes("Plan", " for spring");
    let from_ben = ben.writes("Ship", " it");
    assert_eq!(world.agent("r1", &[("Ship", "Test and ship")]).await, Ok(2));
    world.send(&ben, &from_ben).await.unwrap();
    world.send(&ana, &from_ana).await.unwrap();
    let head = world.send(&ana, &from_ana).await.unwrap();
    assert_eq!(world.send(&ana, &from_ana).await, Ok(head));
    let text = all_agree(&world, &mut [&mut ana, &mut ben]).await;
    assert_eq!(text, "# Plan for spring\n\nTest and ship it\n");
    world.live = Arc::new(LiveDocs::new(world.ports.clone()));
    assert_eq!(world.text().await, text);
}

#[tokio::test]
async fn spec_livedoc_004_two_people_and_an_agent() {
    for merge in merges() {
        two_people_and_an_agent(World::new(merge, "# Plan\n\nShip\n")).await;
    }
    let (_dir, log) = sqlite_log();
    let world = World::on(
        Arc::new(YrsMerge),
        MemoryDocLog::default(),
        Arc::new(log),
        "# Plan\n\nShip\n",
    );
    two_people_and_an_agent(world).await;
}

#[tokio::test]
async fn spec_livedoc_004_typed_while_away() {
    for merge in merges() {
        let mut world = World::new(merge, "one two");
        let mut ana = world.join("ana").await;
        let mut ben = world.join("ben").await;
        world.restart().await;
        ana.writes("one", " and");
        ana.writes("and", " a half");
        ben.writes("two", " three");
        world.rejoin(&mut ben).await;
        world.rejoin(&mut ana).await;
        let text = all_agree(&world, &mut [&mut ana, &mut ben]).await;
        assert_eq!(text, "one and a half two three");
    }
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}

fn place(dice: &mut Dice, text: &str) -> usize {
    let mut at = dice.roll(text.len() + 1);
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

#[tokio::test]
async fn spec_livedoc_004_random_edits() {
    let words = ["a", "bé", "😀", "नमस्ते", "\n", "**x**"];
    for seed in 1..=12_u64 {
        for merge in merges() {
            let mut dice = Dice(seed * 0x9E37_79B9);
            let world = World::new(merge, "start 😀 end");
            let mut windows = [world.join("ana").await, world.join("ben").await];
            let mut waiting: [Vec<Vec<u8>>; 2] = [Vec::new(), Vec::new()];
            for step in 0..60 {
                let who = dice.roll(2);
                let window = &mut windows[who];
                match dice.roll(6) {
                    0 | 1 => {
                        let text = window.text();
                        let (a, b) = (place(&mut dice, &text), place(&mut dice, &text));
                        let delete = if dice.roll(3) == 0 {
                            a.abs_diff(b).min(5)
                        } else {
                            0
                        };
                        let at = a.min(b);
                        let end = (at..=at + delete).rev();
                        let end = end.into_iter().find(|end| text.is_char_boundary(*end));
                        let word = words[dice.roll(words.len())];
                        let change = window.splice(at, end.unwrap() - at, word);
                        waiting[who].extend(change);
                    }
                    2 | 3 => {
                        for change in std::mem::take(&mut waiting[who]) {
                            world.send(window, &change).await.unwrap();
                        }
                    }
                    4 => {
                        assert_eq!(window.catch_up().await, None);
                    }
                    _ => {
                        let text = world.text().await;
                        let found = text
                            .char_indices()
                            .find(|(_, one)| text.matches(*one).count() == 1 && dice.roll(2) == 0);
                        if let Some((_, one)) = found {
                            let old = one.to_string();
                            let new = words[dice.roll(words.len())];
                            let request = format!("r{step}");
                            let _capped_later = world.agent(&request, &[(&old, new)]).await;
                        }
                    }
                }
            }
            for (window, changes) in windows.iter().zip(waiting) {
                for change in changes {
                    world.send(window, &change).await.unwrap();
                }
            }
            let [ana, ben] = &mut windows;
            let text = all_agree(&world, &mut [ana, ben]).await;
            let again = LiveDocs::new(world.ports.clone());
            assert_eq!(again.text(&world.doc).await.unwrap(), text, "seed {seed}");
        }
    }
}

#[tokio::test]
async fn spec_livedoc_005_beside_a_person() {
    for merge in merges() {
        let world = World::new(merge, "The cat sat.");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "The", " old").await;
        let unsent = ana.writes("sat", " down");
        let edits = [("cat", "dog"), ("dog sat", "dog lay")];
        assert_eq!(world.agent("r1", &edits).await, Ok(3));
        world.send(&ana, &unsent).await.unwrap();
        let text = all_agree(&world, &mut [&mut ana]).await;
        assert_eq!(text, "The old dog lay down.");
    }
}

async fn changes_nothing(edits: &[(&str, &str)], refusal: EditRefusal) {
    for merge in merges() {
        let world = World::new(merge, "one two two");
        let mut ana = world.join("ana").await;
        assert_eq!(
            world.agent("r1", edits).await,
            Err(DocRefusal::Edit(refusal))
        );
        assert_eq!(world.text().await, "one two two");
        assert_eq!(ana.event().await, None);
        assert_eq!(world.versions.texts(&world.doc).len(), 1);
    }
}

#[tokio::test]
async fn spec_livedoc_005_missing_changes_nothing() {
    let edits = [("one", "1"), ("three", "3")];
    changes_nothing(&edits, EditRefusal::NotFound { edit: 1 }).await;
}

#[tokio::test]
async fn spec_livedoc_005_repeated_changes_nothing() {
    let edits = [("one", "1"), ("two", "2")];
    changes_nothing(&edits, EditRefusal::Ambiguous { edit: 1 }).await;
}

#[tokio::test]
async fn spec_livedoc_005_emoji_and_other_scripts() {
    for merge in merges() {
        let world = World::new(merge, "👩‍👩‍👧 नमस्ते 世界 😀 end");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "😀", "🎉").await;
        let edits = [("世界", "world 🌍"), ("end", "fin")];
        world
            .live
            .edit(&world.doc, &edit("r1", &edits))
            .await
            .unwrap();
        world.types(&mut ana, "🎉", "é").await;
        let text = all_agree(&world, &mut [&mut ana]).await;
        assert_eq!(text, "👩‍👩‍👧 नमस्ते world 🌍 😀🎉é fin");
    }
}

#[tokio::test]
async fn spec_livedoc_006_same_word_bold_and_link() {
    for merge in merges() {
        let world = World::new(merge, "read this now");
        let mut ana = world.join("ana").await;
        let mut ben = world.join("ben").await;
        let bold = [ana.splice(5, 0, "**"), ana.splice(11, 0, "**")];
        let link = [ben.splice(5, 0, "["), ben.splice(10, 0, "](nessa.page)")];
        for change in bold.into_iter().flatten() {
            world.send(&ana, &change).await.unwrap();
        }
        for change in link.into_iter().flatten() {
            world.send(&ben, &change).await.unwrap();
        }
        let text = all_agree(&world, &mut [&mut ana, &mut ben]).await;
        assert_eq!(text.matches("this").count(), 1);
        assert_eq!(text.matches('*').count(), 4);
        for typed in ["read ", "[", "](nessa.page)", " now"] {
            assert!(text.contains(typed), "{typed} is not in {text}");
        }
    }
}
