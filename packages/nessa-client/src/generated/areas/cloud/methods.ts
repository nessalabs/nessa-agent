/* eslint-disable */
/* Generated from protocol/product/manifest.json. Do not edit. */
import type {
  AccountKeyAcceptReplacedParams,
  AccountKeyApproveParams,
  AccountKeyChangeResult,
  AccountKeyConfirmRequestParams,
  AccountKeyCreateParams,
  AccountKeyDenyParams,
  AccountKeyListApprovalsParams,
  AccountKeyListApprovalsResult,
  AccountKeyListDevicesParams,
  AccountKeyListDevicesResult,
  AccountKeyListUnlocksParams,
  AccountKeyListUnlocksResult,
  AccountKeyRecoverParams,
  AccountKeyRemoveDeviceParams,
  AccountKeyReplaceCodeParams,
  AccountKeyRequestParams,
  AccountKeySetNessaHelpParams,
  AccountKeySetServerAccessParams,
  AccountKeySignOutDeviceParams,
  AccountKeyStartOverParams,
  AccountKeyStatus,
  CloudUsage,
  CopiesChangeResult,
  CopiesFindParams,
  CopiesFindResult,
  CopiesListComputersParams,
  CopiesListComputersResult,
  CopiesListParams,
  CopiesListResult,
  CopiesReadParams,
  CopiesReadResult,
  CopiesSetArtifactParams,
  CopiesSetParams,
  CopiesStatus,
  DocsChangeParams,
  DocsChangeResult,
  DocsGetPartParams,
  DocsGetPartResult,
  DocsGetPersonKeyResult,
  DocsJoinParams,
  DocsJoinResult,
  DocsKeepParams,
  DocsKeepResult,
  DocsLeaveParams,
  DocsSaveVersionParams,
  DocsSaveVersionResult,
  DocsSetPresenceParams,
  NessaCloudDeadLettersResult,
  NessaCloudHooksListResult,
  NessaCloudStatus,
  PageArtifactResult,
  PageChangeResult,
  PagePersonResult,
  PagesCloseDraftParams,
  PagesCopyParams,
  PagesCreateArtifactParams,
  PagesDeleteParams,
  PagesDeleteResult,
  PagesFindByArtifactParams,
  PagesFindByArtifactResult,
  PagesGetParams,
  PagesGetResult,
  PagesGetStandingParams,
  PagesGetStandingResult,
  PagesInviteParams,
  PagesListParams,
  PagesListPeopleParams,
  PagesListPeopleResult,
  PagesListReleasesParams,
  PagesListReleasesResult,
  PagesListResult,
  PagesListSavesParams,
  PagesListSavesResult,
  PagesListVisitsParams,
  PagesListVisitsResult,
  PagesPublishDraftParams,
  PagesPublishParams,
  PagesRemovePersonParams,
  PagesRemovePersonResult,
  PagesReplaceLinkParams,
  PagesRestoreReleaseParams,
  PagesRestoreSaveParams,
  PagesRestoreSaveResult,
  PagesSetAccessParams,
  PagesSetLiveParams,
  PagesSetOptionsParams,
  PagesSetRoleParams,
  PagesSetServerUnlockParams,
  PagesUnpublishParams,
  WebhooksCreateParams,
  WebhooksCreateResult,
  WebhooksRemoveDeadLetterParams,
  WebhooksRevokeParams,
  WebhooksSetSigningSecretParams,
} from "./types.js"
import type { EmptyResult } from "../shared/types.js"

