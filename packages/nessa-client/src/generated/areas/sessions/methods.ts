/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type {
  AttachmentsBeginUploadParams,
  AttachmentsBeginUploadResult,
  AttachmentsReadParams,
  AttachmentsWriteUploadParams,
  AttachmentsWriteUploadResult,
  ChangesGetGuideParams,
  ChangesGetGuideResult,
  ChangesListParams,
  ChangesListResult,
  ChangesReadFileParams,
  ChangesReadFileResult,
  ChangesSetGuideParams,
  ChangesSetGuideResult,
  DecisionHelperSettingsState,
  DecisionsDeleteHelperNoteParams,
  DecisionsDeleteHelperNoteResult,
  DecisionsExplainParams,
  DecisionsExplainResult,
  DecisionsGetHelperParams,
  DecisionsGetHelperQueueParams,
  DecisionsGetHelperQueueResult,
  DecisionsGetOverviewParams,
  DecisionsGetOverviewResult,
  DecisionsListSettledParams,
  DecisionsListSettledResult,
  DecisionsSetAutoPickParams,
  DecisionsSetAutoPickResult,
  DecisionsSetHelperParams,
  DecisionsSetHelperResult,
  DecisionsShowAnywayParams,
  DecisionsShowAnywayResult,
  PermissionRulesListParams,
  PermissionRulesListResult,
  PermissionRulesRevokeParams,
  PermissionRulesRevokeResult,
  ProjectFilesGetBranchParams,
  ProjectFilesGetBranchResult,
  ProjectFilesListParams,
  ProjectFilesListResult,
  ProjectFilesReadParams,
  ProjectFilesReadResult,
  ProjectFilesSearchParams,
  ProjectFilesSearchResult,
  ProjectsChangeRuleParams,
  ProjectsChangeRuleResult,
  ProjectsCreateParams,
  ProjectsCreateResult,
  ProjectsGetIconParams,
  ProjectsGetIconResult,
  ProjectsListBranchesParams,
  ProjectsListBranchesResult,
  ProjectsListParams,
  ProjectsListResult,
  ProjectsListRulesParams,
  ProjectsListRulesResult,
  ProjectsMarkSteersEvaluatedParams,
  ProjectsMarkSteersEvaluatedResult,
  ProjectsPackFolderParams,
  ProjectsPackFolderResult,
  ProjectsReadFolderPackParams,
  ProjectsReadFolderPackResult,
  ProjectsSetCoordinatorParams,
  ProjectsSetCoordinatorResult,
  ProjectsSetDefaultsParams,
  ProjectsSetDefaultsResult,
  ProjectsSetHomeParams,
  ProjectsSetHomeResult,
  ProjectsSetOwnBranchesParams,
  ProjectsSetOwnBranchesResult,
  ProjectsWriteFolderPackParams,
  ProjectsWriteFolderPackResult,
  PullGuidesGetParams,
  PullGuidesGetResult,
  QuestionsAnswerParams,
  QuestionsReadParams,
  QuestionsReadResult,
  ReplyStyles,
  ReplyStylesGetParams,
  ReplyStylesSetParams,
  ReviewsAnswerParams,
  ReviewsCancelParams,
  ReviewsReadParams,
  ReviewsReadResult,
  ScorecardGetOverviewParams,
  ScorecardListMoreRunsParams,
  ScorecardListMoreRunsResult,
  ScorecardListMoreSteersParams,
  ScorecardListMoreSteersResult,
  ScorecardListMoreToolsParams,
  ScorecardListMoreToolsResult,
  ScorecardListRulesParams,
  ScorecardListRulesResult,
  ScorecardListRunsParams,
  ScorecardListRunsResult,
  ScorecardListSteersParams,
  ScorecardListSteersResult,
  ScorecardListToolsParams,
  ScorecardListToolsResult,
  ScorecardOverview,
  ScorecardSendSteersParams,
  ScorecardSendSteersResult,
  SessionCommandReceipt,
  SessionCreateResult,
  SessionEarlier,
  SessionEvent,
  SessionIdentity,
  SessionMessageReceipt,
  SessionReceipt,
  SessionSendParams,
  SessionView,
  SessionViewFollowed,
  SessionsAddNoteParams,
  SessionsAddWorkParams,
  SessionsAnswerSetupParams,
  SessionsArchiveParams,
  SessionsCloseParams,
  SessionsCloseSetupParams,
  SessionsCreateParams,
  SessionsDeleteParams,
  SessionsFollowListParams,
  SessionsFollowParams,
  SessionsFollowViewParams,
  SessionsForkParams,
  SessionsGetActiveTurnResult,
  SessionsGetCatalogEntryParams,
  SessionsGetCatalogEntryResult,
  SessionsGetCatalogHeadParams,
  SessionsGetCatalogHeadResult,
  SessionsGetEarlierParams,
  SessionsGetIdentityParams,
  SessionsGetNoteParams,
  SessionsGetNoteResult,
  SessionsGetParams,
  SessionsGetReceiptParams,
  SessionsGetReceiptResult,
  SessionsGetRecordsHeadParams,
  SessionsGetRecordsHeadResult,
  SessionsGetSetupParams,
  SessionsGetSetupResult,
  SessionsGetTranscriptParams,
  SessionsGetWebhookCursorParams,
  SessionsGetWebhookCursorResult,
  SessionsGetWorkParams,
  SessionsGetWorkResult,
  SessionsListAllParams,
  SessionsListAllResult,
  SessionsListCatalogParams,
  SessionsListCatalogResult,
  SessionsListDecisionsParams,
  SessionsListDecisionsResult,
  SessionsListFollowed,
  SessionsListParams,
  SessionsListRecordsParams,
  SessionsListRecordsResult,
  SessionsListResult,
  SessionsRemoveCompanionParams,
  SessionsRenameParams,
  SessionsReorderTurnsParams,
  SessionsReorderTurnsResult,
  SessionsResetSandboxParams,
  SessionsResetSandboxResult,
  SessionsResetWebhookCursorParams,
  SessionsResetWebhookCursorResult,
  SessionsRetrySetupParams,
  SessionsSearchTranscriptParams,
  SessionsSetAgentParams,
  SessionsSetAgentResult,
  SessionsSetApprovalModeParams,
  SessionsSetApprovalModeResult,
  SessionsSetCompanionParams,
  SessionsSetModelParams,
  SessionsSetModelResult,
  SessionsSetProfileParams,
  SessionsSetupResult,
  SessionsStartFreshParams,
  SessionsUndoWorkParams,
  SessionsWorkResult,
  StepAgents,
  StepAgentsGetParams,
  StepAgentsSetParams,
  TimersPressParams,
  TranscriptAttachmentRange,
  TranscriptPage,
  TurnFollowed,
  TurnsFollowViewParams,
  TurnsRemoveParams,
  TurnsStopParams,
  VoiceCall,
  VoiceCallLeaseParams,
  VoiceCallToolParams,
  VoiceCallToolResult,
  VoiceRenewCallResult,
  VoiceSetKeyParams,
  VoiceStartCallParams,
  VoiceStatus,
} from "./types.js"
import type { EmptyResult, SessionMutationResult } from "../shared/types.js"

