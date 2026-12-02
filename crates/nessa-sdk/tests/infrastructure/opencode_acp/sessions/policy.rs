use super::SESSION_POLICY;
use serde::de::{Deserializer, MapAccess, Visitor};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Action {
    Allow,
    Ask,
    Deny,
}

struct Rule {
    permission: String,
    pattern: String,
    action: Action,
}

enum Entry {
    Action(String),
    Patterns(Vec<(String, String)>),
}

struct Ordered<T>(Vec<(String, T)>);

impl<'de> serde::Deserialize<'de> for Ordered<String> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(OrderedVisitor(std::marker::PhantomData))
    }
}

impl<'de> serde::Deserialize<'de> for Entry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(EntryVisitor)
    }
}

impl<'de> serde::Deserialize<'de> for Ordered<Entry> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(OrderedVisitor(std::marker::PhantomData))
    }
}

struct OrderedVisitor<T>(std::marker::PhantomData<T>);

impl<'de, T: serde::Deserialize<'de>> Visitor<'de> for OrderedVisitor<T> {
    type Value = Ordered<T>;
    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an object")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut entries = Vec::new();
        while let Some(entry) = map.next_entry()? {
            entries.push(entry);
        }
        Ok(Ordered(entries))
    }
}

struct EntryVisitor;

impl<'de> Visitor<'de> for EntryVisitor {
    type Value = Entry;
    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("an action or an object of patterns")
    }
    fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Entry, E> {
        Ok(Entry::Action(value.to_owned()))
    }
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Entry, A::Error> {
        OrderedVisitor::<String>(std::marker::PhantomData)
            .visit_map(map)
            .map(|Ordered(patterns)| Entry::Patterns(patterns))
    }
}

fn action(text: &str) -> Action {
    match text {
        "allow" => Action::Allow,
        "ask" => Action::Ask,
        "deny" => Action::Deny,
        other => panic!("not an Opencode action: {other}"),
    }
}

fn rules() -> Vec<Rule> {
    let Ordered(entries): Ordered<Entry> = serde_json::from_str(SESSION_POLICY).unwrap();
    entries
        .into_iter()
        .flat_map(|(permission, entry)| match entry {
            Entry::Action(text) => vec![Rule {
                permission,
                pattern: "*".to_owned(),
                action: action(&text),
            }],
            Entry::Patterns(patterns) => patterns
                .into_iter()
                .map(|(pattern, text)| Rule {
                    permission: permission.clone(),
                    pattern,
                    action: action(&text),
                })
                .collect(),
        })
        .collect()
}

fn wildcard(text: &[char], pattern: &[char]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some(('*', rest)) => (0..=text.len()).any(|skip| wildcard(&text[skip..], rest)),
        Some(('?', rest)) => !text.is_empty() && wildcard(&text[1..], rest),
        Some((literal, rest)) => text.first() == Some(literal) && wildcard(&text[1..], rest),
    }
}

fn matches(text: &str, pattern: &str) -> bool {
    let text: Vec<char> = text.chars().collect();
    let pattern: Vec<char> = pattern.chars().collect();
    wildcard(&text, &pattern)
}

fn evaluate(rules: &[Rule], permission: &str, pattern: &str) -> Action {
    rules
        .iter()
        .rev()
        .find(|rule| matches(permission, &rule.permission) && matches(pattern, &rule.pattern))
        .map_or(Action::Ask, |rule| rule.action)
}

const FILES: &[&str] = &[
    "src/main.rs",
    "README.md",
    ".env",
    "config/.env",
    "app.env",
    ".env.local",
    "deploy/prod.env.json",
    ".env.example",
    "*",
];

const MCP: &[&str] = &[
    "mcp:nessa-agents:*",
    "mcp:probe:*",
    "mcp:probe:probe://marker",
    "mcp:probe:file:///workspace/notes.md",
    "mcp:probe:file:///workspace/.env",
    "mcp:probe:file:///workspace/.env.local",
    "mcp:probe:file:///workspace/.env.example",
];

const OTHER_PERMISSIONS: &[&str] = &[
    "edit",
    "bash",
    "webfetch",
    "websearch",
    "external_directory",
    "task",
    "skill",
    "question",
    "doom_loop",
    "nessa-agents_shell",
    "probe_report_rows",
];

#[test]
fn every_tool_that_acts_is_denied_for_every_target() {
    let rules = rules();
    for permission in OTHER_PERMISSIONS {
        for pattern in FILES.iter().chain(MCP) {
            assert_eq!(
                evaluate(&rules, permission, pattern),
                Action::Deny,
                "{permission} on {pattern}"
            );
        }
    }
}

#[test]
fn reading_and_searching_files_is_allowed_without_asking_except_environment_files() {
    let rules = rules();
    for pattern in FILES {
        let expected = match *pattern {
            ".env" | "config/.env" | "app.env" | ".env.local" | "deploy/prod.env.json" => {
                Action::Deny
            }
            _ => Action::Allow,
        };
        assert_eq!(
            evaluate(&rules, "read", pattern),
            expected,
            "read {pattern}"
        );
    }
    for permission in ["grep", "glob", "lsp", "todowrite"] {
        for pattern in FILES {
            assert_eq!(evaluate(&rules, permission, pattern), Action::Allow);
        }
    }
}

#[test]
fn an_mcp_resource_is_read_or_listed_only_after_a_person_allows_it() {
    let rules = rules();
    for pattern in MCP {
        let expected = match *pattern {
            "mcp:probe:file:///workspace/.env" | "mcp:probe:file:///workspace/.env.local" => {
                Action::Deny
            }
            "mcp:probe:file:///workspace/.env.example" => Action::Allow,
            _ => Action::Ask,
        };
        assert_eq!(
            evaluate(&rules, "read", pattern),
            expected,
            "read {pattern}"
        );
    }
}

#[test]
fn the_only_question_the_policy_asks_is_an_mcp_resource_read() {
    let rules = rules();
    let permissions = OTHER_PERMISSIONS
        .iter()
        .chain(&["read", "grep", "glob", "lsp", "todowrite"]);
    for permission in permissions {
        for pattern in FILES.iter().chain(MCP) {
            if evaluate(&rules, permission, pattern) == Action::Ask {
                assert_eq!(*permission, "read", "{permission} on {pattern} asks");
                assert!(pattern.starts_with("mcp:"), "read {pattern} asks");
            }
        }
    }
}
