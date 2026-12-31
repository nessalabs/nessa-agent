//! What an app may be allowed to do, generated from
//! `protocol/product/manifest.json`. Do not edit.

/// What a right is about.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum AppRightGroup {
    /// `sessions`
    Sessions,
    /// `issues`
    Issues,
    /// `artifacts`
    Artifacts,
    /// `records`
    Records,
    /// `window`
    Window,
    /// `machines`
    Machines,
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
    /// `simulators`
    Simulators,
    /// `workflows`
    Workflows,
    /// `messages`
    Messages,
}

impl AppRightGroup {
    /// The name the manifest declares.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sessions => "sessions",
            Self::Issues => "issues",
            Self::Artifacts => "artifacts",
            Self::Records => "records",
            Self::Window => "window",
            Self::Machines => "machines",
            Self::Terminals => "terminals",
            Self::Sharing => "sharing",
            Self::Voice => "voice",
            Self::Usage => "usage",
            Self::Agents => "agents",
            Self::Projects => "projects",
            Self::Compute => "compute",
            Self::Simulators => "simulators",
            Self::Workflows => "workflows",
            Self::Messages => "messages",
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
    /// `sessions.read`
    SessionsRead,
    /// `sessions.change`
    SessionsChange,
    /// `sessions.read.everywhere`
    SessionsReadEverywhere,
    /// `sessions.change.everywhere`
    SessionsChangeEverywhere,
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
    /// `window.change`
    WindowChange,
    /// `window.read.everywhere`
    WindowReadEverywhere,
    /// `window.change.everywhere`
    WindowChangeEverywhere,
    /// `machines.read.everywhere`
    MachinesReadEverywhere,
    /// `machines.change.everywhere`
    MachinesChangeEverywhere,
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
    /// `simulators.read.everywhere`
    SimulatorsReadEverywhere,
    /// `simulators.change.everywhere`
    SimulatorsChangeEverywhere,
    /// `workflows.read.everywhere`
    WorkflowsReadEverywhere,
    /// `workflows.change.everywhere`
    WorkflowsChangeEverywhere,
    /// `messages.read.everywhere`
    MessagesReadEverywhere,
    /// `everything`
    Everything,
}

impl PluginRight {
    /// Every right, in manifest order.
    pub const ALL: [Self; 43] = [
        Self::SessionsRead,
        Self::SessionsChange,
        Self::SessionsReadEverywhere,
        Self::SessionsChangeEverywhere,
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
        Self::WindowChange,
        Self::WindowReadEverywhere,
        Self::WindowChangeEverywhere,
        Self::MachinesReadEverywhere,
        Self::MachinesChangeEverywhere,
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
        Self::SimulatorsReadEverywhere,
        Self::SimulatorsChangeEverywhere,
        Self::WorkflowsReadEverywhere,
        Self::WorkflowsChangeEverywhere,
        Self::MessagesReadEverywhere,
        Self::Everything,
    ];