export interface AreaMethods {
  "sessions.create": {
    params: Omit<SessionsCreateParams, "requestId">
    result: SessionCreateResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
      | "project_not_found"
      | "plugin_limit_reached"
      | "revoked"
      | "owner_required"
      | "profile_required"
      | "profile_not_usable"
      | "model_account_missing"
      | "drive_policy_unenforceable"
      | "approval_mode_not_applied"
      | "model_change_not_applied"
      | "turn_running"
      | "not_a_repository"
      | "branch_not_found"
      | "folder_on_other_branch"
      | "own_copy_not_made"
      | "definition_not_found"
      | "definition_not_usable"
  }
  "sessions.get": {
    params: SessionsGetParams
    result: SessionView
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "profile_required"
      | "profile_not_usable"
      | "model_account_missing"
      | "owner_required"
      | "revoked"
  }
  "sessions.getRecordsHead": {
    params: SessionsGetRecordsHeadParams
    result: SessionsGetRecordsHeadResult
    errors:
      | "wrong_owner"
      | "wrong_receiver"
      | "stale_epoch"
      | "unverifiable"
      | "identity_changed"
      | "read_timeout"
      | "history_pruned"
      | "record_too_large"
      | "source_preparing"
  }
  "sessions.listRecords": {
    params: SessionsListRecordsParams
    result: SessionsListRecordsResult
    errors:
      | "wrong_owner"
      | "wrong_receiver"
      | "stale_epoch"
      | "unverifiable"
      | "identity_changed"
      | "read_timeout"
      | "history_pruned"
      | "record_too_large"
      | "source_preparing"
  }
  "sessions.list": {
    params: SessionsListParams
    result: SessionsListResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_setup_changed"
  }
  "sessions.listAll": {
    params: SessionsListAllParams
    result: SessionsListAllResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_setup_changed"
  }
  "sessions.send": {
    params: Omit<SessionSendParams, "requestId">
    result: SessionReceipt
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
      | "steering_unconfirmed"
      | "revoked"
      | "revoked_after_save"
      | "unavailable_after_save"
      | "share_comment_only"
      | "stale_permission"
      | "ask_not_settled"
      | "selection_changed"
      | "turn_running"
      | "approval_mode_not_applied"
      | "model_change_not_applied"
      | "profile_required"
      | "profile_not_usable"
      | "owner_required"
      | "model_account_missing"
      | "drive_policy_unenforceable"
      | "plugin_limit_reached"
      | "image_input_unsupported"
      | "attachment_not_found"
      | "attachment_unavailable"
      | "comment_target_gone"
      | "note_limit_reached"
      | "output_limit_reached"
  }
  "sessions.steer": {
    params: Omit<SessionSendParams, "requestId">
    result: SessionReceipt
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
      | "steering_unconfirmed"
      | "revoked"
      | "revoked_after_save"
      | "unavailable_after_save"
      | "share_comment_only"
      | "stale_permission"
      | "ask_not_settled"
      | "selection_changed"
      | "turn_running"
      | "approval_mode_not_applied"
      | "model_change_not_applied"
      | "profile_required"
      | "profile_not_usable"
      | "owner_required"
      | "model_account_missing"
      | "drive_policy_unenforceable"
      | "plugin_limit_reached"
      | "image_input_unsupported"
      | "attachment_not_found"
      | "attachment_unavailable"
      | "comment_target_gone"
      | "note_limit_reached"
      | "output_limit_reached"
  }
  "turns.remove": {
    params: Omit<TurnsRemoveParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
  }
  "turns.stop": {
    params: Omit<TurnsStopParams, "requestId">
    result: SessionCommandReceipt
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
      | "steering_unconfirmed"
      | "turn_running"
      | "revoked"
      | "revoked_after_save"
      | "unavailable_after_save"
      | "share_comment_only"
  }
  "sessions.getReceipt": {
    params: SessionsGetReceiptParams
    result: SessionsGetReceiptResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "revoked"
      | "share_comment_only"
      | "submission_unresolved"
      | "project_not_found"
  }
  "sessions.addNote": {
    params: Omit<SessionsAddNoteParams, "requestId">
    result: SessionMessageReceipt
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "note_limit_reached"
      | "revoked"
      | "share_comment_only"
  }
  "sessions.getNote": {
    params: SessionsGetNoteParams
    result: SessionsGetNoteResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "revoked"
      | "share_comment_only"
  }
  "reviews.answer": {
    params: Omit<ReviewsAnswerParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "stale_permission"
      | "submission_unresolved"
      | "revoked"
      | "share_comment_only"
  }
  "reviews.read": {
    params: ReviewsReadParams
    result: ReviewsReadResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "revoked"
      | "share_comment_only"
      | "stale_permission"
  }
  "questions.read": {
    params: QuestionsReadParams
    result: QuestionsReadResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_unavailable"
      | "agent_operation_failed"
      | "revoked"
      | "share_comment_only"
      | "stale_permission"
  }
  "questions.answer": {
    params: Omit<QuestionsAnswerParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "stale_permission"
      | "submission_unresolved"
      | "revoked"
      | "share_comment_only"
  }
  "reviews.cancel": {
    params: Omit<ReviewsCancelParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "stale_permission"
      | "submission_unresolved"
      | "revoked"
      | "share_comment_only"
  }
  "timers.press": {
    params: Omit<TimersPressParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
  }
  "sessions.close": {
    params: Omit<SessionsCloseParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "attachment_cleanup_unavailable"
  }
  "sessions.archive": {
    params: Omit<SessionsArchiveParams, "requestId">
    result: SessionMutationResult
    requestId: true
  }
  "sessions.unarchive": {
    params: Omit<SessionsArchiveParams, "requestId">
    result: SessionMutationResult
    requestId: true
  }
  "sessions.setCompanion": {
    params: Omit<SessionsSetCompanionParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "plugin_limit_reached"
  }
  "sessions.removeCompanion": {
    params: Omit<SessionsRemoveCompanionParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
  }
  "sessions.rename": {
    params: Omit<SessionsRenameParams, "requestId">
    result: SessionMutationResult
    requestId: true
  }
  "sessions.listDecisions": {
    params: SessionsListDecisionsParams
    result: SessionsListDecisionsResult
  }
  "decisions.setAutoPick": {
    params: DecisionsSetAutoPickParams
    result: DecisionsSetAutoPickResult
  }
  "decisions.explain": { params: DecisionsExplainParams; result: DecisionsExplainResult }
  "decisions.listSettled": {
    params: DecisionsListSettledParams
    result: DecisionsListSettledResult
  }
  "decisions.getOverview": {
    params: DecisionsGetOverviewParams
    result: DecisionsGetOverviewResult
  }
  "decisions.getHelper": {
    params: DecisionsGetHelperParams
    result: DecisionHelperSettingsState
  }
  "decisions.setHelper": {
    params: DecisionsSetHelperParams
    result: DecisionsSetHelperResult
  }
  "decisions.getHelperQueue": {
    params: DecisionsGetHelperQueueParams
    result: DecisionsGetHelperQueueResult
  }
  "decisions.showAnyway": {
    params: DecisionsShowAnywayParams
    result: DecisionsShowAnywayResult
  }
  "decisions.deleteHelperNote": {
    params: DecisionsDeleteHelperNoteParams
    result: DecisionsDeleteHelperNoteResult
  }
  "projects.listRules": {
    params: ProjectsListRulesParams
    result: ProjectsListRulesResult
  }
  "projects.changeRule": {
    params: ProjectsChangeRuleParams
    result: ProjectsChangeRuleResult
  }
  "sessions.delete": {
    params: Omit<SessionsDeleteParams, "requestId">
    result: SessionMutationResult
    requestId: true
  }
  "sessions.reorderTurns": {
    params: Omit<SessionsReorderTurnsParams, "requestId">
    result: SessionsReorderTurnsResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
  }
  "attachments.beginUpload": {
    params: Omit<AttachmentsBeginUploadParams, "requestId">
    result: AttachmentsBeginUploadResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "image_input_unsupported"
      | "attachment_limit_reached"
      | "audit_unavailable"
  }
  "attachments.writeUpload": {
    params: AttachmentsWriteUploadParams
    result: AttachmentsWriteUploadResult
    errors:
      | "upload_ticket_invalid"
      | "upload_failed"
      | "image_input_unsupported"
      | "unsupported_image"
      | "image_too_large"
      | "audit_unavailable"
  }
  "sessions.setApprovalMode": {
    params: Omit<SessionsSetApprovalModeParams, "requestId">
    result: SessionsSetApprovalModeResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "approval_mode_not_applied"
      | "model_change_not_applied"
  }
  "sessions.getCatalogHead": {
    params: SessionsGetCatalogHeadParams
    result: SessionsGetCatalogHeadResult
    errors:
      | "wrong_owner"
      | "wrong_receiver"
      | "stale_epoch"
      | "unverifiable"
      | "identity_changed"
      | "read_timeout"
      | "source_unavailable"
      | "oversized_entry"
  }
  "sessions.listCatalog": {
    params: SessionsListCatalogParams
    result: SessionsListCatalogResult
    errors:
      | "wrong_owner"
      | "wrong_receiver"
      | "stale_epoch"
      | "unverifiable"
      | "identity_changed"
      | "read_timeout"
      | "source_unavailable"
      | "oversized_entry"
  }
  "sessions.getCatalogEntry": {
    params: SessionsGetCatalogEntryParams
    result: SessionsGetCatalogEntryResult
    errors:
      | "wrong_owner"
      | "wrong_receiver"
      | "stale_epoch"
      | "unverifiable"
      | "identity_changed"
      | "read_timeout"
      | "source_unavailable"
      | "oversized_entry"
  }
  "sessions.followView": {
    params: SessionsFollowViewParams
    result: EmptyResult
    change: SessionViewFollowed
    errors: "follow_limit_reached"
  }
  "turns.followView": {
    params: TurnsFollowViewParams
    result: EmptyResult
    change: TurnFollowed
    errors: "follow_limit_reached" | "turn_not_found"
  }
  "sessions.followList": {
    params: SessionsFollowListParams
    result: EmptyResult
    change: SessionsListFollowed
    errors: "follow_limit_reached"
  }
  "permissionRules.list": {
    params: PermissionRulesListParams
    result: PermissionRulesListResult
  }
  "permissionRules.revoke": {
    params: Omit<PermissionRulesRevokeParams, "requestId">
    result: PermissionRulesRevokeResult
    requestId: true
  }
  "projects.create": {
    params: Omit<ProjectsCreateParams, "requestId">
    result: ProjectsCreateResult
    requestId: true
    errors:
      | "owner_required"
      | "project_folder_not_found"
      | "project_folder_not_a_directory"
      | "project_folder_refused"
      | "project_resource_not_found"
      | "project_limit_reached"
      | "project_issues_source_not_found"
      | "project_issues_source_not_connected"
      | "project_issues_source_unauthorized"
      | "project_issues_source_unreachable"
  }
  "projects.list": {
    params: ProjectsListParams
    result: ProjectsListResult
    errors: "owner_required"
  }
  "projects.setCoordinator": {
    params: Omit<ProjectsSetCoordinatorParams, "requestId">
    result: ProjectsSetCoordinatorResult
    requestId: true
    errors: "owner_required"
  }
  "projects.setOwnBranches": {
    params: Omit<ProjectsSetOwnBranchesParams, "requestId">
    result: ProjectsSetOwnBranchesResult
    requestId: true
    errors: "owner_required"
  }
  "projects.setDefaults": {
    params: Omit<ProjectsSetDefaultsParams, "requestId">
    result: ProjectsSetDefaultsResult
    requestId: true
    errors: "owner_required"
  }
  "projects.setHome": {
    params: Omit<ProjectsSetHomeParams, "requestId">
    result: ProjectsSetHomeResult
    requestId: true
    errors: "owner_required" | "box_not_found"
  }
  "projects.packFolder": {
    params: Omit<ProjectsPackFolderParams, "requestId">
    result: ProjectsPackFolderResult
    requestId: true
    errors: "owner_required" | "project_folder_too_large"
  }
  "projects.readFolderPack": {
    params: ProjectsReadFolderPackParams
    result: ProjectsReadFolderPackResult
    errors: "owner_required" | "folder_pack_gone"
  }
  "projects.getIcon": {
    params: ProjectsGetIconParams
    result: ProjectsGetIconResult
    errors: "owner_required"
  }
  "projects.writeFolderPack": {
    params: Omit<ProjectsWriteFolderPackParams, "requestId">
    result: ProjectsWriteFolderPackResult
    requestId: true
    errors: "owner_required" | "project_folder_too_large" | "folder_pack_mismatch"
  }
  "replyStyles.get": { params: ReplyStylesGetParams; result: ReplyStyles }
  "replyStyles.set": { params: ReplyStylesSetParams; result: ReplyStyles }
  "stepAgents.get": {
    params: StepAgentsGetParams
    result: StepAgents
    errors: "project_not_found"
  }
  "stepAgents.set": {
    params: Omit<StepAgentsSetParams, "requestId">
    result: StepAgents
    requestId: true
    errors: "project_not_found"
  }
  "sessions.follow": {
    params: SessionsFollowParams
    result: EmptyResult
    change: SessionEvent
    errors:
      | "follow_limit_reached"
      | "events_unsupported"
      | "event_history_pruned"
      | "event_history_gap"
      | "event_too_large"
  }
  "sessions.getEarlier": {
    params: SessionsGetEarlierParams
    result: SessionEarlier
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
  }
  "sessions.getIdentity": {
    params: SessionsGetIdentityParams
    result: SessionIdentity
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_operation_failed"
  }
  "sessions.getTranscript": {
    params: SessionsGetTranscriptParams
    result: TranscriptPage
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_operation_failed"
  }
  "sessions.searchTranscript": {
    params: SessionsSearchTranscriptParams
    result: TranscriptPage
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_operation_failed"
  }
  "attachments.read": {
    params: AttachmentsReadParams
    result: TranscriptAttachmentRange
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_closed"
      | "session_setup_changed"
      | "agent_operation_failed"
      | "attachment_not_found"
      | "attachment_unavailable"
  }
  "sessions.getActiveTurn": {
    params: SessionsGetParams
    result: SessionsGetActiveTurnResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
  }
  "sessions.setModel": {
    params: Omit<SessionsSetModelParams, "requestId">
    result: SessionsSetModelResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "selection_changed"
      | "model_change_not_applied"
      | "turn_running"
      | "profile_not_usable"
  }
  "sessions.setAgent": {
    params: Omit<SessionsSetAgentParams, "requestId">
    result: SessionsSetAgentResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "model_change_not_applied"
      | "turn_running"
      | "profile_not_usable"
  }
  "sessions.startFresh": {
    params: Omit<SessionsStartFreshParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
  }
  "sessions.getSetup": {
    params: SessionsGetSetupParams
    result: SessionsGetSetupResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
  }
  "sessions.answerSetup": {
    params: Omit<SessionsAnswerSetupParams, "requestId">
    result: SessionsSetupResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
  }
  "sessions.retrySetup": {
    params: Omit<SessionsRetrySetupParams, "requestId">
    result: SessionsSetupResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
  }
  "sessions.closeSetup": {
    params: Omit<SessionsCloseSetupParams, "requestId">
    result: SessionsSetupResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
  }
  "sessions.getWork": {
    params: SessionsGetWorkParams
    result: SessionsGetWorkResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
  }
  "sessions.addWork": {
    params: Omit<SessionsAddWorkParams, "requestId">
    result: SessionsWorkResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "turn_running"
  }
  "sessions.undoWork": {
    params: Omit<SessionsUndoWorkParams, "requestId">
    result: SessionsWorkResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "turn_running"
  }
  "sessions.fork": {
    params: Omit<SessionsForkParams, "requestId">
    result: SessionCreateResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
      | "project_not_found"
      | "plugin_limit_reached"
      | "revoked"
      | "owner_required"
      | "profile_required"
      | "profile_not_usable"
      | "model_account_missing"
      | "drive_policy_unenforceable"
      | "approval_mode_not_applied"
      | "model_change_not_applied"
      | "turn_running"
  }
  "sessions.getWebhookCursor": {
    params: SessionsGetWebhookCursorParams
    result: SessionsGetWebhookCursorResult
    errors: "session_not_found"
  }
  "sessions.resetWebhookCursor": {
    params: SessionsResetWebhookCursorParams
    result: SessionsResetWebhookCursorResult
    errors: "session_not_found"
  }
  "sessions.resetSandbox": {
    params: Omit<SessionsResetSandboxParams, "requestId">
    result: SessionsResetSandboxResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "agent_unsupported"
      | "sandbox_reset_denied"
      | "environment_not_configured"
      | "turn_running"
      | "session_setup_changed"
  }
  "voice.getStatus": {
    params: Record<string, never>
    result: VoiceStatus
    errors: "vault_locked"
  }
  "voice.setKey": {
    params: VoiceSetKeyParams
    result: VoiceStatus
    errors: "vault_locked" | "audit_unavailable"
  }
  "voice.deleteKey": {
    params: Record<string, never>
    result: VoiceStatus
    errors: "vault_locked" | "audit_unavailable"
  }
  "voice.startCall": {
    params: VoiceStartCallParams
    result: VoiceCall
    errors:
      | "session_not_found"
      | "session_deleted"
      | "vault_locked"
      | "voice_key_missing"
      | "voice_key_rejected"
      | "voice_unreachable"
      | "audit_unavailable"
  }
  "voice.callTool": {
    params: VoiceCallToolParams
    result: VoiceCallToolResult
    errors:
      | "voice_grant_unknown"
      | "session_not_found"
      | "session_deleted"
      | "decision_not_waiting"
      | "audit_unavailable"
  }
  "voice.renewCall": {
    params: VoiceCallLeaseParams
    result: VoiceRenewCallResult
    errors: "voice_grant_unknown"
  }
  "voice.endCall": {
    params: VoiceCallLeaseParams
    result: EmptyResult
    errors: "voice_grant_unknown" | "audit_unavailable"
  }
  "changes.list": {
    params: ChangesListParams
    result: ChangesListResult
    errors:
      | "session_not_found"
      | "not_a_repository"
      | "changes_git_unavailable"
      | "changes_git_failed"
  }
  "changes.readFile": {
    params: ChangesReadFileParams
    result: ChangesReadFileResult
    errors:
      | "session_not_found"
      | "not_a_repository"
      | "changes_git_unavailable"
      | "changes_git_failed"
  }
  "changes.getGuide": {
    params: ChangesGetGuideParams
    result: ChangesGetGuideResult
    errors:
      | "session_not_found"
      | "not_a_repository"
      | "changes_git_unavailable"
      | "changes_git_failed"
  }
  "pullGuides.get": {
    params: PullGuidesGetParams
    result: PullGuidesGetResult
    errors: never
  }
  "changes.setGuide": {
    params: ChangesSetGuideParams
    result: ChangesSetGuideResult
    errors:
      | "session_not_found"
      | "not_a_repository"
      | "changes_git_unavailable"
      | "changes_git_failed"
      | "guide_unknown_path"
      | "guide_incomplete"
      | "guide_parts_out_of_range"
      | "guide_bad_range"
      | "guide_bad_sequence"
      | "guide_too_large"
  }
  "projectFiles.list": {
    params: ProjectFilesListParams
    result: ProjectFilesListResult
    errors: "project_not_found" | "path_not_found" | "not_a_folder"
  }
  "projectFiles.search": {
    params: ProjectFilesSearchParams
    result: ProjectFilesSearchResult
    errors: "project_not_found"
  }
  "projectFiles.read": {
    params: ProjectFilesReadParams
    result: ProjectFilesReadResult
    errors: "project_not_found"
  }
  "projectFiles.getBranch": {
    params: ProjectFilesGetBranchParams
    result: ProjectFilesGetBranchResult
    errors: "project_not_found"
  }
  "projects.listBranches": {
    params: ProjectsListBranchesParams
    result: ProjectsListBranchesResult
    errors: "project_not_found" | "not_a_repository"
  }
  "sessions.setProfile": {
    params: Omit<SessionsSetProfileParams, "requestId">
    result: SessionMutationResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "profile_not_usable"
      | "session_setup_changed"
      | "revoked"
  }
  "scorecard.getOverview": {
    params: ScorecardGetOverviewParams
    result: ScorecardOverview
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
  }
  "scorecard.listTools": {
    params: ScorecardListToolsParams
    result: ScorecardListToolsResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
  }
  "scorecard.listMoreTools": {
    params: ScorecardListMoreToolsParams
    result: ScorecardListMoreToolsResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "moved"
  }
  "scorecard.listRuns": {
    params: ScorecardListRunsParams
    result: ScorecardListRunsResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
  }
  "scorecard.listMoreRuns": {
    params: ScorecardListMoreRunsParams
    result: ScorecardListMoreRunsResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "moved"
  }
  "scorecard.listRules": {
    params: ScorecardListRulesParams
    result: ScorecardListRulesResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
  }
  "scorecard.listSteers": {
    params: ScorecardListSteersParams
    result: ScorecardListSteersResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "project_not_found"
  }
  "scorecard.listMoreSteers": {
    params: ScorecardListMoreSteersParams
    result: ScorecardListMoreSteersResult
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "project_not_found"
      | "moved"
  }
  "scorecard.sendSteers": {
    params: Omit<ScorecardSendSteersParams, "requestId">
    result: ScorecardSendSteersResult
    requestId: true
    errors:
      | "session_not_found"
      | "session_deleted"
      | "capabilities_refused"
      | "session_unreadable"
      | "deferred_source_unavailable"
      | "deferred_source_changed"
      | "session_limit_reached"
      | "session_closed"
      | "session_setup_changed"
      | "audit_unavailable"
      | "context_not_restored"
      | "agent_not_configured"
      | "agent_unsupported"
      | "agent_unavailable"
      | "agent_sign_in_required"
      | "agent_startup_deadline"
      | "agent_exited"
      | "agent_operation_failed"
      | "sandbox_unavailable"
      | "environment_not_configured"
      | "environment_unavailable"
      | "model_unavailable"
      | "model_not_offered_by_provider"
      | "approval_mode_unavailable"
      | "approval_mode_uncertain"
      | "model_change_uncertain"
      | "submission_unresolved"
      | "project_not_found"
      | "plugin_limit_reached"
      | "revoked"
      | "owner_required"
      | "profile_required"
      | "profile_not_usable"
      | "model_account_missing"
      | "drive_policy_unenforceable"
      | "approval_mode_not_applied"
      | "model_change_not_applied"
      | "turn_running"
  }
  "projects.markSteersEvaluated": {
    params: Omit<ProjectsMarkSteersEvaluatedParams, "requestId">
    result: ProjectsMarkSteersEvaluatedResult
    requestId: true
    errors: "project_not_found"
  }
}

