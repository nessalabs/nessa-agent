use nessa_definitions::domain::{
    body_at, brought, convert, described, part, saying, Agent, Converted, DefinitionId, Fate,
    Files, Format, Invalid, Kind, Look, Name, Piece, Place, Runs, Says, Skill, SkillRef, Source,
    Why, AGENT_FILE, MAX_FILES, MAX_FILE_BYTES, MAX_PLACE_BYTES, SKILL_FILE,
};

fn tool(name: &str) -> Format {
    Format::named(name).unwrap()
}

const REVIEWER: &str = r#"---
name: code-reviewer
description: "Reviews a change: finds bugs, not style"
tools: Read, Grep, Bash(git diff:*)
model: sonnet
effort: high
skills:
  - review-rules
hooks:
  PreToolUse:
    - matcher: "Bash"
      hooks:
        - type: command
          command: "./check.sh"
color: purple
---

You review changes.

- Say what breaks.
"#;

const EXPLORER: &str = r#"name = "pr_explorer"
description = "Reads the code a change touches"
model = "gpt-5.6-sol"
model_reasoning_effort = "medium"
nickname_candidates = ["Atlas", "Delta"]
developer_instructions = """
Stay in reading mode.
Say which files you "read".
"""

[features]
shell_tool = false
"#;

fn files(all: &[(&str, &str)]) -> Result<Files, Invalid> {
    Files::new(
        all.iter()
            .map(|(path, text)| ((*path).into(), (*text).into())),
    )
}

fn id(kind: Kind, name: &str) -> DefinitionId {
    DefinitionId {
        kind,
        name: Name::new(name).unwrap(),
    }
}

fn fate(converted: &Converted, field: &str) -> Option<Fate> {
    let mut told = converted.report.iter().filter(|told| told.field == field);
    let fate = told.next().map(|told| told.fate);
    assert!(told.next().is_none(), "{field} is told once");
    fate
}

#[test]
fn spec_defs_006_a_claude_agent_comes_back_with_everything_it_had() {
    let ours = convert(REVIEWER, tool("claude"), Format::Nessa).unwrap();
    let agent = Agent::read(&ours.text).unwrap();
    assert_eq!(agent.name.as_str(), "code-reviewer");
    assert_eq!(agent.agent.as_deref(), Some("claude"));
    assert_eq!(agent.model, None);
    assert_eq!(agent.effort.as_deref(), Some("high"));
    assert_eq!(agent.skills[0].written(), "review-rules");
    assert_eq!(fate(&ours, "model"), Some(Fate::KeptAside));
    assert_eq!(fate(&ours, "hooks"), Some(Fate::KeptAside));
    assert_eq!(fate(&ours, "skills"), Some(Fate::Same));

    let theirs = convert(&ours.text, Format::Nessa, tool("claude")).unwrap();
    for line in REVIEWER.lines().filter(|line| {
        ![
            "skills:",
            "  - review-rules",
            "effort: high",
            "model: sonnet",
        ]
        .contains(line)
    }) {
        assert!(theirs.text.lines().any(|kept| kept == line), "{line}");
    }
    for line in [
        "model: \"sonnet\"",
        "effort: \"high\"",
        "skills: review-rules",
    ] {
        assert!(theirs.text.lines().any(|kept| kept == line), "{line}");
    }
    let again = convert(&theirs.text, tool("claude"), Format::Nessa).unwrap();
    assert_eq!(again.text, ours.text);
}

#[test]
fn spec_defs_006_a_codex_agent_comes_back_with_everything_it_had() {
    let ours = convert(EXPLORER, tool("codex"), Format::Nessa).unwrap();
    let agent = Agent::read(&ours.text).unwrap();
    assert_eq!(agent.name.as_str(), "pr-explorer");
    assert_eq!(agent.agent.as_deref(), Some("codex"));
    assert_eq!(agent.effort.as_deref(), Some("medium"));
    assert_eq!(fate(&ours, "name"), Some(Fate::Changed));
    assert_eq!(fate(&ours, "features"), Some(Fate::KeptAside));

    let theirs = convert(&ours.text, Format::Nessa, tool("codex")).unwrap();
    let before: toml::Table = EXPLORER.parse().unwrap();
    let after: toml::Table = theirs.text.parse().unwrap();
    assert_eq!(after, before);
}

