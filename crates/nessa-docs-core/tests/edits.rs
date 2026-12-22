use nessa_docs_core::edits::{locate, replacement, EditRefusal, TextEdit, MAX_EDITS};

fn edit(old: &str, new: &str) -> TextEdit {
    TextEdit {
        old: old.into(),
        new: new.into(),
    }
}

fn replayed(text: &str, edits: &[TextEdit]) -> String {
    let located = locate(text, edits).expect("found");
    let mut replayed = text.to_owned();
    for splice in &located.splices {
        splice.apply(&mut replayed);
    }
    assert_eq!(replayed, located.text);
    replayed
}

#[test]
fn spec_livedoc_005_edits_apply_in_order_to_the_text_as_it_stands() {
    assert_eq!(
        replayed("one two", &[edit("one", "two"), edit("two two", "three")]),
        "three"
    );
    assert_eq!(
        locate("one two", &[edit("one", "two"), edit("two", "x")]),
        Err(EditRefusal::Ambiguous { edit: 1 })
    );
}

#[test]
fn spec_livedoc_005_a_missing_or_repeated_text_is_named() {
    let refused = |text: &str, old: &str| locate(text, &[edit("a", "b"), edit(old, "x")]);
    assert_eq!(refused("a", "z"), Err(EditRefusal::NotFound { edit: 1 }));
    assert_eq!(refused("a", ""), Err(EditRefusal::NotFound { edit: 1 }));
    assert_eq!(
        refused("a ooo", "oo"),
        Err(EditRefusal::Ambiguous { edit: 1 })
    );
    assert_eq!(
        refused("a ééé", "éé"),
        Err(EditRefusal::Ambiguous { edit: 1 })
    );
}

#[test]
fn spec_livedoc_005_the_number_of_edits_is_bounded() {
    assert_eq!(locate("a", &[]), Err(EditRefusal::Empty));
    let many = vec![edit("a", "a"); MAX_EDITS];
    assert!(locate("a", &many).is_ok());
    assert_eq!(
        locate("a", &[many, vec![edit("a", "a")]].concat()),
        Err(EditRefusal::TooMany)
    );
}

#[test]
fn prop_a_replacement_changes_only_what_differs() {
    let texts = [
        "",
        "a",
        "aa",
        "aba",
        "abba",
        "one two",
        "one 😀 two",
        "one 😁 two",
        "é",
        "e",
    ];
    for old in texts {
        for new in texts {
            let mut text = old.to_owned();
            match replacement(old, new) {
                Some(splice) => {
                    assert!(splice.delete > 0 || !splice.insert.is_empty());
                    splice.apply(&mut text);
                }
                None => assert_eq!(old, new),
            }
            assert_eq!(text, new);
        }
    }
    let splice = replacement("one two three", "one 2 three").unwrap();
    assert_eq!(
        (splice.at, splice.delete, splice.insert.as_str()),
        (4, 3, "2")
    );
}
