//! The host names a person's `~/.ssh/config` declares. Only the names are
//! read here; what each one resolves to is `ssh -G`'s answer, never ours.

/// One line of a config file that matters for listing hosts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigLine {
    /// The concrete names of a `Host` line (patterns and negations left out).
    Hosts(Vec<String>),
    /// An `Include` line's arguments, to be expanded by the reader.
    Include(Vec<String>),
}

fn words(line: &str) -> Option<(String, Vec<String>)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (keyword, rest) = match line.find(|c: char| c.is_whitespace() || c == '=') {
        Some(at) => (
            &line[..at],
            line[at..].trim_start_matches(|c: char| c.is_whitespace() || c == '='),
        ),
        None => (line, ""),
    };
    let mut values = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in rest.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    values.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        values.push(current);
    }
    Some((keyword.to_ascii_lowercase(), values))
}

/// The lines of one config file that list hosts or include others.
pub fn config_hosts(text: &str) -> Vec<ConfigLine> {
    text.lines()
        .filter_map(words)
        .filter_map(|(keyword, values)| match keyword.as_str() {
            "host" => Some(ConfigLine::Hosts(
                values
                    .into_iter()
                    .filter(|name| !name.starts_with('!') && !name.contains(['*', '?']))
                    .collect(),
            )),
            "include" => Some(ConfigLine::Include(values)),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concrete_host_names_and_includes_are_read() {
        let text = "\
# a comment
Host box lab.example.com *.internal !bad
  HostName 10.0.0.2
Host=other
host \"quoted name\"
Include ~/.ssh/config.d/* extra
Host *
Match host x
";
        assert_eq!(
            config_hosts(text),
            vec![
                ConfigLine::Hosts(vec!["box".into(), "lab.example.com".into()]),
                ConfigLine::Hosts(vec!["other".into()]),
                ConfigLine::Hosts(vec!["quoted name".into()]),
                ConfigLine::Include(vec!["~/.ssh/config.d/*".into(), "extra".into()]),
                ConfigLine::Hosts(vec![]),
            ]
        );
    }
}