#[test]
fn spec_defs_007_what_the_other_tool_has_no_place_for_is_told_as_dropped() {
    let codex = convert(REVIEWER, tool("claude"), tool("codex")).unwrap();
    for field in ["tools", "model", "effort", "skills", "hooks", "color"] {
        assert_eq!(fate(&codex, field), Some(Fate::Dropped), "{field}");
    }
    assert_eq!(fate(&codex, "name"), Some(Fate::Same));
    assert_eq!(fate(&codex, "instructions"), Some(Fate::Same));
    assert!(!codex.text.contains("sonnet"));

    let claude = convert(EXPLORER, tool("codex"), tool("claude")).unwrap();
    for field in ["model", "effort", "nickname_candidates", "features"] {
        assert_eq!(fate(&claude, field), Some(Fate::Dropped), "{field}");
    }
    assert_eq!(fate(&claude, "name"), Some(Fate::Changed));

    let pinned = "---\nname: a\ndescription: b\nskills: [c@3, d]\n---\nGo.";
    let claude = convert(pinned, Format::Nessa, tool("claude")).unwrap();
    assert_eq!(fate(&claude, "skills"), Some(Fate::Changed));
    assert!(claude.text.contains("skills: c, d\n"));
}

#[test]
fn spec_defs_006_a_file_turned_into_its_own_format_loses_nothing() {
    let same = convert(REVIEWER, tool("claude"), tool("claude")).unwrap();
    assert!(same.report.iter().all(|told| told.fate == Fate::Same));
    let same = convert(EXPLORER, tool("codex"), tool("codex")).unwrap();
    assert!(same.report.iter().all(|told| told.fate == Fate::Same));
    assert_eq!(fate(&same, "features"), Some(Fate::Same));
    assert_eq!(same.text, EXPLORER);
    let ours = convert(REVIEWER, tool("claude"), Format::Nessa).unwrap();
    let same = convert(&ours.text, Format::Nessa, Format::Nessa).unwrap();
    assert_eq!(same.text, ours.text);
    assert_eq!(fate(&same, "x-claude"), Some(Fate::Same));
}

#[test]
fn spec_defs_006_a_model_chosen_in_nessa_wins_over_the_one_kept_aside() {
    let ours = convert(REVIEWER, tool("claude"), Format::Nessa).unwrap();
    let mut agent = Agent::read(&ours.text).unwrap();
    agent.model = Some("claude-opus-5-6".into());
    let theirs = convert(&agent.written(), Format::Nessa, tool("claude")).unwrap();
    let models = theirs
        .text
        .lines()
        .filter(|line| line.starts_with("model:"));
    assert_eq!(models.collect::<Vec<_>>(), ["model: \"claude-opus-5-6\""]);
}

#[test]
fn spec_defs_005_an_unusable_file_is_refused_by_its_field() {
    let cases: [(&str, Option<&str>, Why); 9] = [
        ("Go.", None, Why::Unreadable),
        ("---\nname: a\ndescription: b\n", None, Why::Unreadable),
        ("---\ndescription: b\n---\n", Some("name"), Why::Missing),
        ("---\nname: a\n---\n", Some("description"), Why::Missing),
        (
            "---\nname: A b\ndescription: b\n---\n",
            Some("name"),
            Why::Unreadable,
        ),
        (
            "---\nname: a\ndescription: b\ntools: Read\n---\n",
            Some("tools"),
            Why::Unknown,
        ),
        (
            "---\nname: a\ndescription: b\nskills: [c, c@2]\n---\n",
            Some("skills"),
            Why::Twice,
        ),
        (
            "---\nname: a\ndescription: b\nskills: [c@0]\n---\n",
            Some("skills"),
            Why::Unreadable,
        ),
        (
            "---\nname: a\nname: b\ndescription: b\n---\n",
            Some("name"),
            Why::Twice,
        ),
    ];
    for (text, field, why) in cases {
        let refused = Agent::read(text).unwrap_err();
        assert_eq!(
            (refused.field.as_deref(), refused.why),
            (field, why),
            "{text}"
        );
    }
    let skill = files(&[(SKILL_FILE, "---\nname: other\ndescription: b\n---\n")]).unwrap();
    let refused = described(&id(Kind::Skill, "review"), &skill).unwrap_err();
    assert_eq!(refused, Invalid::field(SKILL_FILE, "name", Why::OtherName));
    let none = files(&[("notes.md", "x")]).unwrap();
    let refused = described(&id(Kind::Skill, "review"), &none).unwrap_err();
    assert_eq!(refused, Invalid::file(SKILL_FILE, Why::Missing));
    let two = files(&[(AGENT_FILE, "x"), ("more.md", "x")]).unwrap();
    let refused = described(&id(Kind::Agent, "review"), &two).unwrap_err();
    assert_eq!(refused, Invalid::file("more.md", Why::Unknown));
}

