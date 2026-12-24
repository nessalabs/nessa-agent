use super::*;

#[test]
fn spec_plugin_009_an_app_learns_nothing_of_issues_outside_what_it_is_shown() {
    let board = IssueCursor {
        incarnation: "i1".into(),
        change_seq: 90,
    };
    assert_eq!(listed_head(&board, false, [3, 7].into_iter()), board);
    let shown = listed_head(&board, true, [3, 7].into_iter());
    assert_eq!((shown.incarnation.as_str(), shown.change_seq), ("i1", 7));
    assert_eq!(listed_head(&board, true, std::iter::empty()).change_seq, 0);
}
