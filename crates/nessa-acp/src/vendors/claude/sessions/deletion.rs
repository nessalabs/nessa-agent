//! What deleting a session means for Claude.
//!
//! Claude's ACP adapter (`@agentclientprotocol/claude-agent-acp` 0.76)
//! advertises `sessionCapabilities.delete`, and on `session/delete` tears down
//! any live query for the session and then deletes the Claude Code session
//! file. A successful answer is therefore reported as
//! [`ProviderSessionDeletion::Deleted`]. The exchange itself is the shared ACP
//! one.
#[cfg(all(test, unix))]
mod tests {
    use super::super::profile::ClaudeProfile;
    use crate::sessions::{
        deletion::{self as acp_deletion, DeletionCleanups},
        AcpConfig,
    };
    use nessa_agent_domain::agent_execution::permissions::PermissionOfferPolicy;
    use nessa_agent_ports::agent_execution::agents::AgentError;
    use nessa_agent_ports::agent_execution::providers::ExecutableUseSnapshot;
    use std::{
        collections::BTreeMap,
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        },
        time::Duration,
    };

    /// ADR 221: a deletion is counted before its process is launched, so there
    /// is no moment with a process and nothing outstanding.
    #[tokio::test]
    async fn a_deletion_is_counted_before_its_process_is_launched() {
        let root = tempfile::tempdir().unwrap();
        let config = AcpConfig {
            executable: ExecutableUseSnapshot::unmanaged(root.path().join("unused-test-runtime")),
            arguments: Vec::new(),
            staged_runtime_arguments: Vec::new(),
            environment: BTreeMap::new(),
            runtime_environment: BTreeMap::new(),
            credential_environment: BTreeMap::new(),
            open_credentials: Default::default(),
            provider_settings: Default::default(),
            workspace: root.path().to_owned(),
            tools_enabled: false,
            mcp_servers: crate::sessions::McpServerList::none(),
            stand_ins: crate::sessions::StandInSessions::none(),
            permissions: PermissionOfferPolicy::once_only(),
            refusal:
                nessa_agent_ports::agent_execution::permissions::ConfiguredRefusal::continue_turn(),
            permission_deadlines:
                nessa_agent_domain::agent_execution::permissions::PermissionDeadlinePolicy::standard(
                ),
            launch_timeout: Duration::from_secs(1),
            startup_timeout: Duration::from_secs(1),
            execution_timeout: None,
            shutdown_grace: Duration::from_millis(10),
            kill_timeout: Duration::from_secs(1),
            event_capacity: 1,
            max_frame_bytes: 1024,
            max_incoming_frame_bytes: 1024,
            images: None,
            clock: Arc::new(nessa_agent_ports::clock::RuntimeClock::new()),
            workspace_paths: Arc::new(crate::workspace_paths::FilesystemPaths),
            permission_rules: std::sync::Arc::new(
                nessa_agent_ports::agent_execution::permissions::IdlePermissionRules,
            ),
            review_notices: std::sync::Arc::new(
                nessa_agent_ports::agent_execution::permissions::IdleReviewNotices,
            ),
        };
        let cleanups = DeletionCleanups::default();
        let counted_at_launch = Arc::new(AtomicBool::new(false));
        let factory = {
            let cleanups = cleanups.clone();
            let counted_at_launch = counted_at_launch.clone();
            Arc::new(move |_: &[(String, String)]| {
                counted_at_launch.store(cleanups.outstanding(), Ordering::SeqCst);
                Err(AgentError::Transport("no process in this test".into()).into())
            }) as crate::sessions::binding::ProcessFactory
        };
        let session =
            nessa_agent_domain::agent_execution::sessions::ExecutionSessionId::new("session-1")
                .unwrap();
        let answer = acp_deletion::delete_session(
            factory,
            config,
            &ClaudeProfile::new(
                None,
                nessa_agent_ports::agent_execution::providers::ApprovalMode::Ask,
                None,
            ),
            &session,
            &cleanups,
        )
        .await;
        assert!(answer.is_err());
        assert!(
            counted_at_launch.load(Ordering::SeqCst),
            "counted before launch"
        );
        assert!(
            !cleanups.outstanding(),
            "nothing retained, nothing outstanding"
        );
    }
}