#[test]
fn spec_defs_005_files_stay_inside_and_under_the_limits() {
    for path in [
        "", "/a", "../a", "a/../b", "a//b", "./a", "a\\b", "C:a", "a/", "a\nb",
    ] {
        let refused = files(&[(path, "x")]).unwrap_err();
        assert_eq!(refused.why, Why::Path, "{path:?}");
    }
    let many =
        |count: usize| Files::new((0..count).map(|number| (format!("{number}.md"), String::new())));
    assert!(many(MAX_FILES).is_ok());
    assert_eq!(many(MAX_FILES + 1).unwrap_err().why, Why::TooMany);
    let most = "x".repeat(MAX_FILE_BYTES);
    assert!(files(&[("a", &most)]).is_ok());
    let more = format!("{most}x");
    assert_eq!(files(&[("a", &more)]).unwrap_err().why, Why::TooLarge);
    let four = [("a", &*most), ("b", &most), ("c", &most), ("d", &most)];
    assert!(files(&four).is_ok());
    let refused = files(&[&four[..], &[("e", "x")]].concat()).unwrap_err();
    assert_eq!(refused.why, Why::TooLarge);
    let long = |number: usize| (format!("{number:0200}"), String::new());
    assert!(Files::new((0..81).map(long)).is_ok());
    assert_eq!(Files::new((0..82).map(long)).unwrap_err().why, Why::TooMany);
}

#[test]
fn spec_defs_005_the_digest_tells_apart_where_a_text_ends() {
    let one = files(&[("a", "bc"), ("d", "e")]).unwrap();
    let other = files(&[("a", "b"), ("cd", "e")]).unwrap();
    assert_ne!(one.digest(), other.digest());
    assert_eq!(
        one.digest(),
        files(&[("d", "e"), ("a", "bc")]).unwrap().digest()
    );
}

#[test]
fn spec_defs_006_kept_text_survives_blank_lines_and_tabs() {
    for aside in [
        "tools: Read\n\n",
        "tools: Read\n\nmodel: sonnet\n",
        "hooks: |\n  if x; then\n  \ty\n  fi\n",
    ] {
        let claude = format!("---\nname: a\ndescription: b\n{aside}---\nGo.");
        let ours = convert(&claude, tool("claude"), Format::Nessa).unwrap();
        assert!(Agent::read(&ours.text).is_ok(), "{aside:?}");
        let theirs = convert(&ours.text, Format::Nessa, tool("claude")).unwrap();
        let first = aside.lines().next().unwrap();
        assert!(theirs.text.contains(first), "{aside:?}");
        let again = convert(&theirs.text, tool("claude"), Format::Nessa).unwrap();
        assert_eq!(again.text, ours.text, "{aside:?}");
    }
}

#[test]
fn spec_defs_006_a_name_changed_in_nessa_wins_over_the_one_kept_aside() {
    let claude = "---\nname: Code Reviewer\ndescription: \"caf\\u00e9\"\n---\nGo.";
    let ours = convert(claude, tool("claude"), Format::Nessa).unwrap();
    assert_eq!(Agent::read(&ours.text).unwrap().description, "café");
    for (ours, format) in [
        (ours.text, tool("claude")),
        (
            convert(EXPLORER, tool("codex"), Format::Nessa)
                .unwrap()
                .text,
            tool("codex"),
        ),
    ] {
        let kept = convert(&ours, Format::Nessa, format).unwrap();
        assert_eq!(fate(&kept, "name"), Some(Fate::Changed));
        let mut agent = Agent::read(&ours).unwrap();
        agent.name = Name::new("security").unwrap();
        let renamed = convert(&agent.written(), Format::Nessa, format).unwrap();
        assert_eq!(fate(&renamed, "name"), Some(Fate::Same));
        assert!(renamed.text.contains("security"));
        assert!(!renamed.text.contains("Reviewer") && !renamed.text.contains("explorer"));
    }
}