export const areaMethodNames = {
  SessionsCreate: "sessions.create",
  SessionsGet: "sessions.get",
  SessionsGetRecordsHead: "sessions.getRecordsHead",
  SessionsListRecords: "sessions.listRecords",
  SessionsList: "sessions.list",
  SessionsListAll: "sessions.listAll",
  SessionsSend: "sessions.send",
  SessionsSteer: "sessions.steer",
  TurnsRemove: "turns.remove",
  TurnsStop: "turns.stop",
  SessionsGetReceipt: "sessions.getReceipt",
  SessionsAddNote: "sessions.addNote",
  SessionsGetNote: "sessions.getNote",
  ReviewsAnswer: "reviews.answer",
  ReviewsRead: "reviews.read",
  QuestionsRead: "questions.read",
  QuestionsAnswer: "questions.answer",
  ReviewsCancel: "reviews.cancel",
  TimersPress: "timers.press",
  SessionsClose: "sessions.close",
  SessionsArchive: "sessions.archive",
  SessionsUnarchive: "sessions.unarchive",
  SessionsSetCompanion: "sessions.setCompanion",
  SessionsRemoveCompanion: "sessions.removeCompanion",
  SessionsRename: "sessions.rename",
  SessionsListDecisions: "sessions.listDecisions",
  DecisionsSetAutoPick: "decisions.setAutoPick",
  DecisionsExplain: "decisions.explain",
  DecisionsListSettled: "decisions.listSettled",
  DecisionsGetOverview: "decisions.getOverview",
  DecisionsGetHelper: "decisions.getHelper",
  DecisionsSetHelper: "decisions.setHelper",
  DecisionsGetHelperQueue: "decisions.getHelperQueue",
  DecisionsShowAnyway: "decisions.showAnyway",
  DecisionsDeleteHelperNote: "decisions.deleteHelperNote",
  ProjectsListRules: "projects.listRules",
  ProjectsChangeRule: "projects.changeRule",
  SessionsDelete: "sessions.delete",
  SessionsReorderTurns: "sessions.reorderTurns",
  AttachmentsBeginUpload: "attachments.beginUpload",
  AttachmentsWriteUpload: "attachments.writeUpload",
  SessionsSetApprovalMode: "sessions.setApprovalMode",
  SessionsGetCatalogHead: "sessions.getCatalogHead",
  SessionsListCatalog: "sessions.listCatalog",
  SessionsGetCatalogEntry: "sessions.getCatalogEntry",
  SessionsFollowView: "sessions.followView",
  TurnsFollowView: "turns.followView",
  SessionsFollowList: "sessions.followList",
  PermissionRulesList: "permissionRules.list",
  PermissionRulesRevoke: "permissionRules.revoke",
  ProjectsCreate: "projects.create",
  ProjectsList: "projects.list",
  ProjectsSetCoordinator: "projects.setCoordinator",
  ProjectsSetOwnBranches: "projects.setOwnBranches",
  ProjectsSetDefaults: "projects.setDefaults",
  ProjectsSetHome: "projects.setHome",
  ProjectsPackFolder: "projects.packFolder",
  ProjectsReadFolderPack: "projects.readFolderPack",
  ProjectsGetIcon: "projects.getIcon",
  ProjectsWriteFolderPack: "projects.writeFolderPack",
  ReplyStylesGet: "replyStyles.get",
  ReplyStylesSet: "replyStyles.set",
  StepAgentsGet: "stepAgents.get",
  StepAgentsSet: "stepAgents.set",
  SessionsFollow: "sessions.follow",
  SessionsGetEarlier: "sessions.getEarlier",
  SessionsGetIdentity: "sessions.getIdentity",
  SessionsGetTranscript: "sessions.getTranscript",
  SessionsSearchTranscript: "sessions.searchTranscript",
  AttachmentsRead: "attachments.read",
  SessionsGetActiveTurn: "sessions.getActiveTurn",
  SessionsSetModel: "sessions.setModel",
  SessionsSetAgent: "sessions.setAgent",
  SessionsStartFresh: "sessions.startFresh",
  SessionsGetSetup: "sessions.getSetup",
  SessionsAnswerSetup: "sessions.answerSetup",
  SessionsRetrySetup: "sessions.retrySetup",
  SessionsCloseSetup: "sessions.closeSetup",
  SessionsGetWork: "sessions.getWork",
  SessionsAddWork: "sessions.addWork",
  SessionsUndoWork: "sessions.undoWork",
  SessionsFork: "sessions.fork",
  SessionsGetWebhookCursor: "sessions.getWebhookCursor",
  SessionsResetWebhookCursor: "sessions.resetWebhookCursor",
  SessionsResetSandbox: "sessions.resetSandbox",
  VoiceGetStatus: "voice.getStatus",
  VoiceSetKey: "voice.setKey",
  VoiceDeleteKey: "voice.deleteKey",
  VoiceStartCall: "voice.startCall",
  VoiceCallTool: "voice.callTool",
  VoiceRenewCall: "voice.renewCall",
  VoiceEndCall: "voice.endCall",
  ChangesList: "changes.list",
  ChangesReadFile: "changes.readFile",
  ChangesGetGuide: "changes.getGuide",
  PullGuidesGet: "pullGuides.get",
  ChangesSetGuide: "changes.setGuide",
  ProjectFilesList: "projectFiles.list",
  ProjectFilesSearch: "projectFiles.search",
  ProjectFilesRead: "projectFiles.read",
  ProjectFilesGetBranch: "projectFiles.getBranch",
  ProjectsListBranches: "projects.listBranches",
  SessionsSetProfile: "sessions.setProfile",
  ScorecardGetOverview: "scorecard.getOverview",
  ScorecardListTools: "scorecard.listTools",
  ScorecardListMoreTools: "scorecard.listMoreTools",
  ScorecardListRuns: "scorecard.listRuns",
  ScorecardListMoreRuns: "scorecard.listMoreRuns",
  ScorecardListRules: "scorecard.listRules",
  ScorecardListSteers: "scorecard.listSteers",
  ScorecardListMoreSteers: "scorecard.listMoreSteers",
  ScorecardSendSteers: "scorecard.sendSteers",
  ProjectsMarkSteersEvaluated: "projects.markSteersEvaluated",
} as const
export const areaReadyMethods = [
  "sessions.create",
  "sessions.get",
  "sessions.getRecordsHead",
  "sessions.listRecords",
  "sessions.list",
  "sessions.listAll",
  "sessions.send",
  "sessions.steer",
  "turns.remove",
  "turns.stop",
  "sessions.getReceipt",
  "sessions.addNote",
  "sessions.getNote",
  "reviews.answer",
  "reviews.read",
  "questions.read",
  "questions.answer",
  "reviews.cancel",
  "timers.press",
  "sessions.close",
  "sessions.archive",
  "sessions.unarchive",
  "sessions.setCompanion",
  "sessions.removeCompanion",
  "sessions.rename",
  "sessions.listDecisions",
  "decisions.setAutoPick",
  "decisions.explain",
  "decisions.listSettled",
  "decisions.getOverview",
  "decisions.getHelper",
  "decisions.setHelper",
  "decisions.getHelperQueue",
  "decisions.showAnyway",
  "decisions.deleteHelperNote",
  "projects.listRules",
  "projects.changeRule",
  "sessions.delete",
  "sessions.reorderTurns",
  "attachments.beginUpload",
  "attachments.writeUpload",
  "sessions.setApprovalMode",
  "sessions.getCatalogHead",
  "sessions.listCatalog",
  "sessions.getCatalogEntry",
  "sessions.followView",
  "turns.followView",
  "sessions.followList",
  "permissionRules.list",
  "permissionRules.revoke",
  "projects.create",
  "projects.list",
  "projects.setCoordinator",
  "projects.setOwnBranches",
  "projects.setDefaults",
  "projects.setHome",
  "projects.packFolder",
  "projects.readFolderPack",
  "projects.getIcon",
  "projects.writeFolderPack",
  "replyStyles.get",
  "replyStyles.set",
  "stepAgents.get",
  "stepAgents.set",
  "sessions.follow",
  "sessions.getEarlier",
  "sessions.getIdentity",
  "sessions.getTranscript",
  "sessions.searchTranscript",
  "attachments.read",
  "sessions.getActiveTurn",
  "sessions.setModel",
  "sessions.setAgent",
  "sessions.startFresh",
  "sessions.getSetup",
  "sessions.answerSetup",
  "sessions.retrySetup",
  "sessions.closeSetup",
  "sessions.getWork",
  "sessions.addWork",
  "sessions.undoWork",
  "sessions.fork",
  "sessions.getWebhookCursor",
  "sessions.resetWebhookCursor",
  "sessions.resetSandbox",
  "voice.getStatus",
  "voice.setKey",
  "voice.deleteKey",
  "voice.startCall",
  "voice.callTool",
  "voice.renewCall",
  "voice.endCall",
  "changes.list",
  "changes.readFile",
  "changes.getGuide",
  "pullGuides.get",
  "changes.setGuide",
  "projectFiles.list",
  "projectFiles.search",
  "projectFiles.read",
  "projectFiles.getBranch",
  "projects.listBranches",
  "sessions.setProfile",
  "scorecard.getOverview",
  "scorecard.listTools",
  "scorecard.listMoreTools",
  "scorecard.listRuns",
  "scorecard.listMoreRuns",
  "scorecard.listRules",
  "scorecard.listSteers",
  "scorecard.listMoreSteers",
  "scorecard.sendSteers",
  "projects.markSteersEvaluated",
] as const
export const areaMethodGrants = {
  "sessions.create": "sessions.change",
  "sessions.get": "sessions.read",
  "sessions.getRecordsHead": "sessions.history",
  "sessions.listRecords": "sessions.history",
  "sessions.list": "sessions.read",
  "sessions.listAll": "sessions.read",
  "sessions.send": "sessions.change",
  "sessions.steer": "sessions.change",
  "turns.remove": "sessions.change",
  "turns.stop": "sessions.change",
  "sessions.getReceipt": "sessions.read",
  "sessions.addNote": "sessions.change",
  "sessions.getNote": "sessions.read",
  "reviews.answer": "sessions.change",
  "reviews.read": "sessions.read",
  "questions.read": "sessions.read",
  "questions.answer": "sessions.change",
  "reviews.cancel": "sessions.change",
  "timers.press": "sessions.change",
  "sessions.close": "sessions.change",
  "sessions.archive": "sessions.change",
  "sessions.unarchive": "sessions.change",
  "sessions.setCompanion": "sessions.change",
  "sessions.removeCompanion": "sessions.change",
  "sessions.rename": "sessions.change",
  "sessions.listDecisions": "sessions.read",
  "decisions.setAutoPick": "sessions.change",
  "decisions.explain": "sessions.change",
  "decisions.listSettled": "sessions.read",
  "decisions.getOverview": "sessions.read",
  "decisions.getHelper": "sessions.read",
  "decisions.setHelper": "sessions.change",
  "decisions.getHelperQueue": "sessions.read",
  "decisions.showAnyway": "sessions.change",
  "decisions.deleteHelperNote": "sessions.change",
  "projects.listRules": "projects.read",
  "projects.changeRule": "projects.change",
  "sessions.delete": "sessions.change",
  "sessions.reorderTurns": "sessions.change",
  "attachments.beginUpload": "artifacts.change",
  "attachments.writeUpload": "artifacts.change",
  "sessions.setApprovalMode": "sessions.change",
  "sessions.getCatalogHead": "sessions.history",
  "sessions.listCatalog": "sessions.history",
  "sessions.getCatalogEntry": "sessions.history",
  "sessions.followView": "sessions.read",
  "turns.followView": "sessions.read",
  "sessions.followList": "sessions.read",
  "permissionRules.list": "sessions.read",
  "permissionRules.revoke": "sessions.change",
  "projects.create": "projects.change",
  "projects.list": "projects.read",
  "projects.setCoordinator": "projects.change",
  "projects.setOwnBranches": "projects.change",
  "projects.setDefaults": "projects.change",
  "projects.setHome": "projects.change",
  "projects.packFolder": "projects.change",
  "projects.readFolderPack": "projects.read",
  "projects.getIcon": "projects.read",
  "projects.writeFolderPack": "projects.change",
  "replyStyles.get": "projects.read",
  "replyStyles.set": "projects.change",
  "stepAgents.get": "projects.read",
  "stepAgents.set": "projects.change",
  "sessions.follow": "sessions.read",
  "sessions.getEarlier": "sessions.read",
  "sessions.getIdentity": "sessions.history",
  "sessions.getTranscript": "sessions.history",
  "sessions.searchTranscript": "sessions.history",
  "attachments.read": "sessions.history",
  "sessions.getActiveTurn": "sessions.read",
  "sessions.setModel": "sessions.change",
  "sessions.setAgent": "sessions.change",
  "sessions.startFresh": "sessions.change",
  "sessions.getSetup": "sessions.read",
  "sessions.answerSetup": "sessions.change",
  "sessions.retrySetup": "sessions.change",
  "sessions.closeSetup": "sessions.change",
  "sessions.getWork": "sessions.read",
  "sessions.addWork": "sessions.change",
  "sessions.undoWork": "sessions.change",
  "sessions.fork": "sessions.change",
  "sessions.getWebhookCursor": "sessions.manage",
  "sessions.resetWebhookCursor": "sessions.manage",
  "sessions.resetSandbox": "sessions.change",
  "voice.getStatus": "voice.manage",
  "voice.setKey": "voice.manage",
  "voice.deleteKey": "voice.manage",
  "voice.startCall": "voice.change",
  "voice.callTool": "voice.read",
  "voice.renewCall": "voice.change",
  "voice.endCall": "voice.change",
  "changes.list": "projects.read",
  "changes.readFile": "projects.read",
  "changes.getGuide": "projects.read",
  "pullGuides.get": "issues.manage",
  "changes.setGuide": "projects.change",
  "projectFiles.list": "projects.read",
  "projectFiles.search": "projects.read",
  "projectFiles.read": "projects.read",
  "projectFiles.getBranch": "projects.read",
  "projects.listBranches": "projects.read",
  "sessions.setProfile": "sessions.change",
  "scorecard.getOverview": "sessions.read",
  "scorecard.listTools": "sessions.read",
  "scorecard.listMoreTools": "sessions.read",
  "scorecard.listRuns": "sessions.read",
  "scorecard.listMoreRuns": "sessions.read",
  "scorecard.listRules": "sessions.read",
  "scorecard.listSteers": "sessions.read",
  "scorecard.listMoreSteers": "sessions.read",
  "scorecard.sendSteers": "sessions.change",
  "projects.markSteersEvaluated": "projects.change",
} as const
export const areaEventNames = {
  ReviewsWaitingChanged: "reviews.waitingChanged",
  ProjectsRuleChanged: "projects.ruleChanged",
} as const
