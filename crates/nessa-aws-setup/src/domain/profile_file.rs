pub fn with_section(text: &str, header: &str, fields: &[(&str, &str)]) -> String {
    let title = format!("[{header}]");
    let is_header = |line: &str| line.trim_start().starts_with('[');
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    let unfinished = lines.pop().filter(|last| !last.is_empty());
    let ending = match lines.first() {
        Some(first) if first.ends_with('\r') => "\r",
        _ => "",
    };
    lines.extend(unfinished.map(|last| format!("{last}{ending}")));
    let titled = |line: &str| {
        line.trim_start()
            .strip_prefix('[')
            .and_then(|rest| rest.split_once(']'))
            .is_some_and(|(name, _)| name.split_whitespace().eq(header.split_whitespace()))
    };
    let found = lines.iter().position(|line| titled(line));
    let start = found.unwrap_or_else(|| {
        if lines.last().is_some_and(|line| !line.trim().is_empty()) {
            lines.push(ending.to_owned());
        }
        lines.push(format!("{title}{ending}"));
        lines.len() - 1
    });
    for (name, value) in fields.iter().rev() {
        let end = lines[start + 1..]
            .iter()
            .position(|line| is_header(line))
            .map_or(lines.len(), |at| start + 1 + at);
        let written = format!("{name} = {value}{ending}");
        let held = lines[start + 1..end].iter().position(|line| {
            !line.starts_with(char::is_whitespace)
                && line
                    .split_once('=')
                    .is_some_and(|(held, _)| held.trim() == *name)
        });
        match held {
            Some(at) => lines[start + 1 + at] = written,
            None => lines.insert(start + 1, written),
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

pub fn free_name(wanted: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(wanted) {
        return wanted.to_owned();
    }
    (2u32..)
        .map(|count| format!("{wanted}-{count}"))
        .find(|name| !taken(name))
        .unwrap_or_else(|| wanted.to_owned())
}

pub fn plain_name(text: &str) -> String {
    let words: Vec<String> = text
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    let name: String = words.join("-").chars().take(60).collect();
    if name.is_empty() {
        "aws".to_owned()
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::is_profile_name;

    const FILE: &str = "\
# mine
[default]
region = us-east-1
s3 =
  region = nested

[profile  team]
region=eu-west-1 
output = json
";

    #[test]
    fn spec_awssign_003_a_new_profile_goes_to_the_end_and_the_rest_stays_as_it_was() {
        let written = with_section(
            FILE,
            "profile nessa",
            &[("login_session", "arn"), ("region", "us-west-2")],
        );
        assert_eq!(
            written,
            format!("{FILE}\n[profile nessa]\nlogin_session = arn\nregion = us-west-2\n")
        );
        assert_eq!(
            with_section("", "default", &[("region", "us-west-2")]),
            "[default]\nregion = us-west-2\n"
        );
    }

    #[test]
    fn spec_awssign_003_a_profile_that_is_there_changes_only_the_named_fields() {
        let written = with_section(
            FILE,
            "profile team",
            &[("login_session", "arn"), ("region", "us-west-2")],
        );
        assert_eq!(
            written,
            FILE.replace(
                "region=eu-west-1 \n",
                "login_session = arn\nregion = us-west-2\n"
            )
        );
        let windows = FILE.replace('\n', "\r\n");
        assert_eq!(
            with_section(&windows, "profile new", &[("region", "us-west-2")]),
            format!("{windows}\r\n[profile new]\r\nregion = us-west-2\r\n")
        );
        assert_eq!(
            with_section(
                windows.trim_end(),
                "profile new",
                &[("region", "us-west-2")]
            ),
            with_section(
                &format!("{}\r\n", windows.trim_end()),
                "profile new",
                &[("region", "us-west-2")]
            )
        );
        let nested = with_section(FILE, "default", &[("region", "us-west-2")]);
        assert_eq!(nested, FILE.replace("us-east-1", "us-west-2"));
        assert_eq!(
            with_section(&nested, "default", &[("region", "us-west-2")]),
            nested
        );
    }

    #[test]
    fn a_made_name_is_free_and_can_be_a_profile() {
        let taken = ["aws", "aws-2"];
        assert_eq!(free_name("aws", |name| taken.contains(&name)), "aws-3");
        assert_eq!(free_name("ada", |name| taken.contains(&name)), "ada");
        for (text, name) in [
            ("Ada Lovelace (prod)", "Ada-Lovelace-prod"),
            ("]\n[x", "x"),
            ("日本", "aws"),
        ] {
            assert_eq!(plain_name(text), name);
            assert!(is_profile_name(&plain_name(text)));
        }
    }
}
