/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type {
  ArtifactCommentResult,
  ArtifactLinkParams,
  ArtifactPlacement,
  ArtifactsAddCommentParams,
  ArtifactsAddReplyParams,
  ArtifactsAddVersionParams,
  ArtifactsAddVersionResult,
  ArtifactsCreateBlankParams,
  ArtifactsCreateParams,
  ArtifactsCreateResult,
  ArtifactsDeleteParams,
  ArtifactsFollowParams,
  ArtifactsFollowed,
  ArtifactsGetParams,
  ArtifactsGetResult,
  ArtifactsListCommentsParams,
  ArtifactsListParams,
  ArtifactsListRepliesParams,
  ArtifactsListRepliesResult,
  ArtifactsListResult,
  ArtifactsListSessionsParams,
  ArtifactsListSessionsResult,
  ArtifactsListVersionsParams,
  ArtifactsListVersionsResult,
  ArtifactsMarkOpenedParams,
  ArtifactsMarkOpenedResult,
  ArtifactsMoveParams,
  ArtifactsReadParams,
  ArtifactsReadResult,
  ArtifactsRenameParams,
  ArtifactsResolveCommentParams,
  DefinitionChanged,
  DefinitionsAddFoundParams,
  DefinitionsConvertParams,
  DefinitionsConvertResult,
  DefinitionsGetParams,
  DefinitionsGetResult,
  DefinitionsListFoundParams,
  DefinitionsListFoundResult,
  DefinitionsListNumbersParams,
  DefinitionsListNumbersResult,
  DefinitionsListParams,
  DefinitionsListResult,
  DefinitionsListTurnsParams,
  DefinitionsListTurnsResult,
  DefinitionsListVersionsParams,
  DefinitionsListVersionsResult,
  DefinitionsReadFileParams,
  DefinitionsReadFileResult,
  DefinitionsSaveParams,
  DefinitionsSetArchivedParams,
  DefinitionsSetInUseParams,
  DefinitionsSetLookParams,
  FolderChangeResult,
  FoldersCreateParams,
  FoldersDeleteParams,
  FoldersListParams,
  FoldersListResult,
  FoldersMoveParams,
  FoldersRenameParams,
  GithubAddCommentParams,
  GithubAddCommentResult,
  GithubAddReactionParams,
  GithubAddReactionResult,
  GithubConnection,
  GithubCreateIssueParams,
  GithubCreateIssueResult,
  GithubFindPullParams,
  GithubFindPullResult,
  GithubGetDescriptionParams,
  GithubGetDescriptionResult,
  GithubGetFeedParams,
  GithubGetFeedResult,
  GithubGetPullParams,
  GithubGetPullResult,
  GithubListCommentsParams,
  GithubListCommentsResult,
  GithubListIssuesParams,
  GithubListIssuesResult,
  GithubListPullFilesParams,
  GithubListPullFilesResult,
  GithubListRepositoriesResult,
  GithubMergePullParams,
  GithubMergePullResult,
  GithubRemoveReactionParams,
  GithubRemoveReactionResult,
  GithubSetLiveEventsParams,
  IssueProvidersCheckParams,
  IssueProvidersCheckResult,
  IssueProvidersCloseIssueParams,
  IssueProvidersCloseIssueResult,
  IssueSourceResult,
  IssuesAddCommentParams,
  IssuesAddCommentResult,
  IssuesCallSlotParams,
  IssuesCallSlotResult,
  IssuesCloseSlotParams,
  IssuesCreateParams,
  IssuesCreateResult,
  IssuesFollowParams,
  IssuesFollowed,
  IssuesGetGithubParams,
  IssuesGetGithubResult,
  IssuesGetParams,
  IssuesGetResult,
  IssuesGetSourceParams,
  IssuesGetTextParams,
  IssuesGetTextResult,
  IssuesListChildrenParams,
  IssuesListChildrenResult,
  IssuesListParams,
  IssuesListResult,
  IssuesOpenSlotParams,
  IssuesOpenSlotResult,
  IssuesSetExternalLinkParams,
  IssuesSetExternalLinkResult,
  IssuesSetHelperParams,
  IssuesSetHelperResult,
  IssuesSetLeadParams,
  IssuesSetLeadResult,
  IssuesSetSourceParams,
  IssuesSetStatusParams,
  IssuesSetStatusResult,
  IssuesSyncSourceParams,
  IssuesSyncSourceResult,
  IssuesUpdateParams,
  IssuesUpdateResult,
  KeptPagesAddParams,
  KeptPagesFollowParams,
  KeptPagesFollowed,
  KeptPagesRemoveParams,
  LibraryChangeResult,
  McpAppsCallToolParams,
  McpAppsCallToolResult,
  McpAppsGetResourceParams,
  McpAppsGetResourceResult,
  McpAppsReleaseParams,
  McpAppsSendMessageParams,
  McpAppsSendMessageResult,
  McpAppsSetModelContextParams,
  McpServersAuthorizeParams,
  McpServersAuthorizeResult,
  McpServersCheckParams,
  McpServersCheckResult,
  McpServersDeleteParams,
  McpServersListResult,
  McpServersRevokeParams,
  McpServersRevokeResult,
  McpServersSaveParams,
  McpServersWriteResult,
  PluginPackageResult,
  PluginRecord,
  PluginReview,
  PluginsBeginTransferParams,
  PluginsBeginTransferResult,
  PluginsCreateStarterParams,
  PluginsGetCatalogPackageParams,
  PluginsGetPackageParams,
  PluginsGetPermissionsParams,
  PluginsGetPermissionsResult,
  PluginsInstallParams,
  PluginsInstallResult,
  PluginsIssueCredentialParams,
  PluginsIssueCredentialResult,
  PluginsListCatalogResult,
  PluginsListResult,
  PluginsListTrustedResult,
  PluginsReadTransferParams,
  PluginsReadTransferResult,
  PluginsReviewParams,
  PluginsRevokeCredentialsParams,
  PluginsRevokeCredentialsResult,
  PluginsRevokeTrustParams,
  PluginsRevokeTrustResult,
  PluginsSetPermissionParams,
  PluginsSetPermissionResult,
  PluginsSetPinnedParams,
  PluginsSetPinnedResult,
  PluginsSetSourceBlockedParams,
  PluginsSetSourceBlockedResult,
  PluginsSetVersionApprovedParams,
  PluginsSetVersionApprovedResult,
  PluginsStopSessionsParams,
  PluginsStopSessionsResult,
  PluginsUninstallParams,
  PluginsUninstallResult,
  PluginsUpdateParams,
  PluginsUpdateResult,
  PluginsWriteTransferParams,
  PluginsWriteTransferResult,
  RecordsDeleteParams,
  RecordsDeleteResult,
  RecordsFollowParams,
  RecordsGetParams,
  RecordsGetResult,
  RecordsListParams,
  RecordsListResult,
  RecordsSetParams,
  RecordsSetResult,
  WorkflowRun,
  WorkflowRunChangeParams,
  WorkflowRunParams,
  WorkflowRunSummary,
  WorkflowRunsAnswerParams,
  WorkflowRunsFollowListParams,
  WorkflowRunsFollowViewParams,
  WorkflowRunsGetStepParams,
  WorkflowRunsGetStepResult,
  WorkflowRunsListParams,
  WorkflowRunsListResult,
  WorkflowRunsStartParams,
  WorkflowsDeleteParams,
  WorkflowsFollowListParams,
  WorkflowsGetParams,
  WorkflowsGetResult,
  WorkflowsListResult,
  WorkflowsRunScriptParams,
  WorkflowsRunScriptResult,
  WorkflowsSaveParams,
  WorkflowsSaveResult,
} from "./types.js"
import type {
  ArtifactsListCommentsResult,
  EmptyResult,
  SessionMutationResult,
} from "../shared/types.js"

