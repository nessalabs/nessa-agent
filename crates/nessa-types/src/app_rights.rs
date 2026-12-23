//! What an app may be allowed to do, generated from
//! `protocol/product/manifest.json`. Do not edit.

/// What a right is about.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AppRightGroup {
    /// `chats`
    Chats,
    /// `issues`
    Issues,
    /// `artifacts`
    Artifacts,
    /// `records`
    Records,
    /// `workspace`
    Workspace,
    /// `devices`
    Devices,
    /// `sharing`
    Sharing,
    /// `usage`
    Usage,
    /// `agents`
    Agents,
    /// `projects`
    Projects,
}

impl AppRightGroup {
    /// The name the manifest declares.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Chats => "chats",
            Self::Issues => "issues",
            Self::Artifacts => "artifacts",
            Self::Records => "records",
            Self::Workspace => "workspace",
            Self::Devices => "devices",
            Self::Sharing => "sharing",
            Self::Usage => "usage",
            Self::Agents => "agents",
            Self::Projects => "projects",
        }
    }
}

/// How far a right goes. A right to change includes reading.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AppRightAccess {
    /// `read`
    Read,
    /// `change`
    Change,
}

impl AppRightAccess {
    /// The name the manifest declares.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Change => "change",
        }
    }
}

/// Whose work a right covers: the app's own, or everything its person has.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AppRightReach {
    /// `own`
    Own,
    /// `everywhere`
    Everywhere,
}

impl AppRightReach {
    /// The name the manifest declares.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Own => "own",
            Self::Everywhere => "everywhere",
        }
    }
}

/// What a method asks of an app that calls it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppMethodRight {
    /// The group the method is in.
    pub group: AppRightGroup,
    /// Whether it reads or changes.
    pub access: AppRightAccess,
    /// The least reach it is asked for. Some calls touch what is never only
    /// the app's own.
    pub reach: AppRightReach,
}

/// One right an app asks for and its person allows.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AppRight {
    /// `chats.read`
    ChatsRead,
    /// `chats.change`
    ChatsChange,
    /// `chats.read.everywhere`
    ChatsReadEverywhere,
    /// `chats.change.everywhere`
    ChatsChangeEverywhere,
    /// `issues.read`
    IssuesRead,
    /// `issues.change`
    IssuesChange,
    /// `issues.read.everywhere`
    IssuesReadEverywhere,
    /// `issues.change.everywhere`
    IssuesChangeEverywhere,
    /// `artifacts.read`
    ArtifactsRead,
    /// `artifacts.change`
    ArtifactsChange,
    /// `artifacts.read.everywhere`
    ArtifactsReadEverywhere,
    /// `artifacts.change.everywhere`
    ArtifactsChangeEverywhere,
    /// `records.read`
    RecordsRead,
    /// `records.change`
    RecordsChange,
    /// `workspace.change`
    WorkspaceChange,
    /// `workspace.read.everywhere`
    WorkspaceReadEverywhere,
    /// `workspace.change.everywhere`
    WorkspaceChangeEverywhere,
    /// `devices.read.everywhere`
    DevicesReadEverywhere,
    /// `devices.change.everywhere`
    DevicesChangeEverywhere,
    /// `sharing.read`
    SharingRead,
    /// `sharing.change`
    SharingChange,
    /// `sharing.read.everywhere`
    SharingReadEverywhere,
    /// `sharing.change.everywhere`
    SharingChangeEverywhere,
    /// `usage.read.everywhere`
    UsageReadEverywhere,
    /// `usage.change.everywhere`
    UsageChangeEverywhere,
    /// `agents.read`
    AgentsRead,
    /// `agents.change.everywhere`
    AgentsChangeEverywhere,
    /// `projects.read`
    ProjectsRead,
    /// `projects.change`
    ProjectsChange,
    /// `projects.read.everywhere`
    ProjectsReadEverywhere,
    /// `projects.change.everywhere`
    ProjectsChangeEverywhere,
}

