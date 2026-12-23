use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FolderId(uuid::Uuid);

impl FolderId {
    pub fn fresh() -> Self {
        Self(uuid::Uuid::new_v4())
    }

    pub fn parse(text: &str) -> Option<Self> {
        let id = Self(uuid::Uuid::try_parse(text).ok()?);
        (id.to_string() == text).then_some(id)
    }
}

impl fmt::Display for FolderId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.simple())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProjectId(String);

impl ProjectId {
    pub const MAX_BYTES: usize = 64;

    pub fn new(id: impl Into<String>) -> Option<Self> {
        let id = id.into();
        let fits =
            !id.is_empty() && id.len() <= Self::MAX_BYTES && !id.chars().any(char::is_control);
        fits.then_some(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Place {
    #[default]
    Top,
    Project(ProjectId),
    Folder(FolderId),
}

impl Place {
    pub fn top_of(project: Option<ProjectId>) -> Self {
        project.map_or(Self::Top, Self::Project)
    }

    pub fn folder(&self) -> Option<FolderId> {
        match self {
            Self::Folder(id) => Some(*id),
            Self::Top | Self::Project(_) => None,
        }
    }

    pub fn project(&self) -> Option<&ProjectId> {
        match self {
            Self::Project(id) => Some(id),
            Self::Top | Self::Folder(_) => None,
        }
    }
}

impl fmt::Display for Place {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Top => formatter.write_str("top"),
            Self::Project(id) => write!(formatter, "project:{}", id.as_str()),
            Self::Folder(id) => write!(formatter, "folder:{id}"),
        }
    }
}