export interface AreaMethods {
  "issueProviders.closeIssue": {
    params: IssueProvidersCloseIssueParams
    result: IssueProvidersCloseIssueResult
    errors: never
  }
  "issueProviders.check": {
    params: IssueProvidersCheckParams
    result: IssueProvidersCheckResult
    errors: "audit_unavailable"
  }
  "artifacts.read": {
    params: ArtifactsReadParams
    result: ArtifactsReadResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "attachment_not_found"
      | "attachment_unavailable"
      | "artifact_not_found"
  }
  "artifacts.get": {
    params: ArtifactsGetParams
    result: ArtifactsGetResult
    errors: "artifact_not_found" | "session_not_found"
  }
  "artifacts.listVersions": {
    params: ArtifactsListVersionsParams
    result: ArtifactsListVersionsResult
    errors: "artifact_not_found" | "session_not_found"
  }
  "artifacts.list": {
    params: ArtifactsListParams
    result: ArtifactsListResult
    errors: never
  }
  "artifacts.markOpened": {
    params: ArtifactsMarkOpenedParams
    result: ArtifactsMarkOpenedResult
    errors: "artifact_not_found" | "session_not_found"
  }
  "artifacts.addVersion": {
    params: Omit<ArtifactsAddVersionParams, "requestId">
    result: ArtifactsAddVersionResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "session_not_found"
      | "capabilities_refused"
      | "quota"
      | "replace_required"
      | "not_a_document"
      | "version_limit_reached"
      | "attachment_not_found"
  }
  "artifacts.create": {
    params: Omit<ArtifactsCreateParams, "requestId">
    result: ArtifactsCreateResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "session_unreadable"
      | "session_setup_changed"
      | "session_limit_reached"
      | "session_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "agent_unsupported"
      | "agent_not_configured"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "agent_startup_deadline"
      | "agent_sign_in_required"
      | "agent_exited"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "sandbox_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "environment_not_configured"
      | "environment_unavailable"
      | "project_not_found"
      | "owner_required"
      | "plugin_limit_reached"
      | "revoked"
      | "submission_unresolved"
      | "replace_required"
      | "version_limit_reached"
      | "artifact_limit_reached"
      | "output_limit_reached"
  }
  "records.list": {
    params: RecordsListParams
    result: RecordsListResult
    errors: "plugin_not_installed"
  }
  "records.follow": {
    params: RecordsFollowParams
    result: EmptyResult
    change: PluginRecord
    errors: "follow_limit_reached"
  }
  "records.get": { params: RecordsGetParams; result: RecordsGetResult; errors: never }
  "records.set": {
    params: RecordsSetParams
    result: RecordsSetResult
    errors: "plugin_not_installed" | "record_limit_reached"
  }
  "records.delete": {
    params: RecordsDeleteParams
    result: RecordsDeleteResult
    errors: "plugin_not_installed" | "audit_unavailable"
  }
  "artifacts.listComments": {
    params: ArtifactsListCommentsParams
    result: ArtifactsListCommentsResult
    errors: "artifact_not_found" | "session_not_found"
  }
  "artifacts.listReplies": {
    params: ArtifactsListRepliesParams
    result: ArtifactsListRepliesResult
    errors: "artifact_not_found" | "session_not_found" | "comment_target_gone"
  }
  "artifacts.addComment": {
    params: Omit<ArtifactsAddCommentParams, "requestId">
    result: ArtifactCommentResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "session_not_found"
      | "capabilities_refused"
      | "comment_target_gone"
      | "quota"
      | "rate_limited"
  }
  "artifacts.addReply": {
    params: Omit<ArtifactsAddReplyParams, "requestId">
    result: ArtifactCommentResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "session_not_found"
      | "capabilities_refused"
      | "comment_target_gone"
      | "quota"
      | "rate_limited"
  }
  "artifacts.resolveComment": {
    params: Omit<ArtifactsResolveCommentParams, "requestId">
    result: ArtifactCommentResult
    requestId: true
    errors:
      | "artifact_not_found"
      | "session_not_found"
      | "capabilities_refused"
      | "comment_target_gone"
      | "rate_limited"
  }
  "mcpApps.callTool": {
    params: Omit<McpAppsCallToolParams, "requestId">
    result: McpAppsCallToolResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "session_unreadable"
      | "session_setup_changed"
      | "session_limit_reached"
      | "session_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "agent_unsupported"
      | "agent_not_configured"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "sandbox_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "environment_not_configured"
      | "environment_unavailable"
      | "mcp_app_unknown"
      | "mcp_server_mismatch"
      | "mcp_cancelled"
      | "mcp_tool_not_for_app"
      | "mcp_request_too_large"
      | "mcp_approval_denied"
      | "mcp_approval_expired"
      | "mcp_server_unavailable"
      | "mcp_timed_out"
      | "mcp_result_too_large"
      | "mcp_unreachable"
      | "mcp_unauthorized"
      | "mcp_insufficient_scope"
      | "mcp_remote_error"
  }
  "mcpApps.getResource": {
    params: Omit<McpAppsGetResourceParams, "requestId">
    result: McpAppsGetResourceResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "session_unreadable"
      | "session_setup_changed"
      | "session_limit_reached"
      | "session_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "agent_unsupported"
      | "agent_not_configured"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "sandbox_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "environment_not_configured"
      | "environment_unavailable"
      | "mcp_app_unknown"
      | "mcp_server_mismatch"
      | "mcp_cancelled"
      | "mcp_server_unavailable"
      | "mcp_timed_out"
      | "mcp_result_too_large"
      | "mcp_unreachable"
      | "mcp_unauthorized"
      | "mcp_insufficient_scope"
      | "mcp_remote_error"
  }
  "mcpApps.release": {
    params: Omit<McpAppsReleaseParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors: "session_not_found" | "session_deleted" | "session_setup_changed"
  }
  "mcpApps.sendMessage": {
    params: Omit<McpAppsSendMessageParams, "requestId">
    result: McpAppsSendMessageResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "session_unreadable"
      | "session_setup_changed"
      | "session_limit_reached"
      | "session_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "agent_unsupported"
      | "agent_not_configured"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "sandbox_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "environment_not_configured"
      | "environment_unavailable"
      | "mcp_app_unknown"
      | "mcp_server_mismatch"
      | "mcp_cancelled"
      | "mcp_request_too_large"
      | "mcp_approval_denied"
      | "mcp_approval_expired"
      | "turn_running"
      | "submission_unresolved"
      | "approval_mode_not_applied"
      | "model_change_uncertain"
      | "agent_exited"
      | "context_not_restored"
      | "profile_required"
      | "profile_not_usable"
      | "model_account_missing"
      | "plugin_limit_reached"
      | "revoked"
  }
  "mcpApps.setModelContext": {
    params: Omit<McpAppsSetModelContextParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "session_unreadable"
      | "session_setup_changed"
      | "session_limit_reached"
      | "session_closed"
      | "audit_unavailable"
      | "approval_mode_uncertain"
      | "agent_unsupported"
      | "agent_not_configured"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "sandbox_unavailable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "environment_not_configured"
      | "environment_unavailable"
      | "mcp_app_unknown"
      | "mcp_server_mismatch"
      | "mcp_cancelled"
      | "mcp_request_too_large"
  }
  "mcpServers.list": {
    params: Record<string, never>
    result: McpServersListResult
    errors: "mcp_config_invalid" | "mcp_config_too_large" | "mcp_config_unavailable"
  }
  "mcpServers.save": {
    params: McpServersSaveParams
    result: McpServersWriteResult
    errors:
      | "mcp_server_invalid"
      | "mcp_server_reserved_name"
      | "mcp_server_not_found"
      | "mcp_config_moved"
      | "mcp_config_invalid"
      | "mcp_config_too_large"
      | "mcp_config_unavailable"
      | "audit_unavailable"
      | "mcp_server_stopping"
      | "mcp_server_authorization_held"
  }
  "mcpServers.delete": {
    params: McpServersDeleteParams
    result: McpServersWriteResult
    errors:
      | "mcp_server_reserved_name"
      | "mcp_server_not_found"
      | "mcp_config_moved"
      | "mcp_config_invalid"
      | "mcp_config_too_large"
      | "mcp_config_unavailable"
      | "audit_unavailable"
      | "mcp_server_stopping"
      | "mcp_server_authorization_held"
  }
  "mcpServers.check": {
    params: McpServersCheckParams
    result: McpServersCheckResult
    errors:
      | "mcp_server_invalid"
      | "mcp_server_reserved_name"
      | "mcp_server_not_found"
      | "mcp_config_invalid"
      | "mcp_config_too_large"
      | "mcp_config_unavailable"
      | "audit_unavailable"
      | "mcp_server_stopping"
      | "mcp_server_start_failed"
      | "mcp_server_timed_out"
      | "mcp_server_gone"
      | "mcp_server_malformed"
      | "mcp_server_remote_error"
      | "mcp_server_unreachable"
      | "mcp_server_unauthorized"
      | "mcp_server_insufficient_scope"
      | "mcp_server_connection_collision"
  }
  "mcpServers.authorize": {
    params: McpServersAuthorizeParams
    result: McpServersAuthorizeResult
    errors:
      | "mcp_server_not_found"
      | "mcp_config_moved"
      | "mcp_config_invalid"
      | "mcp_config_too_large"
      | "mcp_config_unavailable"
      | "audit_unavailable"
      | "mcp_server_registration_unsupported"
      | "mcp_server_discovery_failed"
      | "mcp_server_authorization_incomplete"
  }
  "mcpServers.revoke": {
    params: McpServersRevokeParams
    result: McpServersRevokeResult
    errors:
      | "mcp_server_not_found"
      | "mcp_config_moved"
      | "mcp_config_invalid"
      | "mcp_config_too_large"
      | "mcp_config_unavailable"
  }
  "plugins.listTrusted": {
    params: Record<string, never>
    result: PluginsListTrustedResult
    errors: never
  }
  "plugins.revokeTrust": {
    params: Omit<PluginsRevokeTrustParams, "requestId">
    result: PluginsRevokeTrustResult
    requestId: true
    errors: never
  }
  "plugins.createStarter": {
    params: PluginsCreateStarterParams
    result: PluginPackageResult
    errors:
      | "plugin_package_invalid"
      | "plugin_package_too_large"
      | "plugin_transfer_not_found"
      | "plugin_transfer_limit_reached"
  }
  "plugins.review": {
    params: PluginsReviewParams
    result: PluginReview
    errors:
      "plugin_package_invalid" | "plugin_package_too_large" | "plugin_transfer_not_found"
  }
  "plugins.install": {
    params: Omit<PluginsInstallParams, "requestId">
    result: PluginsInstallResult
    requestId: true
    errors:
      | "plugin_package_invalid"
      | "plugin_package_too_large"
      | "plugin_transfer_not_found"
      | "plugin_review_stale"
      | "plugin_blocked"
      | "plugin_exists"
      | "plugin_limit_reached"
      | "plugin_not_installed"
      | "audit_unavailable"
  }
  "plugins.update": {
    params: Omit<PluginsUpdateParams, "requestId">
    result: PluginsUpdateResult
    requestId: true
    errors:
      | "plugin_package_invalid"
      | "plugin_package_too_large"
      | "plugin_transfer_not_found"
      | "plugin_review_stale"
      | "plugin_blocked"
      | "plugin_limit_reached"
      | "plugin_not_installed"
      | "audit_unavailable"
      | "plugin_credential_conflict"
  }
  "plugins.list": {
    params: Record<string, never>
    result: PluginsListResult
    errors: never
  }
  "plugins.getPackage": {
    params: PluginsGetPackageParams
    result: PluginPackageResult
    errors:
      | "plugin_not_installed"
      | "plugin_package_invalid"
      | "plugin_package_too_large"
      | "plugin_transfer_limit_reached"
  }
  "plugins.listCatalog": {
    params: Record<string, never>
    result: PluginsListCatalogResult
    errors: never
  }
  "plugins.getCatalogPackage": {
    params: PluginsGetCatalogPackageParams
    result: PluginPackageResult
    errors:
      | "plugin_not_installed"
      | "plugin_package_invalid"
      | "plugin_package_too_large"
      | "plugin_transfer_limit_reached"
  }
  "plugins.uninstall": {
    params: Omit<PluginsUninstallParams, "requestId">
    result: PluginsUninstallResult
    requestId: true
    errors: "plugin_not_installed" | "audit_unavailable" | "plugin_credential_conflict"
  }
  "plugins.setVersionApproved": {
    params: Omit<PluginsSetVersionApprovedParams, "requestId">
    result: PluginsSetVersionApprovedResult
    requestId: true
    errors:
      | "plugin_package_invalid"
      | "plugin_package_too_large"
      | "plugin_transfer_not_found"
      | "plugin_review_stale"
      | "plugin_source_missing"
      | "plugin_rule_limit_reached"
      | "audit_unavailable"
  }
  "plugins.setSourceBlocked": {
    params: Omit<PluginsSetSourceBlockedParams, "requestId">
    result: PluginsSetSourceBlockedResult
    requestId: true
    errors:
      "plugin_rule_limit_reached" | "audit_unavailable" | "plugin_credential_conflict"
  }
  "plugins.setPinned": {
    params: Omit<PluginsSetPinnedParams, "requestId">
    result: PluginsSetPinnedResult
    requestId: true
    errors: "plugin_not_installed" | "audit_unavailable"
  }
  "plugins.getPermissions": {
    params: PluginsGetPermissionsParams
    result: PluginsGetPermissionsResult
    errors: "plugin_not_installed"
  }
  "plugins.setPermission": {
    params: Omit<PluginsSetPermissionParams, "requestId">
    result: PluginsSetPermissionResult
    requestId: true
    errors:
      | "plugin_not_installed"
      | "plugin_permission_not_requested"
      | "audit_unavailable"
      | "plugin_credential_conflict"
  }
  "plugins.issueCredential": {
    params: Omit<PluginsIssueCredentialParams, "requestId">
    result: PluginsIssueCredentialResult
    requestId: true
    errors:
      | "plugin_not_installed"
      | "plugin_blocked"
      | "plugin_review_stale"
      | "plugin_requests_nothing"
      | "audit_unavailable"
      | "plugin_credential_conflict"
  }
  "plugins.revokeCredentials": {
    params: Omit<PluginsRevokeCredentialsParams, "requestId">
    result: PluginsRevokeCredentialsResult
    requestId: true
    errors: "audit_unavailable" | "plugin_credential_conflict"
  }
  "plugins.stopSessions": {
    params: Omit<PluginsStopSessionsParams, "requestId">
    result: PluginsStopSessionsResult
    requestId: true
    errors: "plugin_not_installed" | "audit_unavailable"
  }
  "plugins.beginTransfer": {
    params: PluginsBeginTransferParams
    result: PluginsBeginTransferResult
    errors: "plugin_transfer_limit_reached" | "plugin_package_too_large"
  }
  "plugins.writeTransfer": {
    params: PluginsWriteTransferParams
    result: PluginsWriteTransferResult
    errors: "plugin_transfer_not_found" | "plugin_transfer_mismatch"
  }
  "plugins.readTransfer": {
    params: PluginsReadTransferParams
    result: PluginsReadTransferResult
    errors: "plugin_transfer_not_found"
  }
  "github.setLiveEvents": {
    params: GithubSetLiveEventsParams
    result: GithubConnection
    errors: "vault_locked" | "github_live_unavailable" | "github_live_limit_reached"
  }
  "github.getStatus": {
    params: Record<string, never>
    result: GithubConnection
    errors: "vault_locked" | "github_live_unavailable"
  }
  "github.connect": {
    params: Record<string, never>
    result: GithubConnection
    errors:
      | "vault_locked"
      | "github_unreachable"
      | "github_rejected"
      | "audit_unavailable"
      | "github_live_unavailable"
  }
  "github.cancelConnect": {
    params: Record<string, never>
    result: GithubConnection
    errors: "vault_locked" | "audit_unavailable" | "github_live_unavailable"
  }
  "github.disconnect": {
    params: Record<string, never>
    result: GithubConnection
    errors: "vault_locked" | "audit_unavailable" | "github_live_unavailable"
  }
  "github.listRepositories": {
    params: Record<string, never>
    result: GithubListRepositoriesResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.getFeed": {
    params: GithubGetFeedParams
    result: GithubGetFeedResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.listIssues": {
    params: GithubListIssuesParams
    result: GithubListIssuesResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.getDescription": {
    params: GithubGetDescriptionParams
    result: GithubGetDescriptionResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.findPull": {
    params: GithubFindPullParams
    result: GithubFindPullResult
    errors:
      | "vault_locked"
      | "github_not_connected"
      | "github_not_found"
      | "github_rejected"
      | "github_unreachable"
  }
  "github.getPull": {
    params: GithubGetPullParams
    result: GithubGetPullResult
    errors:
      | "vault_locked"
      | "github_not_connected"
      | "github_not_found"
      | "github_rejected"
      | "github_unreachable"
  }
  "github.listPullFiles": {
    params: GithubListPullFilesParams
    result: GithubListPullFilesResult
    errors:
      | "vault_locked"
      | "github_not_connected"
      | "github_not_found"
      | "github_rejected"
      | "github_unreachable"
  }
  "github.mergePull": {
    params: Omit<GithubMergePullParams, "requestId">
    result: GithubMergePullResult
    requestId: true
    errors:
      | "vault_locked"
      | "github_not_connected"
      | "github_not_found"
      | "github_rejected"
      | "github_unreachable"
      | "github_head_moved"
      | "github_not_mergeable"
      | "audit_unavailable"
  }
  "github.createIssue": {
    params: Omit<GithubCreateIssueParams, "requestId">
    result: GithubCreateIssueResult
    requestId: true
    errors:
      | "vault_locked"
      | "github_not_connected"
      | "github_not_found"
      | "github_rejected"
      | "github_unreachable"
      | "audit_unavailable"
  }
  "github.listComments": {
    params: GithubListCommentsParams
    result: GithubListCommentsResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.addComment": {
    params: GithubAddCommentParams
    result: GithubAddCommentResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.addReaction": {
    params: GithubAddReactionParams
    result: GithubAddReactionResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "github.removeReaction": {
    params: GithubRemoveReactionParams
    result: GithubRemoveReactionResult
    errors: "vault_locked" | "github_not_connected" | "github_unreachable"
  }
  "issues.create": {
    params: Omit<IssuesCreateParams, "requestId">
    result: IssuesCreateResult
    requestId: true
    errors:
      | "issue_not_found"
      | "issue_parent_too_deep"
      | "issue_parent_other_project"
      | "project_issues_external"
      | "issue_link_limit_reached"
      | "session_not_found"
      | "session_not_started"
  }
  "issues.list": { params: IssuesListParams; result: IssuesListResult; errors: never }
  "issues.get": {
    params: IssuesGetParams
    result: IssuesGetResult
    errors: "issue_not_found"
  }
  "issues.openSlot": {
    params: IssuesOpenSlotParams
    result: IssuesOpenSlotResult
    errors:
      | "issue_not_found"
      | "issue_slot_closed"
      | "issue_slot_limit_reached"
      | "issue_source_unreachable"
  }
  "issues.callSlot": {
    params: IssuesCallSlotParams
    result: IssuesCallSlotResult
    errors: "issue_not_found" | "issue_slot_closed" | "issue_source_unreachable"
  }
  "issues.closeSlot": {
    params: IssuesCloseSlotParams
    result: EmptyResult
    errors: never
  }
  "issues.getText": {
    params: IssuesGetTextParams
    result: IssuesGetTextResult
    errors: "issue_not_found"
  }
  "issues.update": {
    params: IssuesUpdateParams
    result: IssuesUpdateResult
    errors:
      | "issue_not_found"
      | "issue_unchanged"
      | "issue_mirror_field"
      | "issue_own_parent"
      | "issue_parent_cycle"
      | "issue_parent_too_deep"
      | "issue_parent_other_project"
      | "project_issues_external"
  }
  "issues.setStatus": {
    params: IssuesSetStatusParams
    result: IssuesSetStatusResult
    errors: "issue_not_found" | "issue_status_move"
  }
  "issues.setLead": {
    params: IssuesSetLeadParams
    result: IssuesSetLeadResult
    errors:
      | "issue_not_found"
      | "issue_closed"
      | "already_linked"
      | "not_linked"
      | "session_not_found"
      | "session_not_started"
  }
  "issues.setHelper": {
    params: IssuesSetHelperParams
    result: IssuesSetHelperResult
    errors:
      | "issue_not_found"
      | "issue_closed"
      | "already_linked"
      | "not_linked"
      | "issue_helper_limit_reached"
      | "session_not_found"
  }
  "issues.addComment": {
    params: Omit<IssuesAddCommentParams, "requestId">
    result: IssuesAddCommentResult
    requestId: true
    errors: "issue_not_found"
  }
  "issues.setExternalLink": {
    params: IssuesSetExternalLinkParams
    result: IssuesSetExternalLinkResult
    errors:
      | "issue_not_found"
      | "already_linked"
      | "not_linked"
      | "issue_link_limit_reached"
      | "issue_mirror_field"
  }
  "issues.getSource": {
    params: IssuesGetSourceParams
    result: IssueSourceResult
    errors: never
  }
  "issues.setSource": {
    params: IssuesSetSourceParams
    result: IssueSourceResult
    errors:
      | "issue_source_not_connected"
      | "issue_source_not_found"
      | "issue_source_unauthorized"
      | "issue_source_unreachable"
  }
  "issues.syncSource": {
    params: IssuesSyncSourceParams
    result: IssuesSyncSourceResult
    errors: "project_issues_not_external" | "issue_source_pending"
  }
  "issues.getGithub": {
    params: IssuesGetGithubParams
    result: IssuesGetGithubResult
    errors:
      | "issue_not_found"
      | "issue_source_not_connected"
      | "issue_source_unauthorized"
      | "issue_source_unreachable"
      | "issue_source_rate_limited"
  }
  "issues.follow": {
    params: IssuesFollowParams
    result: EmptyResult
    change: IssuesFollowed
    errors: "follow_limit_reached" | "issue_not_permitted"
  }
  "issues.listChildren": {
    params: IssuesListChildrenParams
    result: IssuesListChildrenResult
    errors: "issue_not_found"
  }
  "artifacts.createBlank": {
    params: Omit<ArtifactsCreateBlankParams, "requestId">
    result: ArtifactPlacement
    requestId: true
    errors:
      | "artifact_not_found"
      | "folder_not_found"
      | "project_not_found"
      | "different_owner"
      | "artifact_storage_full"
  }
  "artifacts.rename": {
    params: Omit<ArtifactsRenameParams, "requestId">
    result: ArtifactPlacement
    requestId: true
    errors: "artifact_not_found" | "type_changed"
  }
  "artifacts.move": {
    params: Omit<ArtifactsMoveParams, "requestId">
    result: ArtifactPlacement
    requestId: true
    errors:
      "artifact_not_found" | "folder_not_found" | "project_not_found" | "different_owner"
  }
  "artifacts.delete": {
    params: Omit<ArtifactsDeleteParams, "requestId">
    result: LibraryChangeResult
    requestId: true
    errors: "artifact_not_found"
  }
  "artifacts.listSessions": {
    params: ArtifactsListSessionsParams
    result: ArtifactsListSessionsResult
    errors: "artifact_not_found"
  }
  "artifacts.linkSession": {
    params: Omit<ArtifactLinkParams, "requestId">
    result: LibraryChangeResult
    requestId: true
    errors: "artifact_not_found" | "session_not_found" | "link_limit_reached"
  }
  "artifacts.unlinkSession": {
    params: Omit<ArtifactLinkParams, "requestId">
    result: LibraryChangeResult
    requestId: true
    errors: "artifact_not_found" | "session_not_found"
  }
  "artifacts.follow": {
    params: ArtifactsFollowParams
    result: EmptyResult
    change: ArtifactsFollowed
    errors: "follow_limit_reached" | "artifact_not_found"
  }
  "keptPages.add": {
    params: Omit<KeptPagesAddParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "artifact_not_found" | "kept_page_limit_reached"
  }
  "keptPages.remove": {
    params: Omit<KeptPagesRemoveParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: never
  }
  "keptPages.follow": {
    params: KeptPagesFollowParams
    result: EmptyResult
    change: KeptPagesFollowed
    errors: "follow_limit_reached"
  }
  "folders.list": { params: FoldersListParams; result: FoldersListResult; errors: never }
  "folders.create": {
    params: Omit<FoldersCreateParams, "requestId">
    result: FolderChangeResult
    requestId: true
    errors:
      | "folder_not_found"
      | "project_not_found"
      | "different_owner"
      | "library_limit_reached"
  }
  "folders.rename": {
    params: Omit<FoldersRenameParams, "requestId">
    result: FolderChangeResult
    requestId: true
    errors: "folder_not_found"
  }
  "folders.move": {
    params: Omit<FoldersMoveParams, "requestId">
    result: FolderChangeResult
    requestId: true
    errors:
      | "folder_not_found"
      | "project_not_found"
      | "folder_cycle"
      | "different_owner"
      | "library_limit_reached"
  }
  "folders.delete": {
    params: Omit<FoldersDeleteParams, "requestId">
    result: LibraryChangeResult
    requestId: true
    errors: "folder_not_found"
  }
  "workflows.list": {
    params: Record<string, never>
    result: WorkflowsListResult
    errors: never
  }
  "workflows.followList": {
    params: WorkflowsFollowListParams
    result: EmptyResult
    change: WorkflowsListResult
    errors: "follow_limit_reached"
  }
  "workflows.get": {
    params: WorkflowsGetParams
    result: WorkflowsGetResult
    errors: "workflow_not_found" | "workflow_run_not_found"
  }
  "workflows.save": {
    params: Omit<WorkflowsSaveParams, "requestId">
    result: WorkflowsSaveResult
    requestId: true
    errors: "workflow_invalid" | "workflow_limit_reached" | "workflow_session_refused"
  }
  "workflows.delete": {
    params: Omit<WorkflowsDeleteParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "workflow_not_found" | "workflow_running"
  }
  "workflows.runScript": {
    params: WorkflowsRunScriptParams
    result: WorkflowsRunScriptResult
    errors: never
  }
  "workflowRuns.list": {
    params: WorkflowRunsListParams
    result: WorkflowRunsListResult
    errors: "workflow_not_found"
  }
  "workflowRuns.followList": {
    params: WorkflowRunsFollowListParams
    result: EmptyResult
    change: WorkflowRunsListResult
    errors: "follow_limit_reached" | "workflow_not_found"
  }
  "workflowRuns.get": {
    params: WorkflowRunParams
    result: WorkflowRun
    errors: "workflow_run_not_found"
  }
  "workflowRuns.followView": {
    params: WorkflowRunsFollowViewParams
    result: EmptyResult
    change: WorkflowRun
    errors: "follow_limit_reached" | "workflow_run_not_found"
  }
  "workflowRuns.getStep": {
    params: WorkflowRunsGetStepParams
    result: WorkflowRunsGetStepResult
    errors: "workflow_run_not_found"
  }
  "workflowRuns.start": {
    params: Omit<WorkflowRunsStartParams, "requestId">
    result: WorkflowRunSummary
    requestId: true
    errors:
      | "workflow_not_found"
      | "workflow_unfinished"
      | "workflow_run_limit_reached"
      | "workflow_session_refused"
  }
  "workflowRuns.answer": {
    params: Omit<WorkflowRunsAnswerParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "workflow_run_not_found" | "workflow_not_asked" | "workflow_answered"
  }
  "workflowRuns.stop": {
    params: Omit<WorkflowRunChangeParams, "requestId">
    result: EmptyResult
    requestId: true
    errors: "workflow_run_not_found" | "workflow_run_ended"
  }
  "workflowRuns.retry": {
    params: Omit<WorkflowRunChangeParams, "requestId">
    result: EmptyResult
    requestId: true
    errors:
      "workflow_run_not_found" | "workflow_run_not_failed" | "workflow_run_limit_reached"
  }
  "definitions.list": {
    params: DefinitionsListParams
    result: DefinitionsListResult
    errors: never
  }
  "definitions.get": {
    params: DefinitionsGetParams
    result: DefinitionsGetResult
    errors: "definition_not_found" | "definition_version_not_found"
  }
  "definitions.readFile": {
    params: DefinitionsReadFileParams
    result: DefinitionsReadFileResult
    errors:
      | "definition_not_found"
      | "definition_version_not_found"
      | "definition_file_not_found"
  }
  "definitions.listVersions": {
    params: DefinitionsListVersionsParams
    result: DefinitionsListVersionsResult
    errors: "definition_not_found"
  }
  "definitions.listNumbers": {
    params: DefinitionsListNumbersParams
    result: DefinitionsListNumbersResult
    errors: "definition_not_found"
  }
  "definitions.listTurns": {
    params: DefinitionsListTurnsParams
    result: DefinitionsListTurnsResult
    errors: "definition_not_found"
  }
  "definitions.convert": {
    params: DefinitionsConvertParams
    result: DefinitionsConvertResult
    errors: "definition_invalid"
  }
  "definitions.save": {
    params: Omit<DefinitionsSaveParams, "requestId">
    result: DefinitionChanged
    requestId: true
    errors:
      | "definition_not_found"
      | "definition_version_not_found"
      | "definition_skill_not_found"
      | "definition_invalid"
      | "definition_changed"
      | "definition_archived"
      | "definitions_full"
      | "definition_versions_full"
  }
  "definitions.setInUse": {
    params: Omit<DefinitionsSetInUseParams, "requestId">
    result: DefinitionChanged
    requestId: true
    errors:
      | "definition_not_found"
      | "definition_version_not_found"
      | "definition_changed"
      | "definition_archived"
  }
  "definitions.setArchived": {
    params: Omit<DefinitionsSetArchivedParams, "requestId">
    result: DefinitionChanged
    requestId: true
    errors: "definition_not_found"
  }
  "definitions.setLook": {
    params: Omit<DefinitionsSetLookParams, "requestId">
    result: DefinitionChanged
    requestId: true
    errors: "definition_not_found" | "definition_archived"
  }
  "definitions.listFound": {
    params: DefinitionsListFoundParams
    result: DefinitionsListFoundResult
    errors: never
  }
  "definitions.addFound": {
    params: Omit<DefinitionsAddFoundParams, "requestId">
    result: DefinitionChanged
    requestId: true
    errors:
      | "definition_not_found"
      | "definition_skill_not_found"
      | "definition_invalid"
      | "definition_changed"
      | "definition_archived"
      | "definitions_full"
      | "definition_versions_full"
  }
}

export const areaMethodNames = {
  IssueProvidersCloseIssue: "issueProviders.closeIssue",
  IssueProvidersCheck: "issueProviders.check",
  ArtifactsRead: "artifacts.read",
  ArtifactsGet: "artifacts.get",
  ArtifactsListVersions: "artifacts.listVersions",
  ArtifactsList: "artifacts.list",
  ArtifactsMarkOpened: "artifacts.markOpened",
  ArtifactsAddVersion: "artifacts.addVersion",
  ArtifactsCreate: "artifacts.create",
  RecordsList: "records.list",
  RecordsFollow: "records.follow",
  RecordsGet: "records.get",
  RecordsSet: "records.set",
  RecordsDelete: "records.delete",
  ArtifactsListComments: "artifacts.listComments",
  ArtifactsListReplies: "artifacts.listReplies",
  ArtifactsAddComment: "artifacts.addComment",
  ArtifactsAddReply: "artifacts.addReply",
  ArtifactsResolveComment: "artifacts.resolveComment",
  McpAppsCallTool: "mcpApps.callTool",
  McpAppsGetResource: "mcpApps.getResource",
  McpAppsRelease: "mcpApps.release",
  McpAppsSendMessage: "mcpApps.sendMessage",
  McpAppsSetModelContext: "mcpApps.setModelContext",
  McpServersList: "mcpServers.list",
  McpServersSave: "mcpServers.save",
  McpServersDelete: "mcpServers.delete",
  McpServersCheck: "mcpServers.check",
  McpServersAuthorize: "mcpServers.authorize",
  McpServersRevoke: "mcpServers.revoke",
  PluginsListTrusted: "plugins.listTrusted",
  PluginsRevokeTrust: "plugins.revokeTrust",
  PluginsCreateStarter: "plugins.createStarter",
  PluginsReview: "plugins.review",
  PluginsInstall: "plugins.install",
  PluginsUpdate: "plugins.update",
  PluginsList: "plugins.list",
  PluginsGetPackage: "plugins.getPackage",
  PluginsListCatalog: "plugins.listCatalog",
  PluginsGetCatalogPackage: "plugins.getCatalogPackage",
  PluginsUninstall: "plugins.uninstall",
  PluginsSetVersionApproved: "plugins.setVersionApproved",
  PluginsSetSourceBlocked: "plugins.setSourceBlocked",
  PluginsSetPinned: "plugins.setPinned",
  PluginsGetPermissions: "plugins.getPermissions",
  PluginsSetPermission: "plugins.setPermission",
  PluginsIssueCredential: "plugins.issueCredential",
  PluginsRevokeCredentials: "plugins.revokeCredentials",
  PluginsStopSessions: "plugins.stopSessions",
  PluginsBeginTransfer: "plugins.beginTransfer",
  PluginsWriteTransfer: "plugins.writeTransfer",
  PluginsReadTransfer: "plugins.readTransfer",
  GithubSetLiveEvents: "github.setLiveEvents",
  GithubGetStatus: "github.getStatus",
  GithubConnect: "github.connect",
  GithubCancelConnect: "github.cancelConnect",
  GithubDisconnect: "github.disconnect",
  GithubListRepositories: "github.listRepositories",
  GithubGetFeed: "github.getFeed",
  GithubListIssues: "github.listIssues",
  GithubGetDescription: "github.getDescription",
  GithubFindPull: "github.findPull",
  GithubGetPull: "github.getPull",
  GithubListPullFiles: "github.listPullFiles",
  GithubMergePull: "github.mergePull",
  GithubCreateIssue: "github.createIssue",
  GithubListComments: "github.listComments",
  GithubAddComment: "github.addComment",
  GithubAddReaction: "github.addReaction",
  GithubRemoveReaction: "github.removeReaction",
  IssuesCreate: "issues.create",
  IssuesList: "issues.list",
  IssuesGet: "issues.get",
  IssuesOpenSlot: "issues.openSlot",
  IssuesCallSlot: "issues.callSlot",
  IssuesCloseSlot: "issues.closeSlot",
  IssuesGetText: "issues.getText",
  IssuesUpdate: "issues.update",
  IssuesSetStatus: "issues.setStatus",
  IssuesSetLead: "issues.setLead",
  IssuesSetHelper: "issues.setHelper",
  IssuesAddComment: "issues.addComment",
  IssuesSetExternalLink: "issues.setExternalLink",
  IssuesGetSource: "issues.getSource",
  IssuesSetSource: "issues.setSource",
  IssuesSyncSource: "issues.syncSource",
  IssuesGetGithub: "issues.getGithub",
  IssuesFollow: "issues.follow",
  IssuesListChildren: "issues.listChildren",
  ArtifactsCreateBlank: "artifacts.createBlank",
  ArtifactsRename: "artifacts.rename",
  ArtifactsMove: "artifacts.move",
  ArtifactsDelete: "artifacts.delete",
  ArtifactsListSessions: "artifacts.listSessions",
  ArtifactsLinkSession: "artifacts.linkSession",
  ArtifactsUnlinkSession: "artifacts.unlinkSession",
  ArtifactsFollow: "artifacts.follow",
  KeptPagesAdd: "keptPages.add",
  KeptPagesRemove: "keptPages.remove",
  KeptPagesFollow: "keptPages.follow",
  FoldersList: "folders.list",
  FoldersCreate: "folders.create",
  FoldersRename: "folders.rename",
  FoldersMove: "folders.move",
  FoldersDelete: "folders.delete",
  WorkflowsList: "workflows.list",
  WorkflowsFollowList: "workflows.followList",
  WorkflowsGet: "workflows.get",
  WorkflowsSave: "workflows.save",
  WorkflowsDelete: "workflows.delete",
  WorkflowsRunScript: "workflows.runScript",
  WorkflowRunsList: "workflowRuns.list",
  WorkflowRunsFollowList: "workflowRuns.followList",
  WorkflowRunsGet: "workflowRuns.get",
  WorkflowRunsFollowView: "workflowRuns.followView",
  WorkflowRunsGetStep: "workflowRuns.getStep",
  WorkflowRunsStart: "workflowRuns.start",
  WorkflowRunsAnswer: "workflowRuns.answer",
  WorkflowRunsStop: "workflowRuns.stop",
  WorkflowRunsRetry: "workflowRuns.retry",
  DefinitionsList: "definitions.list",
  DefinitionsGet: "definitions.get",
  DefinitionsReadFile: "definitions.readFile",
  DefinitionsListVersions: "definitions.listVersions",
  DefinitionsListNumbers: "definitions.listNumbers",
  DefinitionsListTurns: "definitions.listTurns",
  DefinitionsConvert: "definitions.convert",
  DefinitionsSave: "definitions.save",
  DefinitionsSetInUse: "definitions.setInUse",
  DefinitionsSetArchived: "definitions.setArchived",
  DefinitionsSetLook: "definitions.setLook",
  DefinitionsListFound: "definitions.listFound",
  DefinitionsAddFound: "definitions.addFound",
} as const
export const areaReadyMethods = [
  "issueProviders.closeIssue",
  "issueProviders.check",
  "artifacts.read",
  "artifacts.get",
  "artifacts.listVersions",
  "artifacts.list",
  "artifacts.markOpened",
  "artifacts.addVersion",
  "artifacts.create",
  "records.list",
  "records.follow",
  "records.get",
  "records.set",
  "records.delete",
  "artifacts.listComments",
  "artifacts.listReplies",
  "artifacts.addComment",
  "artifacts.addReply",
  "artifacts.resolveComment",
  "mcpApps.callTool",
  "mcpApps.getResource",
  "mcpApps.release",
  "mcpApps.sendMessage",
  "mcpApps.setModelContext",
  "mcpServers.list",
  "mcpServers.save",
  "mcpServers.delete",
  "mcpServers.check",
  "mcpServers.authorize",
  "mcpServers.revoke",
  "plugins.listTrusted",
  "plugins.revokeTrust",
  "plugins.createStarter",
  "plugins.review",
  "plugins.install",
  "plugins.update",
  "plugins.list",
  "plugins.getPackage",
  "plugins.listCatalog",
  "plugins.getCatalogPackage",
  "plugins.uninstall",
  "plugins.setVersionApproved",
  "plugins.setSourceBlocked",
  "plugins.setPinned",
  "plugins.getPermissions",
  "plugins.setPermission",
  "plugins.issueCredential",
  "plugins.revokeCredentials",
  "plugins.stopSessions",
  "plugins.beginTransfer",
  "plugins.writeTransfer",
  "plugins.readTransfer",
  "github.setLiveEvents",
  "github.getStatus",
  "github.connect",
  "github.cancelConnect",
  "github.disconnect",
  "github.listRepositories",
  "github.getFeed",
  "github.listIssues",
  "github.getDescription",
  "github.findPull",
  "github.getPull",
  "github.listPullFiles",
  "github.mergePull",
  "github.createIssue",
  "github.listComments",
  "github.addComment",
  "github.addReaction",
  "github.removeReaction",
  "issues.create",
  "issues.list",
  "issues.get",
  "issues.openSlot",
  "issues.callSlot",
  "issues.closeSlot",
  "issues.getText",
  "issues.update",
  "issues.setStatus",
  "issues.setLead",
  "issues.setHelper",
  "issues.addComment",
  "issues.setExternalLink",
  "issues.getSource",
  "issues.setSource",
  "issues.syncSource",
  "issues.getGithub",
  "issues.follow",
  "issues.listChildren",
  "artifacts.createBlank",
  "artifacts.rename",
  "artifacts.move",
  "artifacts.delete",
  "artifacts.listSessions",
  "artifacts.linkSession",
  "artifacts.unlinkSession",
  "artifacts.follow",
  "keptPages.add",
  "keptPages.remove",
  "keptPages.follow",
  "folders.list",
  "folders.create",
  "folders.rename",
  "folders.move",
  "folders.delete",
  "workflows.list",
  "workflows.followList",
  "workflows.get",
  "workflows.save",
  "workflows.delete",
  "workflows.runScript",
  "workflowRuns.list",
  "workflowRuns.followList",
  "workflowRuns.get",
  "workflowRuns.followView",
  "workflowRuns.getStep",
  "workflowRuns.start",
  "workflowRuns.answer",
  "workflowRuns.stop",
  "workflowRuns.retry",
  "definitions.list",
  "definitions.get",
  "definitions.readFile",
  "definitions.listVersions",
  "definitions.listNumbers",
  "definitions.listTurns",
  "definitions.convert",
  "definitions.save",
  "definitions.setInUse",
  "definitions.setArchived",
  "definitions.setLook",
  "definitions.listFound",
  "definitions.addFound",
] as const
export const areaMethodGrants = {
  "issueProviders.closeIssue": "issues.change",
  "issueProviders.check": "issues.manage",
  "artifacts.read": "artifacts.read",
  "artifacts.get": "artifacts.read",
  "artifacts.listVersions": "artifacts.read",
  "artifacts.list": "artifacts.read",
  "artifacts.markOpened": "artifacts.read",
  "artifacts.addVersion": "artifacts.change",
  "artifacts.create": "artifacts.change",
  "records.list": "records.read",
  "records.follow": "records.read",
  "records.get": "records.read",
  "records.set": "records.change",
  "records.delete": "records.change",
  "artifacts.listComments": "artifacts.read",
  "artifacts.listReplies": "artifacts.read",
  "artifacts.addComment": "artifacts.change",
  "artifacts.addReply": "artifacts.change",
  "artifacts.resolveComment": "artifacts.change",
  "mcpApps.callTool": "plugins.change",
  "mcpApps.getResource": "plugins.change",
  "mcpApps.release": "plugins.change",
  "mcpApps.sendMessage": "plugins.change",
  "mcpApps.setModelContext": "plugins.change",
  "mcpServers.list": "plugins.manage",
  "mcpServers.save": "plugins.manage",
  "mcpServers.delete": "plugins.manage",
  "mcpServers.check": "plugins.manage",
  "mcpServers.authorize": "plugins.manage",
  "mcpServers.revoke": "plugins.manage",
  "plugins.listTrusted": "plugins.manage",
  "plugins.revokeTrust": "plugins.manage",
  "plugins.createStarter": "plugins.manage",
  "plugins.review": "plugins.manage",
  "plugins.install": "plugins.manage",
  "plugins.update": "plugins.manage",
  "plugins.list": "plugins.manage",
  "plugins.getPackage": "plugins.manage",
  "plugins.listCatalog": "plugins.manage",
  "plugins.getCatalogPackage": "plugins.manage",
  "plugins.uninstall": "plugins.manage",
  "plugins.setVersionApproved": "plugins.manage",
  "plugins.setSourceBlocked": "plugins.manage",
  "plugins.setPinned": "plugins.manage",
  "plugins.getPermissions": "plugins.manage",
  "plugins.setPermission": "plugins.manage",
  "plugins.issueCredential": "plugins.manage",
  "plugins.revokeCredentials": "plugins.manage",
  "plugins.stopSessions": "plugins.manage",
  "plugins.beginTransfer": "plugins.manage",
  "plugins.writeTransfer": "plugins.manage",
  "plugins.readTransfer": "plugins.read",
  "github.setLiveEvents": "issues.manage",
  "github.getStatus": "issues.manage",
  "github.connect": "issues.manage",
  "github.cancelConnect": "issues.manage",
  "github.disconnect": "issues.manage",
  "github.listRepositories": "issues.manage",
  "github.getFeed": "issues.manage",
  "github.listIssues": "issues.manage",
  "github.getDescription": "issues.manage",
  "github.findPull": "issues.manage",
  "github.getPull": "issues.manage",
  "github.listPullFiles": "issues.manage",
  "github.mergePull": "issues.manage",
  "github.createIssue": "issues.manage",
  "github.listComments": "issues.manage",
  "github.addComment": "issues.manage",
  "github.addReaction": "issues.manage",
  "github.removeReaction": "issues.manage",
  "issues.create": "issues.change",
  "issues.list": "issues.read",
  "issues.get": "issues.read",
  "issues.openSlot": "issues.change",
  "issues.callSlot": "issues.change",
  "issues.closeSlot": "issues.change",
  "issues.getText": "issues.read",
  "issues.update": "issues.change",
  "issues.setStatus": "issues.change",
  "issues.setLead": "issues.change",
  "issues.setHelper": "issues.change",
  "issues.addComment": "issues.change",
  "issues.setExternalLink": "issues.change",
  "issues.getSource": "issues.read",
  "issues.setSource": "issues.change",
  "issues.syncSource": "issues.change",
  "issues.getGithub": "issues.read",
  "issues.follow": "issues.read",
  "issues.listChildren": "issues.read",
  "artifacts.createBlank": "artifacts.change",
  "artifacts.rename": "artifacts.change",
  "artifacts.move": "artifacts.change",
  "artifacts.delete": "artifacts.change",
  "artifacts.listSessions": "artifacts.read",
  "artifacts.linkSession": "artifacts.change",
  "artifacts.unlinkSession": "artifacts.change",
  "artifacts.follow": "artifacts.read",
  "keptPages.add": "artifacts.read",
  "keptPages.remove": "artifacts.read",
  "keptPages.follow": "artifacts.read",
  "folders.list": "artifacts.read",
  "folders.create": "artifacts.change",
  "folders.rename": "artifacts.change",
  "folders.move": "artifacts.change",
  "folders.delete": "artifacts.change",
  "workflows.list": "workflows.read",
  "workflows.followList": "workflows.read",
  "workflows.get": "workflows.read",
  "workflows.save": "workflows.change",
  "workflows.delete": "workflows.change",
  "workflows.runScript": "workflows.change",
  "workflowRuns.list": "workflows.read",
  "workflowRuns.followList": "workflows.read",
  "workflowRuns.get": "workflows.read",
  "workflowRuns.followView": "workflows.read",
  "workflowRuns.getStep": "workflows.read",
  "workflowRuns.start": "workflows.change",
  "workflowRuns.answer": "workflows.change",
  "workflowRuns.stop": "workflows.change",
  "workflowRuns.retry": "workflows.change",
  "definitions.list": "agents.read",
  "definitions.get": "agents.read",
  "definitions.readFile": "agents.read",
  "definitions.listVersions": "agents.read",
  "definitions.listNumbers": "agents.read",
  "definitions.listTurns": "agents.read",
  "definitions.convert": "agents.read",
  "definitions.save": "agents.change",
  "definitions.setInUse": "agents.change",
  "definitions.setArchived": "agents.change",
  "definitions.setLook": "agents.change",
  "definitions.listFound": "agents.manage",
  "definitions.addFound": "agents.manage",
} as const
export const areaEventNames = {} as const