#[test]
fn spec_defs_007_a_model_goes_only_to_the_tool_that_runs_it() {
    let with = |model: &str| format!("---\nname: a\ndescription: b\nmodel: {model}\n---\n");
    for (model, format, told) in [
        ("claude-sonnet-5-6", tool("claude"), Fate::Same),
        ("claude-sonnet-5-6", tool("codex"), Fate::Dropped),
        ("gpt-5.6-sol", tool("claude"), Fate::Dropped),
        ("gpt-5.6-sol", tool("codex"), Fate::Same),
    ] {
        let turned = convert(&with(model), Format::Nessa, format).unwrap();
        assert_eq!(fate(&turned, "model"), Some(told), "{model}");
        assert_eq!(turned.text.contains(model), told == Fate::Same, "{model}");
    }
}

#[test]
fn spec_defs_006_a_name_that_reads_as_something_else_is_still_a_name() {
    for name in ["123", "true", "2026-01-01"] {
        let ours = format!("---\nname: \"{name}\"\ndescription: b\nskills: [\"{name}\"]\n---\n");
        let agent = Agent::read(&ours).unwrap();
        assert_eq!(Agent::read(&agent.written()).unwrap(), agent);
        for format in [tool("claude"), tool("codex")] {
            let theirs = convert(&ours, Format::Nessa, format).unwrap();
            let back = convert(&theirs.text, format, Format::Nessa).unwrap();
            assert_eq!(Agent::read(&back.text).unwrap().name.as_str(), name);
        }
    }
}

#[test]
fn spec_defs_018_the_parts_of_a_file_make_the_whole_file() {
    let text = "語\"\n\u{1}é".repeat(700);
    for most in [16, 40, 1_000, 100_000] {
        let (mut read, mut from) = (String::new(), 0);
        loop {
            let one = part(&text, from, most).unwrap();
            assert!(serde_json::to_string(&one.text).unwrap().len() <= most);
            read.push_str(&one.text);
            match one.next {
                Some(next) => {
                    assert!(next > from);
                    from = next;
                }
                None => break,
            }
        }
        assert_eq!(read, text);
    }
    assert_eq!(part(&text, 1, 100), None);
    assert_eq!(part(&text, text.len() + 1, 100), None);
    let plain = "x".repeat(300);
    assert_eq!(part(&plain, 0, 202).unwrap().next, Some(200));
    let end = part(&text, text.len(), 100).unwrap();
    assert_eq!((end.text.as_str(), end.next), ("", None));
}

fn piece(path: &str, text: Option<&str>, start: usize, end: usize) -> Piece {
    Piece {
        path: path.into(),
        text: text.map(str::to_owned),
        start,
        end,
    }
}

#[test]
fn spec_defs_018_a_change_keeps_the_rest_of_a_long_file() {
    let base = files(&[("a", "one two three"), ("b", "語x"), ("c", "gone")]).unwrap();
    let pieces = vec![
        piece("a", Some("2"), 4, 6),
        piece("b", None, 0, 0),
        piece("d", Some("new"), 0, 0),
    ];
    let joined = Files::joined(Some(&base), pieces).unwrap();
    let whole = files(&[("a", "one 2 three"), ("b", "語x"), ("d", "new")]).unwrap();
    assert_eq!(joined, whole);
    for wrong in [
        piece("d", None, 0, 0),
        piece("d", Some("x"), 1, 0),
        piece("a", Some("x"), 8, 6),
        piece("a", Some("x"), 0, 14),
        piece("b", Some("x"), 1, 0),
        piece("b", Some("x"), 0, 2),
    ] {
        let refused = Files::joined(Some(&base), vec![wrong.clone()]);
        assert_eq!(refused.unwrap_err().why, Why::Missing, "{wrong:?}");
    }
    let header = "---\nname: a\ndescription: b\n---";
    let base = files(&[(SKILL_FILE, header)]).unwrap();
    let begun = piece(SKILL_FILE, Some("Go."), body_at(header), 0);
    let joined = Files::joined(Some(&base), vec![begun]).unwrap();
    let whole = format!("{header}\nGo.");
    assert_eq!(joined.get(SKILL_FILE), Some(whole.as_str()));
    let refused = Files::joined(None, vec![piece("a", None, 0, 0)]);
    assert_eq!(refused.unwrap_err().why, Why::Missing);
}