impl AppRight {
    /// Every right, in manifest order.
    pub const ALL: [Self; 31] = [
        Self::ChatsRead,
        Self::ChatsChange,
        Self::ChatsReadEverywhere,
        Self::ChatsChangeEverywhere,
        Self::IssuesRead,
        Self::IssuesChange,
        Self::IssuesReadEverywhere,
        Self::IssuesChangeEverywhere,
        Self::ArtifactsRead,
        Self::ArtifactsChange,
        Self::ArtifactsReadEverywhere,
        Self::ArtifactsChangeEverywhere,
        Self::RecordsRead,
        Self::RecordsChange,
        Self::WorkspaceChange,
        Self::WorkspaceReadEverywhere,
        Self::WorkspaceChangeEverywhere,
        Self::DevicesReadEverywhere,
        Self::DevicesChangeEverywhere,
        Self::SharingRead,
        Self::SharingChange,
        Self::SharingReadEverywhere,
        Self::SharingChangeEverywhere,
        Self::UsageReadEverywhere,
        Self::UsageChangeEverywhere,
        Self::AgentsRead,
        Self::AgentsChangeEverywhere,
        Self::ProjectsRead,
        Self::ProjectsChange,
        Self::ProjectsReadEverywhere,
        Self::ProjectsChangeEverywhere,
    ];

