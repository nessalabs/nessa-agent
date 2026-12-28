use super::creating::reply_styles::ReplyStyleStore;
use super::creating::step_agents::{StartableAgents, StepAgentStore};
use super::moving::channels::{ChannelFolders, ChannelStore};
use super::moving::group_owners::ChannelWorkStores;
use super::reviewing::project_rules::DecisionHelperHook;
use super::sending::host_notes::HostNoteGate;
use super::sending::project_notices::ProjectNoticeStore;
use super::sending::resumption::FailureBackoff;
use super::sending::scheduled_messages::ScheduledMessageStore;
use super::sending::thread_reports::ThreadReportStore;
use super::sharing::principals::PrincipalAdmission;
use super::tools::browser_act::EffectLink;
use super::OpenPreparation;
use crate::application::agent_profiles::TeamProfiles;
use crate::application::background_tasks::{
    BackgroundCallMatcher, BackgroundRunner, BackgroundStore,
};
use crate::application::drive_tools::DriveTools;
use crate::application::mcp_apps::McpAppPorts;
use crate::application::sign_in_reports::AgentSignInReports;
use crate::application::usage_limit_policy::UsageLimitPreferencePolicyEvaluator;
use crate::application::{
    AgentToolAudit, AppHoldings, BrowserAudit, BrowserPolicyEvaluator, BrowserReadBridge,
    ChangesAudit, CompanionViews, ConnectorUseAudit, DirectoryAccess, DirectoryFiles, FarFolders,
    FolderFiles, IssueShareAdmission, LentToolNames, NamedFileNudgeAudit, OrgLinkStore,
    ResourceShares, SettingsAudit, SetupSteps, ShareGrants, UnfinishedTurns, VoiceLeaseAuthority,
    WindowControlAudit,
};
use nessa_agent_ports::agent_execution::commands::CreationStorage;
use nessa_agent_ports::agent_execution::permissions::PermissionRules;
use nessa_auth::application::app_credential::AppReaches;
use nessa_auth::application::credential_admin::AuthRevisionSource;
use nessa_auth::application::group_admin::GroupClosureReader;
use nessa_auth::application::pairing::CredentialDeviceSource;
use nessa_auth::application::ports::RegistryFence;
use nessa_auth::application::resource_shares::ShareRows;
use nessa_changes::application::ChangesService;
use nessa_projection::McpToolUis;
use nessa_session_view::fence_capture::FenceCapture;
use nessa_timer::Timer;
use std::sync::Arc;

pub struct SharedUseWiring {
    pub fence: Arc<dyn RegistryFence>,
    pub revisions: Arc<dyn AuthRevisionSource>,
    pub rows: Arc<dyn ShareRows>,
}

pub struct BrowserReadsWiring {
    pub bridge: Arc<dyn BrowserReadBridge>,
    pub audit: Arc<dyn BrowserAudit>,
    pub policy: Arc<dyn BrowserPolicyEvaluator>,
    pub gateway_local: bool,
}

pub struct BrowserActsWiring {
    pub policy: Arc<dyn BrowserPolicyEvaluator>,
    pub rules: Arc<dyn PermissionRules>,
    pub audit: Arc<dyn BrowserAudit>,
    pub link: Arc<dyn EffectLink>,
}

pub struct ChannelsWiring {
    pub store: Arc<dyn ChannelStore>,
    pub folders: Arc<dyn ChannelFolders>,
}

pub struct BackgroundTasksWiring {
    pub store: Arc<dyn BackgroundStore>,
    pub runner: Arc<dyn BackgroundRunner>,
    pub matcher: Arc<dyn BackgroundCallMatcher>,
    pub timer: Arc<dyn Timer>,
}

pub struct UnfinishedTurnsWiring {
    pub marks: Arc<dyn UnfinishedTurns>,
    pub backoff: FailureBackoff,
}

pub struct DirectoryAccessWiring {
    pub access: Arc<DirectoryAccess>,
    pub files: Arc<dyn DirectoryFiles>,
}

#[derive(Default)]
pub struct ConversationWiring {
    pub tool_uis: Option<Arc<dyn McpToolUis>>,
    pub mcp_apps: Option<McpAppPorts>,
    pub telemetry: Option<nessa_telemetry::Telemetry>,
    pub drive_tools: Option<DriveTools>,
    pub directory_access: Option<DirectoryAccessWiring>,
    pub setup_steps: Option<Arc<SetupSteps>>,
    pub permission_rules: Option<Arc<dyn PermissionRules>>,
    pub companion_views: Option<Arc<dyn CompanionViews>>,
    pub lent_tools: Option<Arc<dyn LentToolNames>>,
    pub before_open: Option<Arc<dyn OpenPreparation>>,
    pub reply_styles: Option<Arc<dyn ReplyStyleStore>>,
    pub step_agents: Option<Arc<dyn StepAgentStore>>,
    pub startable_agents: Option<Arc<dyn StartableAgents>>,
    pub thread_reports: Option<Arc<dyn ThreadReportStore>>,
    pub project_notices: Option<Arc<dyn ProjectNoticeStore>>,
    pub background_tasks: Option<BackgroundTasksWiring>,
    pub scheduled_messages: Option<Arc<dyn ScheduledMessageStore>>,
    pub credential_devices: Option<Arc<dyn CredentialDeviceSource>>,
    pub sign_in_reports: Option<Arc<dyn AgentSignInReports>>,
    pub usage_limit_preference_policy: Option<Arc<dyn UsageLimitPreferencePolicyEvaluator>>,
    pub commands: Option<Arc<dyn CreationStorage>>,
    pub note_authors: Option<Arc<dyn ShareGrants>>,
    pub note_gate: Option<Arc<dyn HostNoteGate>>,
    pub unfinished_turns: Option<UnfinishedTurnsWiring>,
    pub named_file_nudges: Option<Arc<dyn NamedFileNudgeAudit>>,
    pub agent_tool_audit: Option<Arc<dyn AgentToolAudit>>,
    pub window_control_audit: Option<Arc<dyn WindowControlAudit>>,
    pub browser_reads: Option<BrowserReadsWiring>,
    pub browser_acts: Option<BrowserActsWiring>,
    pub app_holdings: Option<Arc<dyn AppHoldings>>,
    pub far_folders: Option<Arc<dyn FarFolders>>,
    pub voice_lease_authority: Option<Arc<dyn VoiceLeaseAuthority>>,
    pub decision_helper_hook: Option<Arc<dyn DecisionHelperHook>>,
    pub connector_use_audit: Option<Arc<dyn ConnectorUseAudit>>,
    pub team_profiles: Option<TeamProfiles>,
    pub resource_shares: Option<Arc<dyn ResourceShares>>,
    pub org_links: Option<Arc<dyn OrgLinkStore>>,
    pub issue_shares: Option<Arc<dyn IssueShareAdmission>>,
    pub shared_use: Option<SharedUseWiring>,
    pub principal_admission: Option<Arc<dyn PrincipalAdmission>>,
    pub settings_audit: Option<Arc<dyn SettingsAudit>>,
    pub channels: Option<ChannelsWiring>,
    pub group_closure: Option<Arc<dyn GroupClosureReader>>,
    pub app_reaches: Option<Arc<dyn AppReaches>>,
    pub channel_work: Option<ChannelWorkStores>,
    pub fence_capture: Option<Arc<dyn FenceCapture>>,
    pub changes: Option<Arc<ChangesService>>,
    pub changes_audit: Option<Arc<dyn ChangesAudit>>,
    pub folder_files: Option<Arc<dyn FolderFiles>>,
}