export interface AreaMethods {
  "cloud.getStatus": {
    params: Record<string, never>
    result: NessaCloudStatus
    errors: "vault_locked" | "cloud_not_set_up"
  }
  "cloud.signIn": {
    params: Record<string, never>
    result: NessaCloudStatus
    errors:
      | "vault_locked"
      | "cloud_not_set_up"
      | "audit_unavailable"
      | "cloud_sign_in_unavailable"
  }
  "cloud.cancelSignIn": {
    params: Record<string, never>
    result: NessaCloudStatus
    errors: "vault_locked" | "cloud_not_set_up" | "audit_unavailable"
  }
  "cloud.disconnect": {
    params: Record<string, never>
    result: NessaCloudStatus
    errors: "vault_locked" | "cloud_not_set_up" | "audit_unavailable"
  }
  "webhooks.list": {
    params: Record<string, never>
    result: NessaCloudHooksListResult
    errors:
      "cloud_not_set_up" | "vault_locked" | "cloud_not_connected" | "cloud_unreachable"
  }
  "webhooks.create": {
    params: WebhooksCreateParams
    result: WebhooksCreateResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
      | "hook_limit_reached"
      | "session_not_found"
      | "webhooks_paused"
  }
  "webhooks.setSigningSecret": {
    params: WebhooksSetSigningSecretParams
    result: NessaCloudHooksListResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
      | "hook_limit_reached"
      | "hook_not_found"
  }
  "webhooks.revoke": {
    params: WebhooksRevokeParams
    result: NessaCloudHooksListResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
      | "hook_limit_reached"
      | "hook_not_found"
      | "webhooks_paused"
  }
  "webhooks.listDeadLetters": {
    params: Record<string, never>
    result: NessaCloudDeadLettersResult
    errors:
      "cloud_not_set_up" | "vault_locked" | "cloud_not_connected" | "cloud_unreachable"
  }
  "webhooks.removeDeadLetter": {
    params: WebhooksRemoveDeadLetterParams
    result: NessaCloudDeadLettersResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
      | "dead_letter_not_found"
  }
  "docs.join": {
    params: DocsJoinParams
    result: DocsJoinResult
    errors:
      | "artifact_not_found"
      | "not_a_document"
      | "missing_changes"
      | "invalid_change"
      | "doc_too_large"
      | "live_limit_reached"
      | "live_ended"
      | "version_limit_reached"
  }
  "docs.keep": {
    params: DocsKeepParams
    result: DocsKeepResult
    errors:
      | "artifact_not_found"
      | "not_a_document"
      | "doc_too_large"
      | "live_limit_reached"
      | "live_ended"
      | "version_limit_reached"
  }
  "docs.getPersonKey": {
    params: Record<string, never>
    result: DocsGetPersonKeyResult
    errors: never
  }
  "docs.getPart": {
    params: DocsGetPartParams
    result: DocsGetPartResult
    errors: "live_ended"
  }
  "docs.change": {
    params: DocsChangeParams
    result: DocsChangeResult
    errors:
      | "artifact_not_found"
      | "read_only"
      | "missing_changes"
      | "invalid_change"
      | "doc_too_large"
      | "live_limit_reached"
      | "live_ended"
      | "version_limit_reached"
  }
  "docs.setPresence": {
    params: DocsSetPresenceParams
    result: EmptyResult
    errors:
      | "artifact_not_found"
      | "read_only"
      | "doc_too_large"
      | "live_limit_reached"
      | "live_ended"
  }
  "docs.saveVersion": {
    params: DocsSaveVersionParams
    result: DocsSaveVersionResult
    errors:
      | "artifact_not_found"
      | "read_only"
      | "doc_too_large"
      | "live_ended"
      | "version_limit_reached"
  }
  "docs.leave": { params: DocsLeaveParams; result: EmptyResult; errors: never }
  "pages.list": {
    params: PagesListParams
    result: PagesListResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
  }
  "pages.findByArtifact": {
    params: PagesFindByArtifactParams
    result: PagesFindByArtifactResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "artifact_not_found"
  }
  "pages.get": {
    params: PagesGetParams
    result: PagesGetResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
  }
  "pages.listReleases": {
    params: PagesListReleasesParams
    result: PagesListReleasesResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
  }
  "pages.listSaves": {
    params: PagesListSavesParams
    result: PagesListSavesResult
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "save_not_found"
  }
  "pages.listVisits": {
    params: PagesListVisitsParams
    result: PagesListVisitsResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
  }
  "pages.publish": {
    params: Omit<PagesPublishParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "release_not_found"
      | "username_needed"
      | "address_taken"
      | "shared_content_stays"
      | "already_published"
  }
  "pages.restoreRelease": {
    params: Omit<PagesRestoreReleaseParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "release_not_found"
      | "shared_content_stays"
      | "not_live"
  }
  "pages.restoreSave": {
    params: Omit<PagesRestoreSaveParams, "requestId">
    result: PagesRestoreSaveResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "save_not_found"
  }
  "pages.setAccess": {
    params: Omit<PagesSetAccessParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "release_not_found"
      | "username_needed"
      | "address_taken"
      | "shared_content_stays"
      | "not_live"
  }
  "pages.replaceLink": {
    params: Omit<PagesReplaceLinkParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "not_live"
  }
  "pages.setOptions": {
    params: Omit<PagesSetOptionsParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "shared_content_stays"
  }
  "pages.setLive": {
    params: Omit<PagesSetLiveParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "artifact_not_found"
  }
  "pages.setServerUnlock": {
    params: Omit<PagesSetServerUnlockParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors: never
  }
  "pages.unpublish": {
    params: Omit<PagesUnpublishParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "not_live"
  }
  "pages.delete": {
    params: Omit<PagesDeleteParams, "requestId">
    result: PagesDeleteResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
  }
  "pages.invite": {
    params: Omit<PagesInviteParams, "requestId">
    result: PagePersonResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "person_not_found"
      | "already_invited"
  }
  "pages.setRole": {
    params: Omit<PagesSetRoleParams, "requestId">
    result: PagePersonResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "person_not_found"
  }
  "pages.removePerson": {
    params: Omit<PagesRemovePersonParams, "requestId">
    result: PagesRemovePersonResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "person_not_found"
  }
  "pages.publishDraft": {
    params: Omit<PagesPublishDraftParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "draft_not_found"
      | "release_not_found"
      | "person_not_found"
  }
  "pages.closeDraft": {
    params: Omit<PagesCloseDraftParams, "requestId">
    result: PageChangeResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "draft_not_found"
      | "release_not_found"
  }
  "pages.listPeople": {
    params: PagesListPeopleParams
    result: PagesListPeopleResult
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
  }
  "pages.copy": {
    params: Omit<PagesCopyParams, "requestId">
    result: PageArtifactResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "folder_not_found"
      | "project_not_found"
      | "library_limit_reached"
      | "version_limit_reached"
      | "release_not_found"
      | "copies_off"
  }
  "pages.createArtifact": {
    params: Omit<PagesCreateArtifactParams, "requestId">
    result: PageArtifactResult
    requestId: true
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "page_changed"
      | "access_changed"
      | "page_limit_reached"
      | "publishing_paused"
      | "page_stopped"
      | "publish_unconfirmed"
      | "audit_unavailable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_publishable"
      | "page_too_large"
      | "folder_not_found"
      | "project_not_found"
      | "library_limit_reached"
      | "version_limit_reached"
      | "unpublished_versions"
      | "release_not_found"
      | "copies_off"
  }
  "pages.getStanding": {
    params: PagesGetStandingParams
    result: PagesGetStandingResult
    errors:
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "page_not_found"
      | "page_role_too_low"
      | "artifact_not_found"
      | "release_not_found"
      | "page_changed"
  }
  "copies.getStatus": {
    params: Record<string, never>
    result: CopiesStatus
    errors:
      "cloud_not_set_up" | "vault_locked" | "cloud_not_connected" | "cloud_unreachable"
  }
  "copies.set": {
    params: Omit<CopiesSetParams, "requestId">
    result: CopiesChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
  }
  "copies.setArtifact": {
    params: Omit<CopiesSetArtifactParams, "requestId">
    result: CopiesChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "artifact_not_found"
      | "not_copyable"
  }
  "copies.listComputers": {
    params: CopiesListComputersParams
    result: CopiesListComputersResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
  }
  "copies.list": {
    params: CopiesListParams
    result: CopiesListResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "computer_not_found"
  }
  "copies.find": {
    params: CopiesFindParams
    result: CopiesFindResult
    errors:
      "cloud_not_set_up" | "vault_locked" | "cloud_not_connected" | "cloud_unreachable"
  }
  "copies.read": {
    params: CopiesReadParams
    result: CopiesReadResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "computer_not_found"
      | "copy_not_found"
      | "copy_unreadable"
  }
  "accountKey.getStatus": {
    params: Record<string, never>
    result: AccountKeyStatus
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
  }
  "accountKey.create": {
    params: Omit<AccountKeyCreateParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "account_key_exists"
      | "recovery_code_missing"
      | "nessa_cannot_help"
  }
  "accountKey.requestApproval": {
    params: Omit<AccountKeyRequestParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "account_key_exists"
      | "approval_not_found"
  }
  "accountKey.confirmRequest": {
    params: Omit<AccountKeyConfirmRequestParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "approval_not_found"
      | "approval_number_wrong"
  }
  "accountKey.cancelRequest": {
    params: Omit<AccountKeyRequestParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "approval_not_found"
  }
  "accountKey.listApprovals": {
    params: AccountKeyListApprovalsParams
    result: AccountKeyListApprovalsResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
  }
  "accountKey.approve": {
    params: Omit<AccountKeyApproveParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "approval_not_found"
      | "approval_number_wrong"
      | "recovery_code_needed"
  }
  "accountKey.deny": {
    params: Omit<AccountKeyDenyParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "approval_not_found"
      | "recovery_code_needed"
  }
  "accountKey.recover": {
    params: Omit<AccountKeyRecoverParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "account_key_exists"
      | "recovery_code_missing"
      | "recovery_code_wrong"
  }
  "accountKey.recoverWithNessa": {
    params: Omit<AccountKeyRequestParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "account_key_exists"
      | "nessa_cannot_help"
  }
  "accountKey.listDevices": {
    params: AccountKeyListDevicesParams
    result: AccountKeyListDevicesResult
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
  }
  "accountKey.removeDevice": {
    params: Omit<AccountKeyRemoveDeviceParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "device_not_found"
      | "last_device"
      | "recovery_code_missing"
      | "recovery_code_needed"
      | "recovery_code_wrong"
  }
  "accountKey.signOutDevice": {
    params: Omit<AccountKeySignOutDeviceParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "audit_unavailable"
  }
  "accountKey.replaceCode": {
    params: Omit<AccountKeyReplaceCodeParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "recovery_code_missing"
      | "recovery_code_needed"
      | "recovery_code_wrong"
  }
  "accountKey.acceptReplaced": {
    params: Omit<AccountKeyAcceptReplacedParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "account_key_exists"
  }
  "accountKey.startOver": {
    params: Omit<AccountKeyStartOverParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "account_key_exists"
      | "not_confirmed"
      | "recovery_code_missing"
  }
  "accountKey.setServerAccess": {
    params: Omit<AccountKeySetServerAccessParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "not_confirmed"
      | "recovery_code_missing"
  }
  "accountKey.setNessaHelp": {
    params: Omit<AccountKeySetNessaHelpParams, "requestId">
    result: AccountKeyChangeResult
    requestId: true
    errors:
      | "cloud_not_set_up"
      | "vault_locked"
      | "cloud_not_connected"
      | "cloud_unreachable"
      | "account_key_missing"
      | "account_key_replaced"
      | "audit_unavailable"
      | "not_confirmed"
      | "nessa_cannot_help"
  }
  "accountKey.listUnlocks": {
    params: AccountKeyListUnlocksParams
    result: AccountKeyListUnlocksResult
    errors: never
  }
  "cloud.getUsage": {
    params: Record<string, never>
    result: CloudUsage
    errors:
      "cloud_not_set_up" | "vault_locked" | "cloud_not_connected" | "cloud_unreachable"
  }
}

