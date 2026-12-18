use super::record::PersonRecord;
use super::values::{Directory, OrgState, PersonId, Standing};
use super::view::{fresh, EnterpriseView, OrgEntry, TeamEntry};
use nessa_auth::domain::{DomainError, OrganizationId};
use std::collections::BTreeSet;

pub const DIRECTORY_PAGE: usize = 32;
pub const MAX_QUERY_CHARS: usize = 128;
pub const MAX_CURSOR_BYTES: usize = 1024;
pub const MAX_ROW_ORGANIZATIONS: usize = 32;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DirectoryQuery(String);

impl DirectoryQuery {
    pub fn new(text: &str) -> Result<Self, DomainError> {
        let text = text.trim();
        if text.chars().count() > MAX_QUERY_CHARS || text.chars().any(char::is_control) {
            return Err(DomainError::InvalidValue {
                field: "directory query",
                reason: "must be at most 128 characters with no control characters",
            });
        }
        Ok(Self(text.to_lowercase()))
    }

    fn matches(&self, person: &PersonRecord) -> bool {
        self.0.is_empty()
            || sort_name(person).contains(&self.0)
            || person
                .email()
                .is_some_and(|email| email.as_str().contains(&self.0))
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct DirectoryCursor {
    name: String,
    person: PersonId,
}

impl DirectoryCursor {
    fn of(person: &PersonRecord) -> Self {
        Self {
            name: sort_name(person),
            person: person.id().clone(),
        }
    }

    pub fn encode(&self) -> String {
        let mut text: String = self
            .name
            .bytes()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        text.push('.');
        text.push_str(self.person.as_str());
        text
    }

    pub fn parse(text: &str) -> Result<Self, DomainError> {
        let invalid = || DomainError::InvalidValue {
            field: "directory cursor",
            reason: "is not a cursor a directory page answered",
        };
        if text.len() > MAX_CURSOR_BYTES {
            return Err(invalid());
        }
        let (hex, person) = text.split_once('.').ok_or_else(invalid)?;
        if hex.len() % 2 != 0 {
            return Err(invalid());
        }
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(hex.get(at..at + 2).unwrap_or("-"), 16))
            .collect::<Result<Vec<u8>, _>>()
            .map_err(|_| invalid())?;
        Ok(Self {
            name: String::from_utf8(bytes).map_err(|_| invalid())?,
            person: PersonId::new(person).map_err(|_| invalid())?,
        })
    }
}

fn sort_name(person: &PersonRecord) -> String {
    person.display_name().as_str().to_lowercase()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryRow<'a> {
    pub key: DirectoryCursor,
    pub person: &'a PersonRecord,
    pub organizations: Vec<&'a OrgEntry>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryPage<'a> {
    pub people: Vec<DirectoryRow<'a>>,
    pub after: Option<DirectoryCursor>,
}

fn shown_org(view: &EnterpriseView, entry: &OrgEntry) -> bool {
    entry.organization == *view.organization()
        || (entry.state == OrgState::Joined
            && entry.effective_policy.directory == Directory::Listed)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectoryRefused {
    ViewTooOld,
}

pub fn directory_page<'a>(
    view: &'a EnterpriseView,
    query: &DirectoryQuery,
    after: Option<&DirectoryCursor>,
    now_ms: u64,
) -> Result<DirectoryPage<'a>, DirectoryRefused> {
    if !fresh(view, now_ms) {
        return Err(DirectoryRefused::ViewTooOld);
    }
    let mut found: Vec<(DirectoryCursor, &PersonRecord)> = view
        .people()
        .iter()
        .filter(|person| person.standing() != Standing::Removed && query.matches(person))
        .map(|person| (DirectoryCursor::of(person), person))
        .filter(|(key, _)| after.is_none_or(|after| key > after))
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let more = found.len() > DIRECTORY_PAGE;
    found.truncate(DIRECTORY_PAGE);
    let after = more
        .then(|| found.last().map(|(key, _)| key.clone()))
        .flatten();
    let people = found
        .into_iter()
        .map(|(key, person)| {
            let mut organizations: Vec<&OrgEntry> = view
                .orgs()
                .iter()
                .filter(|entry| {
                    shown_org(view, entry) && view.is_member(person.id(), &entry.organization)
                })
                .collect();
            organizations.sort_by_key(|entry| entry.organization != *view.organization());
            organizations.truncate(MAX_ROW_ORGANIZATIONS);
            DirectoryRow {
                key,
                person,
                organizations,
            }
        })
        .collect();
    Ok(DirectoryPage { people, after })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryTeam<'a> {
    pub team: &'a TeamEntry,
    pub members: Option<&'a BTreeSet<PersonId>>,
}

pub fn directory_teams<'a>(
    view: &'a EnterpriseView,
    organization: &OrganizationId,
    now_ms: u64,
) -> Result<Vec<DirectoryTeam<'a>>, DirectoryRefused> {
    if !fresh(view, now_ms) {
        return Err(DirectoryRefused::ViewTooOld);
    }
    Ok(view
        .teams()
        .iter()
        .filter(|team| team.organization == *organization)
        .map(|team| DirectoryTeam {
            team,
            members: view
                .team_members()
                .iter()
                .find(|known| known.organization == team.organization && known.group == team.group)
                .map(|known| &known.members),
        })
        .collect())
}
