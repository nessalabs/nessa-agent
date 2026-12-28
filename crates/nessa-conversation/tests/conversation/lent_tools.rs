use super::*;

#[test]
fn spec_lent_007_the_line_names_the_command_and_the_tools() {
    let names = ["phones/tap".to_owned(), "phones/home".to_owned()];
    let line = told_lent_tools("/opt/nessa", &names).unwrap();
    assert!(line.contains("phones/tap, phones/home."), "{line}");
    assert!(line.contains("`/opt/nessa tool NAME JSON`"), "{line}");
    assert_eq!(told_lent_tools("/opt/nessa", &[]), None);
}

#[test]
fn spec_lent_007_a_path_a_shell_would_split_is_quoted() {
    let names = ["phones/tap".to_owned()];
    let line = told_lent_tools("/Apps/It's Nessa", &names).unwrap();
    assert!(line.contains(r"`'/Apps/It'\''s Nessa' tool`"), "{line}");
}

#[test]
fn spec_lent_007_a_long_list_says_how_many_it_left_out() {
    let names: Vec<_> = (0..40).map(|n| format!("phones/tool-{n}")).collect();
    let line = told_lent_tools("/opt/nessa", &names).unwrap();
    assert!(line.contains("phones/tool-31 and 8 more."), "{line}");
}
