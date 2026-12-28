use super::values::{PersonId, Revision, Standing};
use super::view::{fresh, EnterpriseView, OrgEntry, TeamEntry, ViewPerson};
use nessa_auth::{domain::DomainError, domain::OrganizationId};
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

    fn matches(&self, person: &ViewPerson) -> bool {
        self.0.is_empty()
            || sort_name(person).contains(&self.0)
            || person
                .email()
                .is_some_and(|email| email.as_str().to_lowercase().contains(&self.0))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryCursor {
    revision: Revision,
    name: String,
    person: PersonId,
}

impl DirectoryCursor {
    fn of(revision: Revision, person: &ViewPerson) -> Self {
        Self {
            revision,
            name: sort_name(person),
            person: person.id().clone(),
        }
    }

    fn key(&self) -> (&str, &PersonId) {
        (&self.name, &self.person)
    }

    pub fn encode(&self) -> String {
        let mut text = self.revision.get().to_string();
        text.push('.');
        text.extend(self.name.bytes().map(|byte| format!("{byte:02x}")));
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
        let (revision, rest) = text.split_once('.').ok_or_else(invalid)?;
        if revision.is_empty() || !revision.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(invalid());
        }
        let revision = revision
            .parse::<u64>()
            .ok()
            .and_then(|value| Revision::new(value).ok())
            .ok_or_else(invalid)?;
        let (hex, person) = rest.split_once('.').ok_or_else(invalid)?;
        if hex.len() % 2 != 0 {
            return Err(invalid());
        }
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(hex.get(at..at + 2).unwrap_or("-"), 16))
            .collect::<Result<Vec<u8>, _>>()
            .map_err(|_| invalid())?;
        Ok(Self {
            revision,
            name: String::from_utf8(bytes).map_err(|_| invalid())?,
            person: PersonId::new(person).map_err(|_| invalid())?,
        })
    }
}

fn sort_name(person: &ViewPerson) -> String {
    person.display_name().as_str().to_lowercase()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryRow<'a> {
    pub key: DirectoryCursor,
    pub person: &'a ViewPerson,
    pub organizations: Vec<&'a OrgEntry>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryPage<'a> {
    pub people: Vec<DirectoryRow<'a>>,
    pub after: Option<DirectoryCursor>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectoryRefused {
    ViewTooOld,
    CursorStale,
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
    let matching = view.people().iter().filter(|person| {
        person.standing() != Standing::Removed
            && view
                .memberships()
                .iter()
                .any(|membership| membership.person == *person.id())
            && query.matches(person)
    });
    if let Some(after) = after {
        if view.revision() < after.revision
            || matching
                .clone()
                .any(|person| person.changed_at() > after.revision)
        {
            return Err(DirectoryRefused::CursorStale);
        }
    }
    let search = after.map_or(view.revision(), |after| after.revision);
    let mut found: Vec<(DirectoryCursor, &ViewPerson)> = matching
        .map(|person| (DirectoryCursor::of(search, person), person))
        .filter(|(key, _)| after.is_none_or(|after| key.key() > after.key()))
        .collect();
    found.sort_by(|a, b| a.0.key().cmp(&b.0.key()));
    let more = found.len() > DIRECTORY_PAGE;
    found.truncate(DIRECTORY_PAGE);
    let after = more
        .then(|| found.last().map(|(key, _)| key.clone()))
        .flatten();
    let people = found
        .into_iter()
        .map(|(key, person)| DirectoryRow {
            key,
            person,
            organizations: named_organizations(view, person.id()),
        })
        .collect();
    Ok(DirectoryPage { people, after })
}

fn named_organizations<'a>(view: &'a EnterpriseView, person: &PersonId) -> Vec<&'a OrgEntry> {
    let mut organizations: Vec<&OrgEntry> = view
        .orgs()
        .iter()
        .filter(|entry| {
            view.names(&entry.organization) && view.is_member(person, &entry.organization)
        })
        .collect();
    organizations.sort_by_key(|entry| entry.organization != *view.organization());
    organizations.truncate(MAX_ROW_ORGANIZATIONS);
    organizations
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryAdmin<'a> {
    pub person: &'a PersonId,
    pub known: Option<&'a ViewPerson>,
    pub organization: Option<&'a OrgEntry>,
}

pub fn directory_admins(view: &EnterpriseView) -> Vec<DirectoryAdmin<'_>> {
    let mut admins: Vec<DirectoryAdmin<'_>> = view
        .admins()
        .iter()
        .map(|person| DirectoryAdmin {
            person,
            known: view.person(person),
            organization: named_organizations(view, person).first().copied(),
        })
        .collect();
    admins.sort_by_cached_key(|admin| {
        let name = admin.known.map(sort_name);
        (name.is_none(), name, admin.person.clone())
    });
    admins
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
        .filter(|team| team.organization == *organization && view.names(organization))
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
