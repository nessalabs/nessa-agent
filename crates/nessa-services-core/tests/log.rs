use nessa_services_core::{last_lines, plain};

#[test]
fn spec_services_007_a_log_is_shown_without_colours_and_cursor_moves() {
    let printed = "\u{1b}[32m\u{1b}[1mVITE\u{1b}[22m ready\u{1b}[39m\r\n\u{1b}]0;title\u{7}  \tLocal\u{1b}(B: 5173\u{0}\n";
    assert_eq!(plain(printed), "VITE ready\n  \tLocal: 5173\n");
    assert_eq!(
        plain("\u{1b}]8;;http://a\u{1b}\\link\u{1b}]8;;\u{1b}\\"),
        "link"
    );
}

#[test]
fn a_line_that_is_written_over_shows_what_was_written_last() {
    assert_eq!(plain("one\n10%\r50%\r100%\ndone"), "one\n100%\ndone");
    assert_eq!(plain("50%\r100%\r"), "100%");
}

#[test]
fn a_sequence_that_never_ends_takes_no_more_than_its_line() {
    assert_eq!(plain("a\u{1b}]0;never\nnext"), "a\nnext");
    assert_eq!(plain("a\u{1b}["), "a");
    assert_eq!(plain("a\u{1b}"), "a");
}

#[test]
fn the_last_lines_that_fit_are_whole_ones() {
    assert_eq!(last_lines("one\ntwo\nthree\n", 100), "one\ntwo\nthree\n");
    assert_eq!(last_lines("one\ntwo\nthree\n", 9), "three\n");
    assert_eq!(last_lines("ééééé", 5), "éé");
    assert_eq!(last_lines("abcdef\n", 3), "ef\n");
}