#[test]
fn spec_defs_019_a_text_without_a_header_gets_one() {
    for name in ["404", "true", "on", "release-notes"] {
        let says = Says {
            description: Some("Finds: \"bugs\"".into()),
            runs: None,
        };
        let plain = files(&[(AGENT_FILE, "--- a line\nGo.\n")]).unwrap();
        let after = saying(Kind::Agent, name, plain, says).unwrap();
        let agent = Agent::of(&after).unwrap();
        assert_eq!(agent.description, "Finds: \"bugs\"");
        assert!(described(&id(Kind::Agent, name), &after).is_ok(), "{name}");
        let text = after.get(AGENT_FILE).unwrap();
        assert_eq!(&text[body_at(text)..], "--- a line\nGo.\n");
    }
}

#[test]
fn spec_defs_019_a_header_field_changes_and_the_rest_stays() {
    let text = "---\r\nname: review\r\nlicense: MIT\r\ndescription: >\r\n  Reads\r\n  it\r\n---\r\n\r\nKeep\r\nthis.\r\n";
    let says = |description: &str| Says {
        description: Some(description.into()),
        runs: None,
    };
    let skill = files(&[(SKILL_FILE, text), ("more.md", "x")]).unwrap();
    let after = saying(
        Kind::Skill,
        "review",
        skill.clone(),
        says("A \"new\" one: yes"),
    )
    .unwrap();
    let read = Skill::of(&after).unwrap();
    assert_eq!(read.description, "A \"new\" one: yes");
    let main = after.get(SKILL_FILE).unwrap();
    assert_eq!(
        main,
        "---\r\nname: review\r\nlicense: MIT\r\ndescription: \"A \\\"new\\\" one: yes\"\r\n---\r\n\r\nKeep\r\nthis.\r\n"
    );
    assert_eq!(after.get("more.md"), Some("x"));
    let runs = Says {
        description: None,
        runs: Some(Runs::default()),
    };
    assert!(saying(Kind::Skill, "review", skill, runs).is_err());

    let text =
        "---\nname: lead\ndescription: Old\nmodel: a\nx-claude: |\n  tools: Read\n---\n\nGo.\n";
    let agent = files(&[(AGENT_FILE, text)]).unwrap();
    let runs = Runs {
        agent: Some("codex".into()),
        model: None,
        effort: Some("high".into()),
        skills: vec![SkillRef::read("review@2").unwrap()],
    };
    let changed = Says {
        description: Some("New".into()),
        runs: Some(runs.clone()),
    };
    let after = Agent::of(&saying(Kind::Agent, "lead", agent.clone(), changed).unwrap()).unwrap();
    assert_eq!(
        (after.description.as_str(), after.instructions.as_str()),
        ("New", "Go.\n")
    );
    assert_eq!(after.aside["claude"], "tools: Read\n");
    assert_eq!(after.runs(), runs);
    let same = saying(Kind::Agent, "lead", agent.clone(), Says::default()).unwrap();
    assert_eq!(same, agent);
}

#[test]
fn spec_defs_019_comments_stay_and_a_value_said_again_changes_nothing() {
    let text = "---\n# owned by x\nname: lead\ndescription: Old\n# keep me\nmodel: a # why\nskills:\n- b\n\neffort: high\n...\n\nGo.\r\n---\nname: no\n";
    let agent = files(&[(AGENT_FILE, text)]).unwrap();
    let main = |says: Says| {
        let after = saying(Kind::Agent, "lead", agent.clone(), says).unwrap();
        after.get(AGENT_FILE).unwrap().to_owned()
    };
    let read = Agent::of(&agent).unwrap();
    let again = Says {
        description: Some("Old".into()),
        runs: Some(read.runs()),
    };
    assert_eq!(main(again), text);
    let without = Says {
        description: Some("New".into()),
        runs: Some(Runs {
            agent: Some("codex".into()),
            ..Runs::default()
        }),
    };
    assert_eq!(
        main(without),
        "---\n# owned by x\nname: lead\ndescription: \"New\"\n# keep me\n\nagent: \"codex\"\n...\n\nGo.\r\n---\nname: no\n"
    );
}