export const areaMethodNames = {
  CloudGetStatus: "cloud.getStatus",
  CloudSignIn: "cloud.signIn",
  CloudCancelSignIn: "cloud.cancelSignIn",
  CloudDisconnect: "cloud.disconnect",
  WebhooksList: "webhooks.list",
  WebhooksCreate: "webhooks.create",
  WebhooksSetSigningSecret: "webhooks.setSigningSecret",
  WebhooksRevoke: "webhooks.revoke",
  WebhooksListDeadLetters: "webhooks.listDeadLetters",
  WebhooksRemoveDeadLetter: "webhooks.removeDeadLetter",
  DocsJoin: "docs.join",
  DocsKeep: "docs.keep",
  DocsGetPersonKey: "docs.getPersonKey",
  DocsGetPart: "docs.getPart",
  DocsChange: "docs.change",
  DocsSetPresence: "docs.setPresence",
  DocsSaveVersion: "docs.saveVersion",
  DocsLeave: "docs.leave",
  PagesList: "pages.list",
  PagesFindByArtifact: "pages.findByArtifact",
  PagesGet: "pages.get",
  PagesListReleases: "pages.listReleases",
  PagesListSaves: "pages.listSaves",
  PagesListVisits: "pages.listVisits",
  PagesPublish: "pages.publish",
  PagesRestoreRelease: "pages.restoreRelease",
  PagesRestoreSave: "pages.restoreSave",
  PagesSetAccess: "pages.setAccess",
  PagesReplaceLink: "pages.replaceLink",
  PagesSetOptions: "pages.setOptions",
  PagesSetLive: "pages.setLive",
  PagesSetServerUnlock: "pages.setServerUnlock",
  PagesUnpublish: "pages.unpublish",
  PagesDelete: "pages.delete",
  PagesInvite: "pages.invite",
  PagesSetRole: "pages.setRole",
  PagesRemovePerson: "pages.removePerson",
  PagesPublishDraft: "pages.publishDraft",
  PagesCloseDraft: "pages.closeDraft",
  PagesListPeople: "pages.listPeople",
  PagesCopy: "pages.copy",
  PagesCreateArtifact: "pages.createArtifact",
  PagesGetStanding: "pages.getStanding",
  CopiesGetStatus: "copies.getStatus",
  CopiesSet: "copies.set",
  CopiesSetArtifact: "copies.setArtifact",
  CopiesListComputers: "copies.listComputers",
  CopiesList: "copies.list",
  CopiesFind: "copies.find",
  CopiesRead: "copies.read",
  AccountKeyGetStatus: "accountKey.getStatus",
  AccountKeyCreate: "accountKey.create",
  AccountKeyRequestApproval: "accountKey.requestApproval",
  AccountKeyConfirmRequest: "accountKey.confirmRequest",
  AccountKeyCancelRequest: "accountKey.cancelRequest",
  AccountKeyListApprovals: "accountKey.listApprovals",
  AccountKeyApprove: "accountKey.approve",
  AccountKeyDeny: "accountKey.deny",
  AccountKeyRecover: "accountKey.recover",
  AccountKeyRecoverWithNessa: "accountKey.recoverWithNessa",
  AccountKeyListDevices: "accountKey.listDevices",
  AccountKeyRemoveDevice: "accountKey.removeDevice",
  AccountKeySignOutDevice: "accountKey.signOutDevice",
  AccountKeyReplaceCode: "accountKey.replaceCode",
  AccountKeyAcceptReplaced: "accountKey.acceptReplaced",
  AccountKeyStartOver: "accountKey.startOver",
  AccountKeySetServerAccess: "accountKey.setServerAccess",
  AccountKeySetNessaHelp: "accountKey.setNessaHelp",
  AccountKeyListUnlocks: "accountKey.listUnlocks",
  CloudGetUsage: "cloud.getUsage",
} as const
export const areaReadyMethods = [
  "cloud.getStatus",
  "cloud.signIn",
  "cloud.cancelSignIn",
  "cloud.disconnect",
  "webhooks.list",
  "webhooks.create",
  "webhooks.setSigningSecret",
  "webhooks.revoke",
  "webhooks.listDeadLetters",
  "webhooks.removeDeadLetter",
  "docs.join",
  "docs.keep",
  "docs.getPersonKey",
  "docs.getPart",
  "docs.change",
  "docs.setPresence",
  "docs.saveVersion",
  "docs.leave",
  "pages.list",
  "pages.findByArtifact",
  "pages.get",
  "pages.listReleases",
  "pages.listSaves",
  "pages.listVisits",
  "pages.publish",
  "pages.restoreRelease",
  "pages.restoreSave",
  "pages.setAccess",
  "pages.replaceLink",
  "pages.setOptions",
  "pages.setLive",
  "pages.setServerUnlock",
  "pages.unpublish",
  "pages.delete",
  "pages.invite",
  "pages.setRole",
  "pages.removePerson",
  "pages.publishDraft",
  "pages.closeDraft",
  "pages.listPeople",
  "pages.copy",
  "pages.createArtifact",
  "pages.getStanding",
  "copies.getStatus",
  "copies.set",
  "copies.setArtifact",
  "copies.listComputers",
  "copies.list",
  "copies.find",
  "copies.read",
  "accountKey.getStatus",
  "accountKey.create",
  "accountKey.requestApproval",
  "accountKey.confirmRequest",
  "accountKey.cancelRequest",
  "accountKey.listApprovals",
  "accountKey.approve",
  "accountKey.deny",
  "accountKey.recover",
  "accountKey.recoverWithNessa",
  "accountKey.listDevices",
  "accountKey.removeDevice",
  "accountKey.signOutDevice",
  "accountKey.replaceCode",
  "accountKey.acceptReplaced",
  "accountKey.startOver",
  "accountKey.setServerAccess",
  "accountKey.setNessaHelp",
  "accountKey.listUnlocks",
  "cloud.getUsage",
] as const
export const areaMethodGrants = {
  "cloud.getStatus": "cloud.manage",
  "cloud.signIn": "cloud.manage",
  "cloud.cancelSignIn": "cloud.manage",
  "cloud.disconnect": "cloud.manage",
  "webhooks.list": "cloud.manage",
  "webhooks.create": "cloud.manage",
  "webhooks.setSigningSecret": "cloud.manage",
  "webhooks.revoke": "cloud.manage",
  "webhooks.listDeadLetters": "cloud.manage",
  "webhooks.removeDeadLetter": "cloud.manage",
  "docs.join": "docs.read",
  "docs.keep": "docs.read",
  "docs.getPersonKey": "docs.read",
  "docs.getPart": "docs.read",
  "docs.change": "docs.change",
  "docs.setPresence": "docs.read",
  "docs.saveVersion": "docs.change",
  "docs.leave": "docs.read",
  "pages.list": "pages.read",
  "pages.findByArtifact": "pages.read",
  "pages.get": "pages.read",
  "pages.listReleases": "pages.read",
  "pages.listSaves": "pages.read",
  "pages.listVisits": "pages.read",
  "pages.publish": "pages.publish",
  "pages.restoreRelease": "pages.publish",
  "pages.restoreSave": "pages.publish",
  "pages.setAccess": "pages.share",
  "pages.replaceLink": "pages.share",
  "pages.setOptions": "pages.share",
  "pages.setLive": "pages.share",
  "pages.setServerUnlock": "pages.share",
  "pages.unpublish": "pages.publish",
  "pages.delete": "pages.publish",
  "pages.invite": "pages.share",
  "pages.setRole": "pages.share",
  "pages.removePerson": "pages.share",
  "pages.publishDraft": "pages.publish",
  "pages.closeDraft": "pages.publish",
  "pages.listPeople": "pages.read",
  "pages.copy": "pages.publish",
  "pages.createArtifact": "pages.publish",
  "pages.getStanding": "pages.read",
  "copies.getStatus": "copies.read",
  "copies.set": "copies.change",
  "copies.setArtifact": "copies.change",
  "copies.listComputers": "copies.read",
  "copies.list": "copies.read",
  "copies.find": "copies.read",
  "copies.read": "copies.read",
  "accountKey.getStatus": "accountKey.read",
  "accountKey.create": "accountKey.change",
  "accountKey.requestApproval": "accountKey.change",
  "accountKey.confirmRequest": "accountKey.change",
  "accountKey.cancelRequest": "accountKey.change",
  "accountKey.listApprovals": "accountKey.read",
  "accountKey.approve": "accountKey.change",
  "accountKey.deny": "accountKey.change",
  "accountKey.recover": "accountKey.change",
  "accountKey.recoverWithNessa": "accountKey.change",
  "accountKey.listDevices": "accountKey.read",
  "accountKey.removeDevice": "accountKey.change",
  "accountKey.signOutDevice": "accountKey.change",
  "accountKey.replaceCode": "accountKey.change",
  "accountKey.acceptReplaced": "accountKey.change",
  "accountKey.startOver": "accountKey.change",
  "accountKey.setServerAccess": "accountKey.change",
  "accountKey.setNessaHelp": "accountKey.change",
  "accountKey.listUnlocks": "accountKey.read",
  "cloud.getUsage": "cloud.manage",
} as const