    /// The right spelled `name`, or `None` when there is no such right.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|right| right.as_str() == name)
    }

    /// The right as a package asks for it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SessionsRead => "sessions.read",
            Self::SessionsChange => "sessions.change",
            Self::SessionsReadEverywhere => "sessions.read.everywhere",
            Self::SessionsChangeEverywhere => "sessions.change.everywhere",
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
            Self::WindowChange => "window.change",
            Self::WindowReadEverywhere => "window.read.everywhere",
            Self::WindowChangeEverywhere => "window.change.everywhere",
            Self::MachinesReadEverywhere => "machines.read.everywhere",
            Self::MachinesChangeEverywhere => "machines.change.everywhere",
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
            Self::SimulatorsReadEverywhere => "simulators.read.everywhere",
            Self::SimulatorsChangeEverywhere => "simulators.change.everywhere",
            Self::WorkflowsReadEverywhere => "workflows.read.everywhere",
            Self::WorkflowsChangeEverywhere => "workflows.change.everywhere",
            Self::MessagesReadEverywhere => "messages.read.everywhere",
            Self::Everything => "everything",
        }
    }

    /// The one part of Nessa the right names, or `None` for the right to
    /// everything, which names none and includes them all.
    pub const fn covers(self) -> Option<AppMethodRight> {
        match self {
            Self::SessionsRead => Some(AppMethodRight {
                group: AppRightGroup::Sessions,
                access: AppRightAccess::Read,
                reach: AppRightReach::Own,
            }),
            Self::SessionsChange => Some(AppMethodRight {
                group: AppRightGroup::Sessions,
                access: AppRightAccess::Change,
                reach: AppRightReach::Own,
            }),
            Self::SessionsReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Sessions,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::SessionsChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Sessions,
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
            Self::WindowChange => Some(AppMethodRight {
                group: AppRightGroup::Window,
                access: AppRightAccess::Change,
                reach: AppRightReach::Own,
            }),
            Self::WindowReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Window,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::WindowChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Window,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::MachinesReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Machines,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::MachinesChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Machines,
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
            Self::SimulatorsReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Simulators,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::SimulatorsChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Simulators,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::WorkflowsReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Workflows,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::WorkflowsChangeEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Workflows,
                access: AppRightAccess::Change,
                reach: AppRightReach::Everywhere,
            }),
            Self::MessagesReadEverywhere => Some(AppMethodRight {
                group: AppRightGroup::Messages,
                access: AppRightAccess::Read,
                reach: AppRightReach::Everywhere,
            }),
            Self::Everything => None,
        }
    }

    /// Every right this one gives, itself among them: to change is to read,
    /// and everywhere is the app's own too.
    pub const fn included(self) -> &'static [Self] {
        match self {
            Self::SessionsRead => &[Self::SessionsRead],
            Self::SessionsChange => &[Self::SessionsRead, Self::SessionsChange],
            Self::SessionsReadEverywhere => &[Self::SessionsRead, Self::SessionsReadEverywhere],
            Self::SessionsChangeEverywhere => &[
                Self::SessionsRead,
                Self::SessionsChange,
                Self::SessionsReadEverywhere,
                Self::SessionsChangeEverywhere,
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
            Self::WindowChange => &[Self::WindowChange],
            Self::WindowReadEverywhere => &[Self::WindowReadEverywhere],
            Self::WindowChangeEverywhere => &[
                Self::WindowChange,
                Self::WindowReadEverywhere,
                Self::WindowChangeEverywhere,
            ],
            Self::MachinesReadEverywhere => &[Self::MachinesReadEverywhere],
            Self::MachinesChangeEverywhere => {
                &[Self::MachinesReadEverywhere, Self::MachinesChangeEverywhere]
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
            Self::SimulatorsReadEverywhere => &[Self::SimulatorsReadEverywhere],
            Self::SimulatorsChangeEverywhere => &[
                Self::SimulatorsReadEverywhere,
                Self::SimulatorsChangeEverywhere,
            ],
            Self::WorkflowsReadEverywhere => &[Self::WorkflowsReadEverywhere],
            Self::WorkflowsChangeEverywhere => &[
                Self::WorkflowsReadEverywhere,
                Self::WorkflowsChangeEverywhere,
            ],
            Self::MessagesReadEverywhere => &[Self::MessagesReadEverywhere],
            Self::Everything => &[
                Self::SessionsRead,
                Self::SessionsChange,
                Self::SessionsReadEverywhere,
                Self::SessionsChangeEverywhere,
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
                Self::WindowChange,
                Self::WindowReadEverywhere,
                Self::WindowChangeEverywhere,
                Self::MachinesReadEverywhere,
                Self::MachinesChangeEverywhere,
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
                Self::SimulatorsReadEverywhere,
                Self::SimulatorsChangeEverywhere,
                Self::WorkflowsReadEverywhere,
                Self::WorkflowsChangeEverywhere,
                Self::MessagesReadEverywhere,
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
            Self::SessionsReadEverywhere
                | Self::SessionsChangeEverywhere
                | Self::IssuesReadEverywhere
                | Self::IssuesChangeEverywhere
                | Self::ArtifactsReadEverywhere
                | Self::ArtifactsChangeEverywhere
                | Self::WindowReadEverywhere
                | Self::WindowChangeEverywhere
                | Self::MachinesReadEverywhere
                | Self::MachinesChangeEverywhere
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
                | Self::SimulatorsReadEverywhere
                | Self::SimulatorsChangeEverywhere
                | Self::WorkflowsReadEverywhere
                | Self::WorkflowsChangeEverywhere
                | Self::MessagesReadEverywhere
                | Self::Everything
        )
    }
}