#[test]
fn spec_defs_018_the_text_below_the_header_is_found() {
    for (text, body) in [
        ("---\nname: a\n---\n\nGo.", "Go."),
        ("\u{feff}---\r\nname: a\r\n---\r\n\r\nGo.", "Go."),
        ("---\nname: a\n---", ""),
        ("---\nname: a\n...\nGo.\n---\n", "Go.\n---\n"),
        ("Go.\n---\n", "Go.\n---\n"),
        ("---\nname: a\n", "---\nname: a\n"),
    ] {
        assert_eq!(&text[body_at(text)..], body, "{text:?}");
    }
}

fn place(source: Source, kind: Kind, path: &str) -> Place {
    Place {
        source,
        kind,
        path: path.into(),
    }
}

#[test]
fn spec_defs_021_what_is_found_becomes_what_nessa_keeps() {
    let claude =
        "---\nname: Code Reviewer\ndescription: Reads\nmodel: opus\nskills: review\n---\nGo.\n";
    let file = files(&[(AGENT_FILE, claude)]).unwrap();
    let found = brought(
        &place(Source::named("claude").unwrap(), Kind::Agent, "team/r.md"),
        file,
    )
    .unwrap();
    assert_eq!(found.id, id(Kind::Agent, "code-reviewer"));
    assert_eq!(found.skills, [SkillRef::read("review").unwrap()]);
    let fate = |field: &str| {
        let mut told = found.report.iter();
        told.find(|told| told.field == field).map(|told| told.fate)
    };
    assert_eq!(fate("name"), Some(Fate::Changed));
    assert_eq!(fate("model"), Some(Fate::KeptAside));
    let codex = "name = 'lead'\ndescription = 'Leads'\ndeveloper_instructions = 'Go.'\n";
    let file = files(&[(AGENT_FILE, codex)]).unwrap();
    let found = brought(
        &place(Source::named("codex").unwrap(), Kind::Agent, "lead.toml"),
        file.clone(),
    );
    assert_eq!(found.unwrap().id, id(Kind::Agent, "lead"));
    let refused = brought(&place(Source::SHARED, Kind::Agent, "lead.toml"), file);
    assert_eq!(refused.unwrap_err().why, Why::Unknown);

    for header in ["", "name: My Skill\n"] {
        let text = format!("---\n{header}description: d\n---\nGo.\n");
        let file = files(&[(SKILL_FILE, &text), ("more.md", "x")]).unwrap();
        let found = brought(&place(Source::SHARED, Kind::Skill, "Write_Well"), file).unwrap();
        assert_eq!(found.id, id(Kind::Skill, "write-well"));
        assert_eq!(found.files.len(), 2);
        assert_eq!(found.report.len(), 1);
    }
    let file = files(&[(SKILL_FILE, "---\ndescription: d\n---\n")]).unwrap();
    let refused = brought(
        &place(Source::named("claude").unwrap(), Kind::Skill, "語"),
        file,
    )
    .unwrap_err();
    assert_eq!(refused.field.as_deref(), Some("name"));
}

#[test]
fn spec_defs_021_the_id_of_a_found_one_reads_back() {
    let one = place(Source::named("codex").unwrap(), Kind::Skill, "a/b c");
    assert_eq!(Place::read(&one.written()), Some(one));
    for wrong in [
        "",
        "claude",
        "claude/agent",
        "claude/agent/",
        "kiro/skill/a",
        "claude/x/a",
    ] {
        assert_eq!(Place::read(wrong), None, "{wrong}");
    }
    let long = format!("claude/skill/{}", "x".repeat(MAX_PLACE_BYTES));
    assert_eq!(Place::read(&long), None);
}

#[test]
fn spec_defs_020_a_look_is_two_plain_words() {
    let look = Look::new("coral", "cat").unwrap();
    assert_eq!(Look::read(&look.written()), Some(look));
    for (color, picture) in [
        ("", "cat"),
        ("coral", ""),
        ("Coral", "cat"),
        ("co ral", "cat"),
    ] {
        assert_eq!(Look::new(color, picture), None);
    }
    assert_eq!(Look::new(&"a".repeat(33), "cat"), None);
}
