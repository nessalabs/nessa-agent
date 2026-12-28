use std::collections::BTreeSet;

use nessa_types::app_identity::AppViewId;

use super::static_package::PackageError;
use super::view::{valid_title, AppView, ViewPlace};

pub const MAX_COMMANDS: usize = 8;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum CommandSubject {
    Session,
}

impl CommandSubject {
    fn from_declaration(value: &str) -> Option<Self> {
        match value {
            "session" => Some(Self::Session),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppCommand {
    id: String,
    title: String,
    on: Vec<CommandSubject>,
    view: AppViewId,
}

impl AppCommand {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn on(&self) -> &[CommandSubject] {
        &self.on
    }

    pub fn view(&self) -> &str {
        self.view.as_str()
    }
}

pub(crate) struct CommandDeclaration {
    pub id: String,
    pub title: String,
    pub on: Vec<String>,
    pub view: String,
}

pub(crate) fn validate_commands(
    declared: Option<Vec<CommandDeclaration>>,
    views: &[AppView],
) -> Result<Vec<AppCommand>, PackageError> {
    let Some(declared) = declared else {
        return Ok(Vec::new());
    };
    if declared.is_empty() || declared.len() > MAX_COMMANDS {
        return Err(PackageError::InvalidCommands);
    }
    let mut ids = BTreeSet::new();
    declared
        .into_iter()
        .map(|command| {
            let on = subjects(&command.on)?;
            let view = views
                .iter()
                .find(|view| view.id() == command.view && view.places().contains(&ViewPlace::Pane))
                .ok_or(PackageError::InvalidCommands)?;
            if AppViewId::new(command.id.as_str()).is_err()
                || !valid_title(&command.title)
                || !ids.insert(command.id.clone())
            {
                return Err(PackageError::InvalidCommands);
            }
            Ok(AppCommand {
                id: command.id,
                title: command.title,
                on,
                view: view.view_id().clone(),
            })
        })
        .collect()
}

fn subjects(words: &[String]) -> Result<Vec<CommandSubject>, PackageError> {
    let mut subjects = Vec::new();
    for word in words {
        let subject =
            CommandSubject::from_declaration(word).ok_or(PackageError::InvalidCommands)?;
        if subjects.contains(&subject) {
            return Err(PackageError::InvalidCommands);
        }
        subjects.push(subject);
    }
    if subjects.is_empty() {
        return Err(PackageError::InvalidCommands);
    }
    Ok(subjects)
}
