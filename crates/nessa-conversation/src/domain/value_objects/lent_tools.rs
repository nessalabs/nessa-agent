pub const NOTHING_LENT: &str =
    "The tools that were lent to this chat are gone. `nessa tool` has none to use now.";

pub const MAX_LENT_TOOLS_TOLD: usize = 32;

pub fn told_lent_tools(command: &str, names: &[String]) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    let shown = &names[..names.len().min(MAX_LENT_TOOLS_TOLD)];
    let more = match names.len() - shown.len() {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    let command = in_a_shell(command);
    Some(format!(
        "What stands beside this chat lends you tools: {}{more}. Use them with your shell tool, in this chat and not in a background task. `{command} tool` lists them, `{command} tool NAME` shows what one takes, and `{command} tool NAME JSON` uses it.",
        shown.join(", ")
    ))
}

fn in_a_shell(command: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-+".contains(c);
    if !command.is_empty() && command.chars().all(plain) {
        return command.to_owned();
    }
    format!("'{}'", command.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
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
}
