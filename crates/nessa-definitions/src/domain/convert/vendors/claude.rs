use std::fmt::Write as _;

use nessa_agent_domain::mcp_skills::FrontmatterValue;

use super::super::super::agent::{description, skills};
use super::super::super::header::{name_word, quoted, Entry, Fields, Header};
use super::super::super::{Agent, Invalid, SkillRef, Why, AGENT_FILE};
use super::super::{asides, plain_name, runs_on, takes_model, Fate, Reported};
use super::{AgentFiles, Tool};

const FILE: &str = "Claude agent";
pub(super) const TOOL: Tool = Tool {
    name: "claude",
    file: FILE,
    read,
    write,
    is_its_model: is_claudes,
    agents: AgentFiles {
        ending: "md",
        in_subfolders: true,
    },
};
const READ: [&str; 5] = ["name", "description", "model", "effort", "skills"];

fn read(text: &str) -> Result<(Agent, Vec<Reported>), Invalid> {
    let header = Header::split(FILE, text)?;
    let named = |key: &str| header.entries.iter().find(|entry| entry.key == key);
    let mut aside = String::new();
    let mut report = Vec::new();

    let name = scalar(named("name"), "name")?;
    let name = name.ok_or_else(|| Invalid::field(FILE, "name", Why::Missing))?;
    let plain = plain_name(&name);
    let plain = plain.ok_or_else(|| Invalid::field(FILE, "name", Why::Unreadable))?;
    let same_name = plain.as_str() == name;
    if !same_name {
        let _ = writeln!(aside, "name: {}", quoted(&name));
    }
    let fate = |same| if same { Fate::Same } else { Fate::Changed };
    report.push(Reported::new("name", fate(same_name)));

    let fields = fields(&header.entries)?;
    let description = description(FILE, &fields)?;
    report.push(Reported::new("description", Fate::Same));

    let mut word = |key: &str, ours: fn(&str) -> bool| {
        let value = scalar(named(key), key)?;
        let Some(value) = value else {
            return Ok(None);
        };
        if ours(&value) {
            report.push(Reported::new(key, Fate::Same));
            Ok(Some(value))
        } else {
            let _ = writeln!(aside, "{key}: {}", quoted(&value));
            report.push(Reported::new(key, Fate::KeptAside));
            Ok(None)
        }
    };
    let model = word("model", is_claudes)?;
    let effort = word("effort", |effort| {
        effort.bytes().all(|byte| byte.is_ascii_lowercase())
    })?;

    let skills = match (named("skills"), skills(FILE, &fields)) {
        (None, _) => Vec::new(),
        (Some(_), Ok(skills)) if skills.iter().all(|skill| skill.version.is_none()) => {
            report.push(Reported::new("skills", Fate::Same));
            skills
        }
        (Some(entry), _) => {
            aside.push_str(&entry.raw);
            report.push(Reported::new("skills", Fate::KeptAside));
            Vec::new()
        }
    };

    for entry in &header.entries {
        if !READ.contains(&entry.key.as_str()) {
            aside.push_str(&entry.raw);
            report.push(Reported::new(&entry.key, Fate::KeptAside));
        }
    }
    report.push(Reported::new("instructions", Fate::Same));
    let agent = Agent {
        name: plain,
        description,
        agent: Some(TOOL.name.into()),
        model,
        effort,
        skills,
        aside: super::kept(TOOL.name, aside),
        instructions: header.body,
    };
    Ok((agent, report))
}

fn write(agent: &Agent) -> Result<(String, Vec<Reported>), Invalid> {
    let unreadable = || Invalid::field(AGENT_FILE, "x-claude", Why::Unreadable);
    let aside = agent.aside_for(TOOL.name);
    let kept = Header::split(FILE, &format!("---\n{aside}---\n")).map_err(|_| unreadable())?;
    let kept = kept.entries;
    let named = kept.iter().find(|entry| entry.key == "name");
    let named = scalar(named, "name")?;
    let still = |named: &String| plain_name(named).as_ref() == Some(&agent.name);
    let named = named.filter(still);

    let mut report = Vec::new();
    let mut out = String::from("---\n");
    let fate = match &named {
        Some(named) => {
            let _ = writeln!(out, "name: {}", quoted(named));
            Fate::Changed
        }
        None => {
            let _ = writeln!(out, "name: {}", name_word(agent.name.as_str()));
            Fate::Same
        }
    };
    report.push(Reported::new("name", fate));
    let _ = writeln!(out, "description: {}", quoted(&agent.description));
    report.push(Reported::new("description", Fate::Same));

    let ours = runs_on(agent, &TOOL);
    if agent.agent.is_some() {
        let fate = if ours { Fate::Same } else { Fate::Dropped };
        report.push(Reported::new("agent", fate));
    }
    let mut written = vec!["name", "description"];
    for (key, value) in [("model", &agent.model), ("effort", &agent.effort)] {
        match value {
            Some(value) if ours && (key != "model" || takes_model(agent, &TOOL)) => {
                let _ = writeln!(out, "{key}: {}", quoted(value));
                report.push(Reported::new(key, Fate::Same));
                written.push(key);
            }
            Some(_) => report.push(Reported::new(key, Fate::Dropped)),
            None => {}
        }
    }
    if !agent.skills.is_empty() {
        let names = agent.skills.iter().map(|skill| skill.name.as_str());
        let names: Vec<_> = names.collect();
        let _ = writeln!(out, "skills: {}", name_word(&names.join(", ")));
        let pinned = |skill: &SkillRef| skill.version.is_some();
        let fate = if agent.skills.iter().any(pinned) {
            Fate::Changed
        } else {
            Fate::Same
        };
        report.push(Reported::new("skills", fate));
        written.push("skills");
    }
    for entry in &kept {
        if !written.contains(&entry.key.as_str()) {
            out.push_str(&entry.raw);
        }
    }
    report.extend(asides(agent, &TOOL));
    out.push_str("---\n\n");
    out.push_str(&agent.instructions);
    report.push(Reported::new("instructions", Fate::Same));
    read(&out).map_err(|_| unreadable())?;
    Ok((out, report))
}

pub(super) fn is_claudes(model: &str) -> bool {
    model.starts_with("claude-")
}

fn fields(entries: &[Entry]) -> Result<Fields, Invalid> {
    let known = entries.iter().filter(|entry| {
        let key = entry.key.as_str();
        key == "description" || key == "skills"
    });
    let raw: String = known.map(|entry| entry.raw.as_str()).collect();
    super::super::super::header::read(FILE, &format!("---\nname: agent\n{raw}---\n"))
}

fn scalar(entry: Option<&Entry>, key: &str) -> Result<Option<String>, Invalid> {
    let Some(entry) = entry else {
        return Ok(None);
    };
    let text = format!(
        "---\nname: agent\ndescription: agent\nvalue:{}---\n",
        entry.raw.split_once(':').map_or("\n", |(_, value)| value)
    );
    let read = super::super::super::header::read(FILE, &text)?;
    match read.get("value") {
        None | Some(FrontmatterValue::Null) => Ok(None),
        Some(FrontmatterValue::String(value)) => Ok(Some(value.trim().to_owned())),
        Some(FrontmatterValue::Integer(value)) => Ok(Some(value.to_string())),
        Some(FrontmatterValue::Bool(value)) => Ok(Some(value.to_string())),
        Some(_) => Err(Invalid::field(FILE, key, Why::Unreadable)),
    }
}
