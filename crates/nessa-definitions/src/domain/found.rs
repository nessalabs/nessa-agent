use super::convert::{convert, plain_name, tool, Fate, Format, Reported, Tool, TOOLS};
use super::header::{name_word, replaced};
use super::{
    Agent, DefinitionId, Files, Invalid, Kind, Name, Skill, SkillRef, Why, AGENT_FILE, SKILL_FILE,
};

pub const MAX_PLACE_BYTES: usize = 512;
pub const MAX_SOURCES: usize = 3;
const _: () = assert!(TOOLS.len() < MAX_SOURCES);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Source(&'static str);

impl Source {
    pub const SHARED: Self = Self("shared");

    pub fn all() -> impl Iterator<Item = Self> {
        let tools = TOOLS.into_iter().map(|tool| Self(tool.name()));
        tools.chain([Self::SHARED])
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::all().find(|one| one.0 == name)
    }

    pub fn as_str(self) -> &'static str {
        self.0
    }

    pub fn tool(self) -> Option<&'static Tool> {
        tool(self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place {
    pub source: Source,
    pub kind: Kind,
    pub path: String,
}

impl Place {
    pub fn read(written: &str) -> Option<Self> {
        let (source, rest) = written.split_once('/')?;
        let (kind, path) = rest.split_once('/')?;
        let source = Source::named(source)?;
        let kind = Kind::read(kind)?;
        (!path.is_empty() && written.len() <= MAX_PLACE_BYTES).then(|| Self {
            source,
            kind,
            path: path.to_owned(),
        })
    }

    pub fn written(&self) -> String {
        let (source, kind) = (self.source.as_str(), self.kind.as_str());
        format!("{source}/{kind}/{}", self.path)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Brought {
    pub id: DefinitionId,
    pub description: String,
    pub files: Files,
    pub skills: Vec<SkillRef>,
    pub report: Vec<Reported>,
}

pub fn brought(place: &Place, files: Files) -> Result<Brought, Invalid> {
    match place.kind {
        Kind::Agent => agent(place, &files),
        Kind::Skill => skill(place, files),
    }
}

fn agent(place: &Place, files: &Files) -> Result<Brought, Invalid> {
    let from = place.source.tool().map(Format::Tool);
    let from = from.ok_or_else(|| Invalid::file(&place.path, Why::Unknown))?;
    let (_, text) = files
        .iter()
        .next()
        .ok_or_else(|| Invalid::file(from.file(), Why::Missing))?;
    let turned = convert(text, from, Format::Nessa)?;
    let files = Files::new([(AGENT_FILE.to_owned(), turned.text)])?;
    let agent = Agent::of(&files)?;
    Ok(Brought {
        id: DefinitionId {
            kind: Kind::Agent,
            name: agent.name,
        },
        description: agent.description,
        files,
        skills: agent.skills,
        report: turned.report,
    })
}

fn skill(place: &Place, files: Files) -> Result<Brought, Invalid> {
    let (files, skill, report) = match Skill::of(&files) {
        Ok(skill) => (files, skill, Vec::new()),
        Err(why) if nameless(&why) => {
            let named = named_after(place).ok_or_else(|| why.clone())?;
            let text = files.get(SKILL_FILE).ok_or_else(|| why.clone())?;
            let text = replaced(
                text,
                "name",
                Some(&format!("name: {}\n", name_word(named.as_str()))),
            );
            let files = files.with(SKILL_FILE, text)?;
            let skill = Skill::of(&files)?;
            let renamed = Reported {
                field: "name".into(),
                fate: Fate::Changed,
            };
            (files, skill, vec![renamed])
        }
        Err(why) => return Err(why),
    };
    Ok(Brought {
        id: DefinitionId {
            kind: Kind::Skill,
            name: skill.name,
        },
        description: skill.description,
        files,
        skills: Vec::new(),
        report,
    })
}

fn nameless(why: &Invalid) -> bool {
    why.field.as_deref() == Some("name") && matches!(why.why, Why::Missing | Why::Unreadable)
}

fn named_after(place: &Place) -> Option<Name> {
    plain_name(place.path.rsplit('/').next()?)
}