    /// The right spelled `name`, or `None` when there is no such right.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|right| right.as_str() == name)
    }

    /// The right as a package asks for it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ChatsRead => "chats.read",
            Self::ChatsChange => "chats.change",
            Self::ChatsReadEverywhere => "chats.read.everywhere",
            Self::ChatsChangeEverywhere => "chats.change.everywhere",
            Self::IssuesRead => "issues.read",
            Self::IssuesChange => "issues.change",
            Self::IssuesReadEverywhere => "issues.read.everywhere",
            Self::IssuesChangeEverywhere => "issues.change.everywhere",
            Self::ArtifactsRead => "artifacts.read",
            Self::ArtifactsChange => "artifacts.change",
            Self::ArtifactsReadEverywhere => "artifacts.read.everywhere",
            Self::ArtifactsChangeEverywhere => "artifacts.change.everywhere",
            Self::RecordsRead => "records.read",
            Self::RecordsChange => "records.change",
            Self::WorkspaceChange => "workspace.change",
            Self::WorkspaceReadEverywhere => "workspace.read.everywhere",
            Self::WorkspaceChangeEverywhere => "workspace.change.everywhere",
            Self::DevicesReadEverywhere => "devices.read.everywhere",
            Self::DevicesChangeEverywhere => "devices.change.everywhere",
            Self::SharingRead => "sharing.read",
            Self::SharingChange => "sharing.change",
            Self::SharingReadEverywhere => "sharing.read.everywhere",
            Self::SharingChangeEverywhere => "sharing.change.everywhere",
            Self::UsageReadEverywhere => "usage.read.everywhere",
            Self::UsageChangeEverywhere => "usage.change.everywhere",
            Self::AgentsRead => "agents.read",
            Self::AgentsChangeEverywhere => "agents.change.everywhere",
            Self::ProjectsRead => "projects.read",
            Self::ProjectsChange => "projects.change",
            Self::ProjectsReadEverywhere => "projects.read.everywhere",
            Self::ProjectsChangeEverywhere => "projects.change.everywhere",
        }
    }

    /// What the right is about.
    pub const fn group(self) -> AppRightGroup {
        match self {
            Self::ChatsRead => AppRightGroup::Chats,
            Self::ChatsChange => AppRightGroup::Chats,
            Self::ChatsReadEverywhere => AppRightGroup::Chats,
            Self::ChatsChangeEverywhere => AppRightGroup::Chats,
            Self::IssuesRead => AppRightGroup::Issues,
            Self::IssuesChange => AppRightGroup::Issues,
            Self::IssuesReadEverywhere => AppRightGroup::Issues,
            Self::IssuesChangeEverywhere => AppRightGroup::Issues,
            Self::ArtifactsRead => AppRightGroup::Artifacts,
            Self::ArtifactsChange => AppRightGroup::Artifacts,
            Self::ArtifactsReadEverywhere => AppRightGroup::Artifacts,
            Self::ArtifactsChangeEverywhere => AppRightGroup::Artifacts,
            Self::RecordsRead => AppRightGroup::Records,
            Self::RecordsChange => AppRightGroup::Records,
            Self::WorkspaceChange => AppRightGroup::Workspace,
            Self::WorkspaceReadEverywhere => AppRightGroup::Workspace,
            Self::WorkspaceChangeEverywhere => AppRightGroup::Workspace,
            Self::DevicesReadEverywhere => AppRightGroup::Devices,
            Self::DevicesChangeEverywhere => AppRightGroup::Devices,
            Self::SharingRead => AppRightGroup::Sharing,
            Self::SharingChange => AppRightGroup::Sharing,
            Self::SharingReadEverywhere => AppRightGroup::Sharing,
            Self::SharingChangeEverywhere => AppRightGroup::Sharing,
            Self::UsageReadEverywhere => AppRightGroup::Usage,
            Self::UsageChangeEverywhere => AppRightGroup::Usage,
            Self::AgentsRead => AppRightGroup::Agents,
            Self::AgentsChangeEverywhere => AppRightGroup::Agents,
            Self::ProjectsRead => AppRightGroup::Projects,
            Self::ProjectsChange => AppRightGroup::Projects,
            Self::ProjectsReadEverywhere => AppRightGroup::Projects,
            Self::ProjectsChangeEverywhere => AppRightGroup::Projects,
        }
    }

    /// Whether it reads or changes.
    pub const fn access(self) -> AppRightAccess {
        match self {
            Self::ChatsRead => AppRightAccess::Read,
            Self::ChatsChange => AppRightAccess::Change,
            Self::ChatsReadEverywhere => AppRightAccess::Read,
            Self::ChatsChangeEverywhere => AppRightAccess::Change,
            Self::IssuesRead => AppRightAccess::Read,
            Self::IssuesChange => AppRightAccess::Change,
            Self::IssuesReadEverywhere => AppRightAccess::Read,
            Self::IssuesChangeEverywhere => AppRightAccess::Change,
            Self::ArtifactsRead => AppRightAccess::Read,
            Self::ArtifactsChange => AppRightAccess::Change,
            Self::ArtifactsReadEverywhere => AppRightAccess::Read,
            Self::ArtifactsChangeEverywhere => AppRightAccess::Change,
            Self::RecordsRead => AppRightAccess::Read,
            Self::RecordsChange => AppRightAccess::Change,
            Self::WorkspaceChange => AppRightAccess::Change,
            Self::WorkspaceReadEverywhere => AppRightAccess::Read,
            Self::WorkspaceChangeEverywhere => AppRightAccess::Change,
            Self::DevicesReadEverywhere => AppRightAccess::Read,
            Self::DevicesChangeEverywhere => AppRightAccess::Change,
            Self::SharingRead => AppRightAccess::Read,
            Self::SharingChange => AppRightAccess::Change,
            Self::SharingReadEverywhere => AppRightAccess::Read,
            Self::SharingChangeEverywhere => AppRightAccess::Change,
            Self::UsageReadEverywhere => AppRightAccess::Read,
            Self::UsageChangeEverywhere => AppRightAccess::Change,
            Self::AgentsRead => AppRightAccess::Read,
            Self::AgentsChangeEverywhere => AppRightAccess::Change,
            Self::ProjectsRead => AppRightAccess::Read,
            Self::ProjectsChange => AppRightAccess::Change,
            Self::ProjectsReadEverywhere => AppRightAccess::Read,
            Self::ProjectsChangeEverywhere => AppRightAccess::Change,
        }
    }

    /// Whose work it covers.
    pub const fn reach(self) -> AppRightReach {
        match self {
            Self::ChatsRead => AppRightReach::Own,
            Self::ChatsChange => AppRightReach::Own,
            Self::ChatsReadEverywhere => AppRightReach::Everywhere,
            Self::ChatsChangeEverywhere => AppRightReach::Everywhere,
            Self::IssuesRead => AppRightReach::Own,
            Self::IssuesChange => AppRightReach::Own,
            Self::IssuesReadEverywhere => AppRightReach::Everywhere,
            Self::IssuesChangeEverywhere => AppRightReach::Everywhere,
            Self::ArtifactsRead => AppRightReach::Own,
            Self::ArtifactsChange => AppRightReach::Own,
            Self::ArtifactsReadEverywhere => AppRightReach::Everywhere,
            Self::ArtifactsChangeEverywhere => AppRightReach::Everywhere,
            Self::RecordsRead => AppRightReach::Own,
            Self::RecordsChange => AppRightReach::Own,
            Self::WorkspaceChange => AppRightReach::Own,
            Self::WorkspaceReadEverywhere => AppRightReach::Everywhere,
            Self::WorkspaceChangeEverywhere => AppRightReach::Everywhere,
            Self::DevicesReadEverywhere => AppRightReach::Everywhere,
            Self::DevicesChangeEverywhere => AppRightReach::Everywhere,
            Self::SharingRead => AppRightReach::Own,
            Self::SharingChange => AppRightReach::Own,
            Self::SharingReadEverywhere => AppRightReach::Everywhere,
            Self::SharingChangeEverywhere => AppRightReach::Everywhere,
            Self::UsageReadEverywhere => AppRightReach::Everywhere,
            Self::UsageChangeEverywhere => AppRightReach::Everywhere,
            Self::AgentsRead => AppRightReach::Own,
            Self::AgentsChangeEverywhere => AppRightReach::Everywhere,
            Self::ProjectsRead => AppRightReach::Own,
            Self::ProjectsChange => AppRightReach::Own,
            Self::ProjectsReadEverywhere => AppRightReach::Everywhere,
            Self::ProjectsChangeEverywhere => AppRightReach::Everywhere,
        }
    }

    /// Every right this one gives, itself among them: to change is to read,
    /// and everywhere is the app's own too.
    pub const fn included(self) -> &'static [Self] {
        match self {
            Self::ChatsRead => &[Self::ChatsRead],
            Self::ChatsChange => &[Self::ChatsRead, Self::ChatsChange],
            Self::ChatsReadEverywhere => &[Self::ChatsRead, Self::ChatsReadEverywhere],
            Self::ChatsChangeEverywhere => &[
                Self::ChatsRead,
                Self::ChatsChange,
                Self::ChatsReadEverywhere,
                Self::ChatsChangeEverywhere,
            ],
            Self::IssuesRead => &[Self::IssuesRead],
            Self::IssuesChange => &[Self::IssuesRead, Self::IssuesChange],
            Self::IssuesReadEverywhere => &[Self::IssuesRead, Self::IssuesReadEverywhere],
            Self::IssuesChangeEverywhere => &[
                Self::IssuesRead,
                Self::IssuesChange,
                Self::IssuesReadEverywhere,
                Self::IssuesChangeEverywhere,
            ],
            Self::ArtifactsRead => &[Self::ArtifactsRead],
            Self::ArtifactsChange => &[Self::ArtifactsRead, Self::ArtifactsChange],
            Self::ArtifactsReadEverywhere => &[Self::ArtifactsRead, Self::ArtifactsReadEverywhere],
            Self::ArtifactsChangeEverywhere => &[
                Self::ArtifactsRead,
                Self::ArtifactsChange,
                Self::ArtifactsReadEverywhere,
                Self::ArtifactsChangeEverywhere,
            ],
            Self::RecordsRead => &[Self::RecordsRead],
            Self::RecordsChange => &[Self::RecordsRead, Self::RecordsChange],
            Self::WorkspaceChange => &[Self::WorkspaceChange],
            Self::WorkspaceReadEverywhere => &[Self::WorkspaceReadEverywhere],
            Self::WorkspaceChangeEverywhere => &[
                Self::WorkspaceChange,
                Self::WorkspaceReadEverywhere,
                Self::WorkspaceChangeEverywhere,
            ],
            Self::DevicesReadEverywhere => &[Self::DevicesReadEverywhere],
            Self::DevicesChangeEverywhere => {
                &[Self::DevicesReadEverywhere, Self::DevicesChangeEverywhere]
            }
            Self::SharingRead => &[Self::SharingRead],
            Self::SharingChange => &[Self::SharingRead, Self::SharingChange],
            Self::SharingReadEverywhere => &[Self::SharingRead, Self::SharingReadEverywhere],
            Self::SharingChangeEverywhere => &[
                Self::SharingRead,
                Self::SharingChange,
                Self::SharingReadEverywhere,
                Self::SharingChangeEverywhere,
            ],
            Self::UsageReadEverywhere => &[Self::UsageReadEverywhere],
            Self::UsageChangeEverywhere => {
                &[Self::UsageReadEverywhere, Self::UsageChangeEverywhere]
            }
            Self::AgentsRead => &[Self::AgentsRead],
            Self::AgentsChangeEverywhere => &[Self::AgentsRead, Self::AgentsChangeEverywhere],
            Self::ProjectsRead => &[Self::ProjectsRead],
            Self::ProjectsChange => &[Self::ProjectsRead, Self::ProjectsChange],
            Self::ProjectsReadEverywhere => &[Self::ProjectsRead, Self::ProjectsReadEverywhere],
            Self::ProjectsChangeEverywhere => &[
                Self::ProjectsRead,
                Self::ProjectsChange,
                Self::ProjectsReadEverywhere,
                Self::ProjectsChangeEverywhere,
            ],
        }
    }

    /// Whether holding this right gives `other`.
    pub fn includes(self, other: Self) -> bool {
        self.included().contains(&other)
    }
}
