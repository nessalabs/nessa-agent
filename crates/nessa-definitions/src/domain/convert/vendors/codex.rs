use toml::{Table, Value};

use super::super::super::skill::described;
use super::super::super::{Agent, Invalid, Why, AGENT_FILE, MAX_AGENT_DESCRIPTION_CHARACTERS};
use super::super::{asides, plain_name, runs_on, takes_model, Fate, Reported};
use super::{AgentFiles, Tool};

const FILE: &str = "Codex agent";
pub(super) const TOOL: Tool = Tool {
    name: "codex",
    file: FILE,
    read,
    write,
    is_its_model: |model| !(super::claude::TOOL.is_its_model)(model),
    agents: AgentFiles {
        ending: "toml",
        in_subfolders: false,
    },
};
const INSTRUCTIONS: &str = "developer_instructions";
const EFFORT: &str = "model_reasoning_effort";

fn read(text: &str) -> Result<(Agent, Vec<Reported>), Invalid> {
    let mut table: Table = text
        .parse()
        .map_err(|_| Invalid::file(FILE, Why::Unreadable))?;
    let mut report = Vec::new();
    let missing = |field: &'static str| move || Invalid::field(FILE, field, Why::Missing);

    let name = taken(&mut table, "name")?.ok_or_else(missing("name"))?;
    let plain = plain_name(&name);
    let plain = plain.ok_or_else(|| Invalid::field(FILE, "name", Why::Unreadable))?;
    if plain.as_str() == name {
        report.push(Reported::new("name", Fate::Same));
    } else {
        table.insert("name".into(), Value::String(name));
        report.push(Reported::new("name", Fate::Changed));
    }
    let description = taken(&mut table, "description")?.ok_or_else(missing("description"))?;
    let description = described(FILE, &description, MAX_AGENT_DESCRIPTION_CHARACTERS)?;
    report.push(Reported::new("description", Fate::Same));
    let model = taken(&mut table, "model")?;
    let effort = taken(&mut table, EFFORT)?;
    for (field, value) in [("model", &model), ("effort", &effort)] {
        if value.is_some() {
            report.push(Reported::new(field, Fate::Same));
        }
    }
    let instructions = taken(&mut table, INSTRUCTIONS)?.ok_or_else(missing(INSTRUCTIONS))?;
    let instructions = instructions.trim_start_matches('\n').to_owned();
    let others = table.keys().filter(|key| *key != "name");
    report.extend(others.map(|key| Reported::new(key, Fate::KeptAside)));
    report.push(Reported::new("instructions", Fate::Same));
    let agent = Agent {
        name: plain,
        description,
        agent: Some(TOOL.name.into()),
        model,
        effort,
        skills: Vec::new(),
        aside: super::kept(TOOL.name, table.to_string()),
        instructions,
    };
    Ok((agent, report))
}

fn write(agent: &Agent) -> Result<(String, Vec<Reported>), Invalid> {
    let unreadable = || Invalid::field(AGENT_FILE, "x-codex", Why::Unreadable);
    let aside = agent.aside_for(TOOL.name);
    let mut table: Table = aside.parse().map_err(|_| unreadable())?;
    let mut report = Vec::new();
    let text = |text: &str| Value::String(text.to_owned());
    let named = table.get("name").and_then(Value::as_str);
    let still = named.is_some_and(|named| plain_name(named).as_ref() == Some(&agent.name));
    if still {
        report.push(Reported::new("name", Fate::Changed));
    } else {
        table.insert("name".into(), text(agent.name.as_str()));
        report.push(Reported::new("name", Fate::Same));
    }
    table.insert("description".into(), text(&agent.description));
    report.push(Reported::new("description", Fate::Same));
    let ours = runs_on(agent, &TOOL);
    if agent.agent.is_some() {
        let fate = if ours { Fate::Same } else { Fate::Dropped };
        report.push(Reported::new("agent", fate));
    }
    for (field, key, value) in [
        ("model", "model", &agent.model),
        ("effort", EFFORT, &agent.effort),
    ] {
        match value {
            Some(value) if ours && (field != "model" || takes_model(agent, &TOOL)) => {
                table.insert(key.into(), text(value));
                report.push(Reported::new(field, Fate::Same));
            }
            Some(_) => report.push(Reported::new(field, Fate::Dropped)),
            None => {}
        }
    }
    if !agent.skills.is_empty() {
        report.push(Reported::new("skills", Fate::Dropped));
    }
    report.extend(asides(agent, &TOOL));
    table.insert(INSTRUCTIONS.into(), text(&agent.instructions));
    report.push(Reported::new("instructions", Fate::Same));
    let out = table.to_string();
    read(&out).map_err(|_| unreadable())?;
    Ok((out, report))
}

fn taken(table: &mut Table, key: &str) -> Result<Option<String>, Invalid> {
    match table.remove(key) {
        None => Ok(None),
        Some(Value::String(value)) => Ok(Some(value)),
        Some(_) => Err(Invalid::field(FILE, key, Why::Unreadable)),
    }
}
