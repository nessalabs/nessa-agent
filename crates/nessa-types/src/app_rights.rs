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
    /// `terminals`
    Terminals,
    /// `sharing`
    Sharing,
    /// `voice`
    Voice,
    /// `usage`
    Usage,
    /// `agents`
    Agents,
    /// `projects`
    Projects,
    /// `compute`
    Compute,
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
            Self::Terminals => "terminals",
            Self::Sharing => "sharing",
            Self::Voice => "voice",
            Self::Usage => "usage",
            Self::Agents => "agents",
            Self::Projects => "projects",
            Self::Compute => "compute",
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
pub enum PluginRight {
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
    /// `terminals.read.everywhere`
    TerminalsReadEverywhere,
    /// `terminals.change.everywhere`
    TerminalsChangeEverywhere,
    /// `sharing.read`
    SharingRead,
    /// `sharing.change`
    SharingChange,
    /// `sharing.read.everywhere`
    SharingReadEverywhere,
    /// `sharing.change.everywhere`
    SharingChangeEverywhere,
    /// `voice.read.everywhere`
    VoiceReadEverywhere,
    /// `voice.change.everywhere`
    VoiceChangeEverywhere,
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
    /// `compute.read.everywhere`
    ComputeReadEverywhere,
    /// `compute.change.everywhere`
    ComputeChangeEverywhere,
    /// `everything`
    Everything,
}

