use crate::shapes::PluginRight;

impl From<nessa_types::app_rights::PluginRight> for PluginRight {
    fn from(right: nessa_types::app_rights::PluginRight) -> Self {
        match right {
            nessa_types::app_rights::PluginRight::SessionsRead => Self::SessionsRead,
            nessa_types::app_rights::PluginRight::SessionsChange => Self::SessionsChange,
            nessa_types::app_rights::PluginRight::SessionsReadEverywhere => {
                Self::SessionsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::SessionsChangeEverywhere => {
                Self::SessionsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::IssuesRead => Self::IssuesRead,
            nessa_types::app_rights::PluginRight::IssuesChange => Self::IssuesChange,
            nessa_types::app_rights::PluginRight::IssuesReadEverywhere => {
                Self::IssuesReadEverywhere
            }
            nessa_types::app_rights::PluginRight::IssuesChangeEverywhere => {
                Self::IssuesChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::ArtifactsRead => Self::ArtifactsRead,
            nessa_types::app_rights::PluginRight::ArtifactsChange => Self::ArtifactsChange,
            nessa_types::app_rights::PluginRight::ArtifactsReadEverywhere => {
                Self::ArtifactsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::ArtifactsChangeEverywhere => {
                Self::ArtifactsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::RecordsRead => Self::RecordsRead,
            nessa_types::app_rights::PluginRight::RecordsChange => Self::RecordsChange,
            nessa_types::app_rights::PluginRight::WindowChange => Self::WindowChange,
            nessa_types::app_rights::PluginRight::WindowReadEverywhere => {
                Self::WindowReadEverywhere
            }
            nessa_types::app_rights::PluginRight::WindowChangeEverywhere => {
                Self::WindowChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::MachinesReadEverywhere => {
                Self::MachinesReadEverywhere
            }
            nessa_types::app_rights::PluginRight::MachinesChangeEverywhere => {
                Self::MachinesChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::TerminalsReadEverywhere => {
                Self::TerminalsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::TerminalsChangeEverywhere => {
                Self::TerminalsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::SharingRead => Self::SharingRead,
            nessa_types::app_rights::PluginRight::SharingChange => Self::SharingChange,
            nessa_types::app_rights::PluginRight::SharingReadEverywhere => {
                Self::SharingReadEverywhere
            }
            nessa_types::app_rights::PluginRight::SharingChangeEverywhere => {
                Self::SharingChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::VoiceReadEverywhere => Self::VoiceReadEverywhere,
            nessa_types::app_rights::PluginRight::VoiceChangeEverywhere => {
                Self::VoiceChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::UsageReadEverywhere => Self::UsageReadEverywhere,
            nessa_types::app_rights::PluginRight::UsageChangeEverywhere => {
                Self::UsageChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::AgentsRead => Self::AgentsRead,
            nessa_types::app_rights::PluginRight::AgentsChangeEverywhere => {
                Self::AgentsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::ProjectsRead => Self::ProjectsRead,
            nessa_types::app_rights::PluginRight::ProjectsChange => Self::ProjectsChange,
            nessa_types::app_rights::PluginRight::ProjectsReadEverywhere => {
                Self::ProjectsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::ProjectsChangeEverywhere => {
                Self::ProjectsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::ComputeReadEverywhere => {
                Self::ComputeReadEverywhere
            }
            nessa_types::app_rights::PluginRight::ComputeChangeEverywhere => {
                Self::ComputeChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::SimulatorsReadEverywhere => {
                Self::SimulatorsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::SimulatorsChangeEverywhere => {
                Self::SimulatorsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::WorkflowsReadEverywhere => {
                Self::WorkflowsReadEverywhere
            }
            nessa_types::app_rights::PluginRight::WorkflowsChangeEverywhere => {
                Self::WorkflowsChangeEverywhere
            }
            nessa_types::app_rights::PluginRight::Everything => Self::Everything,
        }
    }
}
impl From<PluginRight> for nessa_types::app_rights::PluginRight {
    fn from(right: PluginRight) -> Self {
        match right {
            PluginRight::SessionsRead => Self::SessionsRead,
            PluginRight::SessionsChange => Self::SessionsChange,
            PluginRight::SessionsReadEverywhere => Self::SessionsReadEverywhere,
            PluginRight::SessionsChangeEverywhere => Self::SessionsChangeEverywhere,
            PluginRight::IssuesRead => Self::IssuesRead,
            PluginRight::IssuesChange => Self::IssuesChange,
            PluginRight::IssuesReadEverywhere => Self::IssuesReadEverywhere,
            PluginRight::IssuesChangeEverywhere => Self::IssuesChangeEverywhere,
            PluginRight::ArtifactsRead => Self::ArtifactsRead,
            PluginRight::ArtifactsChange => Self::ArtifactsChange,
            PluginRight::ArtifactsReadEverywhere => Self::ArtifactsReadEverywhere,
            PluginRight::ArtifactsChangeEverywhere => Self::ArtifactsChangeEverywhere,
            PluginRight::RecordsRead => Self::RecordsRead,
            PluginRight::RecordsChange => Self::RecordsChange,
            PluginRight::WindowChange => Self::WindowChange,
            PluginRight::WindowReadEverywhere => Self::WindowReadEverywhere,
            PluginRight::WindowChangeEverywhere => Self::WindowChangeEverywhere,
            PluginRight::MachinesReadEverywhere => Self::MachinesReadEverywhere,
            PluginRight::MachinesChangeEverywhere => Self::MachinesChangeEverywhere,
            PluginRight::TerminalsReadEverywhere => Self::TerminalsReadEverywhere,
            PluginRight::TerminalsChangeEverywhere => Self::TerminalsChangeEverywhere,
            PluginRight::SharingRead => Self::SharingRead,
            PluginRight::SharingChange => Self::SharingChange,
            PluginRight::SharingReadEverywhere => Self::SharingReadEverywhere,
            PluginRight::SharingChangeEverywhere => Self::SharingChangeEverywhere,
            PluginRight::VoiceReadEverywhere => Self::VoiceReadEverywhere,
            PluginRight::VoiceChangeEverywhere => Self::VoiceChangeEverywhere,
            PluginRight::UsageReadEverywhere => Self::UsageReadEverywhere,
            PluginRight::UsageChangeEverywhere => Self::UsageChangeEverywhere,
            PluginRight::AgentsRead => Self::AgentsRead,
            PluginRight::AgentsChangeEverywhere => Self::AgentsChangeEverywhere,
            PluginRight::ProjectsRead => Self::ProjectsRead,
            PluginRight::ProjectsChange => Self::ProjectsChange,
            PluginRight::ProjectsReadEverywhere => Self::ProjectsReadEverywhere,
            PluginRight::ProjectsChangeEverywhere => Self::ProjectsChangeEverywhere,
            PluginRight::ComputeReadEverywhere => Self::ComputeReadEverywhere,
            PluginRight::ComputeChangeEverywhere => Self::ComputeChangeEverywhere,
            PluginRight::SimulatorsReadEverywhere => Self::SimulatorsReadEverywhere,
            PluginRight::SimulatorsChangeEverywhere => Self::SimulatorsChangeEverywhere,
            PluginRight::WorkflowsReadEverywhere => Self::WorkflowsReadEverywhere,
            PluginRight::WorkflowsChangeEverywhere => Self::WorkflowsChangeEverywhere,
            PluginRight::Everything => Self::Everything,
        }
    }
}