impl PluginRight {
    /// Every right, in manifest order.
    pub const ALL: [Self; 38] = [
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
        Self::TerminalsReadEverywhere,
        Self::TerminalsChangeEverywhere,
        Self::SharingRead,
        Self::SharingChange,
        Self::SharingReadEverywhere,
        Self::SharingChangeEverywhere,
        Self::VoiceReadEverywhere,
        Self::VoiceChangeEverywhere,
        Self::UsageReadEverywhere,
        Self::UsageChangeEverywhere,
        Self::AgentsRead,
        Self::AgentsChangeEverywhere,
        Self::ProjectsRead,
        Self::ProjectsChange,
        Self::ProjectsReadEverywhere,
        Self::ProjectsChangeEverywhere,
        Self::ComputeReadEverywhere,
        Self::ComputeChangeEverywhere,
        Self::Everything,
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
            Self::TerminalsReadEverywhere => "terminals.read.everywhere",
            Self::TerminalsChangeEverywhere => "terminals.change.everywhere",
            Self::SharingRead => "sharing.read",
            Self::SharingChange => "sharing.change",
            Self::SharingReadEverywhere => "sharing.read.everywhere",
            Self::SharingChangeEverywhere => "sharing.change.everywhere",
            Self::VoiceReadEverywhere => "voice.read.everywhere",
            Self::VoiceChangeEverywhere => "voice.change.everywhere",
            Self::UsageReadEverywhere => "usage.read.everywhere",
            Self::UsageChangeEverywhere => "usage.change.everywhere",
            Self::AgentsRead => "agents.read",
            Self::AgentsChangeEverywhere => "agents.change.everywhere",
            Self::ProjectsRead => "projects.read",
            Self::ProjectsChange => "projects.change",
            Self::ProjectsReadEverywhere => "projects.read.everywhere",
            Self::ProjectsChangeEverywhere => "projects.change.everywhere",
            Self::ComputeReadEverywhere => "compute.read.everywhere",
            Self::ComputeChangeEverywhere => "compute.change.everywhere",
            Self::Everything => "everything",
        }
    }

    /// The one part of Nessa the right names, or `None` for the right to
    /// everything, which names none and includes them all.
    pub const fn covers(self) -> Option<AppMethodRight> {
        match self {
            Self::ChatsRead => Some(AppMethodRight {
                group: AppRightGroup::Chats,
                access: AppRightAccess::Read,
                reach: AppRightReach::Own,
            }),
            Self::ChatsChange => Some(AppMethodRight {
                group: AppRightGroup::Chats,
                access: AppRightAccess::Change,
                reach: AppRightReach::Own,
            }),
            Self::ChatsReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Chats,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::ChatsChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Chats,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::IssuesRead => Some(AppMethodRight {
                group: AppRightGroup::Issues,
                access: AppRightAccess::Read,
                reach: AppRightReach::Own,
            }),
            Self::IssuesChange => Some(AppMethodRight {
                group: AppRightGroup::Issues,
                access: AppRightAccess::Change,
                reach: AppRightReach::Own,
            }),
            Self::IssuesReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Issues,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::IssuesChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Issues,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::ArtifactsRead => Some(AppMethodRight {
                group: AppRightGroup::Artifacts,
                access: AppRightAccess::Read,
                reach: AppRightReach::Own,
            }),
            Self::ArtifactsChange => Some(AppMethodRight {
                group: AppRightGroup::Artifacts,
                access: AppRightAccess::Change,
                reach: AppRightReach::Own,
            }),
            Self::ArtifactsReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Artifacts,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::ArtifactsChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Artifacts,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::RecordsRead => Some(AppMethodRight {
                group: AppRightGroup::Records,
                access: AppRightAccess::Read,
                reach: AppRightReach::Own,
            }),
            Self::RecordsChange => Some(AppMethodRight {
                group: AppRightGroup::Records,
                access: AppRightAccess::Change,
                reach: AppRightReach::Own,
            }),
            Self::WorkspaceChange => Some(AppMethodRight {
                group: AppRightGroup::Workspace,
                access: AppRightAccess::Change,
                reach: AppRightReach::Own,
            }),
            Self::WorkspaceReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Workspace,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::WorkspaceChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Workspace,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::DevicesReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Devices,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::DevicesChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Devices,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::TerminalsReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Terminals,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::TerminalsChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Terminals,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::SharingRead => Some(AppMethodRight {
                group: AppRightGroup::Sharing,
                access: AppRightAccess::Read,
                reach: AppRightReach::Own,
            }),
            Self::SharingChange => Some(AppMethodRight {
                group: AppRightGroup::Sharing,
                access: AppRightAccess::Change,
                reach: AppRightReach::Own,
            }),
            Self::SharingReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Sharing,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::SharingChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Sharing,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::VoiceReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Voice,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::VoiceChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Voice,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::UsageReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Usage,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::UsageChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Usage,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::AgentsRead => Some(AppMethodRight {
                group: AppRightGroup::Agents,
                access: AppRightAccess::Read,
                reach: AppRightReach::Own,
            }),
            Self::AgentsChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Agents,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::ProjectsRead => Some(AppMethodRight {
                group: AppRightGroup::Projects,
                access: AppRightAccess::Read,
                reach: AppRightReach::Own,
            }),
            Self::ProjectsChange => Some(AppMethodRight {
                group: AppRightGroup::Projects,
                access: AppRightAccess::Change,
                reach: AppRightReach::Own,
            }),
            Self::ProjectsReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Projects,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::ProjectsChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Projects,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::ComputeReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Compute,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::ComputeChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Compute,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::Everything => None,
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
            Self::TerminalsReadEverywhere => &[Self::TerminalsReadEverywhere],
            Self::TerminalsChangeEverywhere => &[
                Self::TerminalsReadEverywhere,
                Self::TerminalsChangeEverywhere,
            ],
            Self::SharingRead => &[Self::SharingRead],
            Self::SharingChange => &[Self::SharingRead, Self::SharingChange],
            Self::SharingReadEverywhere => &[Self::SharingRead, Self::SharingReadEverywhere],
            Self::SharingChangeEverywhere => &[
                Self::SharingRead,
                Self::SharingChange,
                Self::SharingReadEverywhere,
                Self::SharingChangeEverywhere,
            ],
            Self::VoiceReadEverywhere => &[Self::VoiceReadEverywhere],
            Self::VoiceChangeEverywhere => {
                &[Self::VoiceReadEverywhere, Self::VoiceChangeEverywhere]
            }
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
            Self::ComputeReadEverywhere => &[Self::ComputeReadEverywhere],
            Self::ComputeChangeEverywhere => {
                &[Self::ComputeReadEverywhere, Self::ComputeChangeEverywhere]
            }
            Self::Everything => &[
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
                Self::TerminalsReadEverywhere,
                Self::TerminalsChangeEverywhere,
                Self::SharingRead,
                Self::SharingChange,
                Self::SharingReadEverywhere,
                Self::SharingChangeEverywhere,
                Self::VoiceReadEverywhere,
                Self::VoiceChangeEverywhere,
                Self::UsageReadEverywhere,
                Self::UsageChangeEverywhere,
                Self::AgentsRead,
                Self::AgentsChangeEverywhere,
                Self::ProjectsRead,
                Self::ProjectsChange,
                Self::ProjectsReadEverywhere,
                Self::ProjectsChangeEverywhere,
                Self::ComputeReadEverywhere,
                Self::ComputeChangeEverywhere,
                Self::Everything,
            ],
        }
    }

    /// Whether holding this right gives `other`.
    pub fn includes(self, other: Self) -> bool {
        self.included().contains(&other)
    }

    /// Whether the right is off until the person turns it on: it reaches
    /// everywhere.
    pub const fn starts_off(self) -> bool {
        matches!(
            self,
            Self::ChatsReadEverywhere
                | Self::ChatsChangeEverywhere
                | Self::IssuesReadEverywhere
                | Self::IssuesChangeEverywhere
                | Self::ArtifactsReadEverywhere
                | Self::ArtifactsChangeEverywhere
                | Self::WorkspaceReadEverywhere
                | Self::WorkspaceChangeEverywhere
                | Self::DevicesReadEverywhere
                | Self::DevicesChangeEverywhere
                | Self::TerminalsReadEverywhere
                | Self::TerminalsChangeEverywhere
                | Self::SharingReadEverywhere
                | Self::SharingChangeEverywhere
                | Self::VoiceReadEverywhere
                | Self::VoiceChangeEverywhere
                | Self::UsageReadEverywhere
                | Self::UsageChangeEverywhere
                | Self::AgentsChangeEverywhere
                | Self::ProjectsReadEverywhere
                | Self::ProjectsChangeEverywhere
                | Self::ComputeReadEverywhere
                | Self::ComputeChangeEverywhere
                | Self::Everything
        )
    }
}
