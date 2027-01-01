/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
export type AreaShapeName =
  | "ArtifactCommentResult"
  | "ArtifactFolder"
  | "ArtifactLibraryCursor"
  | "ArtifactLibraryRow"
  | "ArtifactPlacement"
  | "ArtifactReach"
  | "ArtifactSession"
  | "ArtifactsAddVersionResult"
  | "ArtifactsCreateResult"
  | "ArtifactsFollowed"
  | "ArtifactsGetResult"
  | "ArtifactsListRepliesResult"
  | "ArtifactsListResult"
  | "ArtifactsListSessionsResult"
  | "ArtifactsListVersionsResult"
  | "ArtifactsMarkOpenedResult"
  | "ArtifactsReadResult"
  | "DefinitionChanged"
  | "DefinitionFieldFate"
  | "DefinitionFieldReport"
  | "DefinitionFileAbout"
  | "DefinitionFound"
  | "DefinitionFoundReady"
  | "DefinitionInvalidDetails"
  | "DefinitionKind"
  | "DefinitionLook"
  | "DefinitionNumbers"
  | "DefinitionProblem"
  | "DefinitionRuns"
  | "DefinitionSkill"
  | "DefinitionSource"
  | "DefinitionStanding"
  | "DefinitionSummary"
  | "DefinitionTurn"
  | "DefinitionTurnOutcome"
  | "DefinitionVersion"
  | "DefinitionsConvertResult"
  | "DefinitionsGetResult"
  | "DefinitionsListFoundResult"
  | "DefinitionsListNumbersResult"
  | "DefinitionsListResult"
  | "DefinitionsListTurnsResult"
  | "DefinitionsListVersionsResult"
  | "DefinitionsReadFileResult"
  | "FolderChangeResult"
  | "FolderPlacement"
  | "FoldersListResult"
  | "GithubAccount"
  | "GithubAddCommentResult"
  | "GithubAddReactionResult"
  | "GithubCode"
  | "GithubConnectEnd"
  | "GithubConnectState"
  | "GithubConnection"
  | "GithubCreateIssueResult"
  | "GithubFeedCheckRun"
  | "GithubFeedComment"
  | "GithubFeedIssue"
  | "GithubFeedPull"
  | "GithubFindPullResult"
  | "GithubFoundPull"
  | "GithubGetDescriptionResult"
  | "GithubGetFeedResult"
  | "GithubGetPullResult"
  | "GithubListCommentsResult"
  | "GithubListIssuesResult"
  | "GithubListPullFilesResult"
  | "GithubListRepositoriesResult"
  | "GithubLiveEvents"
  | "GithubMergePullResult"
  | "GithubPullFile"
  | "GithubPullReview"
  | "GithubRemoveReactionResult"
  | "GithubRepository"
  | "InstalledPlugin"
  | "Issue"
  | "IssueActor"
  | "IssueAssignment"
  | "IssueCard"
  | "IssueChildrenCursor"
  | "IssueCounts"
  | "IssueCursor"
  | "IssueDecision"
  | "IssueEntry"
  | "IssueEvent"
  | "IssueExternal"
  | "IssueGithubCheck"
  | "IssueGithubIssue"
  | "IssueGithubMark"
  | "IssueGithubPull"
  | "IssueGithubReads"
  | "IssueIntent"
  | "IssueOpenedValues"
  | "IssuePriority"
  | "IssueProjectCount"
  | "IssueProvidersCheckResult"
  | "IssueProvidersCloseIssueResult"
  | "IssueSlotPage"
  | "IssueSourceResult"
  | "IssueSourceState"
  | "IssueStatus"
  | "IssueSyncStatus"
  | "IssuesAddCommentResult"
  | "IssuesCallSlotResult"
  | "IssuesCreateResult"
  | "IssuesFollowed"
  | "IssuesGetGithubResult"
  | "IssuesGetResult"
  | "IssuesGetTextResult"
  | "IssuesListChildrenResult"
  | "IssuesListResult"
  | "IssuesOpenSlotResult"
  | "IssuesSetExternalLinkResult"
  | "IssuesSetHelperResult"
  | "IssuesSetLeadResult"
  | "IssuesSetStatusResult"
  | "IssuesSyncSourceResult"
  | "IssuesUpdateResult"
  | "KeptPage"
  | "KeptPagesFollowed"
  | "LibraryChangeResult"
  | "McpAppsCallToolResult"
  | "McpAppsGetResourceResult"
  | "McpAppsSendMessageResult"
  | "McpAuthorizationPhase"
  | "McpInspectedTool"
  | "McpInspectedUi"
  | "McpRemoteObservation"
  | "McpServerAuthorization"
  | "McpServerKind"
  | "McpServerListEntry"
  | "McpServerProblemCode"
  | "McpServersAuditUnavailableDetails"
  | "McpServersAuthorizeResult"
  | "McpServersCheckResult"
  | "McpServersConfigTooLargeDetails"
  | "McpServersErrorCode"
  | "McpServersInspectCut"
  | "McpServersInvalidDetails"
  | "McpServersListResult"
  | "McpServersRevisionConflictDetails"
  | "McpServersRevokeResult"
  | "McpServersStorageUnavailableDetails"
  | "McpServersWriteResult"
  | "McpUiCsp"
  | "McpUiPermissions"
  | "PluginCatalogueEntry"
  | "PluginCatalogueTrust"
  | "PluginCommand"
  | "PluginDesktopRequest"
  | "PluginDigest"
  | "PluginPackage"
  | "PluginPackageAsset"
  | "PluginPackageResult"
  | "PluginRecord"
  | "PluginRecordCursor"
  | "PluginReview"
  | "PluginRight"
  | "PluginServer"
  | "PluginServerRuntime"
  | "PluginSetupView"
  | "PluginSource"
  | "PluginTool"
  | "PluginTransfer"
  | "PluginTrust"
  | "PluginView"
  | "PluginViewOpens"
  | "PluginViewPlace"
  | "PluginsBeginTransferResult"
  | "PluginsGetPermissionsResult"
  | "PluginsInstallResult"
  | "PluginsIssueCredentialResult"
  | "PluginsListCatalogResult"
  | "PluginsListResult"
  | "PluginsListTrustedResult"
  | "PluginsReadTransferResult"
  | "PluginsRevokeCredentialsResult"
  | "PluginsRevokeTrustResult"
  | "PluginsSetPermissionResult"
  | "PluginsSetPinnedResult"
  | "PluginsSetSourceBlockedResult"
  | "PluginsSetVersionApprovedResult"
  | "PluginsStopSessionsResult"
  | "PluginsUninstallResult"
  | "PluginsUpdateResult"
  | "PluginsWriteTransferResult"
  | "ProviderBoard"
  | "ProviderBoardCard"
  | "ProviderCloseOutcome"
  | "ProviderIssueComment"
  | "ProviderIssueDiscussion"
  | "ProviderReviewDiscussion"
  | "ProviderReviewFile"
  | "ProviderReviewLifecycle"
  | "ProviderReviewLine"
  | "ProviderReviewRevision"
  | "ProviderReviewSide"
  | "ProviderReviewSummary"
  | "RecordsDeleteResult"
  | "RecordsGetResult"
  | "RecordsListResult"
  | "RecordsSetResult"
  | "WorkflowForm"
  | "WorkflowGap"
  | "WorkflowLink"
  | "WorkflowMissing"
  | "WorkflowPlace"
  | "WorkflowRun"
  | "WorkflowRunStanding"
  | "WorkflowRunStep"
  | "WorkflowRunSummary"
  | "WorkflowRunsGetStepResult"
  | "WorkflowRunsListResult"
  | "WorkflowScheduleOff"
  | "WorkflowStarts"
  | "WorkflowStep"
  | "WorkflowStepFailure"
  | "WorkflowStepKind"
  | "WorkflowStepStanding"
  | "WorkflowSummary"
  | "WorkflowWay"
  | "WorkflowsGetResult"
  | "WorkflowsListResult"
  | "WorkflowsRunScriptResult"
  | "WorkflowsSaveResult"
export const areaShapeSources: Readonly<Record<AreaShapeName, string>> = {
  ArtifactCommentResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"comment":{"$ref":"ArtifactComment"},"revision":{"type":["integer"],"minimum":1}},"required":["requestId","comment","revision"]}',
  ArtifactFolder:
    '{"type":["object"],"additionalProperties":false,"properties":{"folderId":{"$ref":"ArtifactFolderId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"},"projectId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"reach":{"$ref":"ArtifactReach"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["folderId","name","place","reach","revision"]}',
  ArtifactLibraryCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"seq":{"type":["integer"],"minimum":1},"atMs":{"type":["integer"],"minimum":0}},"required":["incarnation","seq"]}',
  ArtifactLibraryRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"mediaType":{"type":["string"],"minLength":3,"maxLength":127,"x-utf8MaxBytes":127},"kind":{"$ref":"ArtifactKind"},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"version":{"$ref":"ArtifactVersion"},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"recordedAtMs":{"type":["integer"],"minimum":0},"publisher":{"$ref":"ArtifactActorKind"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"reach":{"$ref":"ArtifactReach"},"projectId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"place":{"$ref":"ArtifactPlace"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"sessionTitle":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"openedAtMs":{"type":["integer"],"minimum":0},"recentAtMs":{"type":["integer"],"minimum":0}},"required":["artifactId","name","mediaType","kind","size","version","digest","recordedAtMs","publisher","reach","revision"]}',
  ArtifactPlacement:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["requestId","artifactId","name","place","revision"]}',
  ArtifactReach: '{"type":["string"],"enum":["own","group","share"]}',
  ArtifactSession:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"made":{"type":["boolean"]},"linkedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["sessionId","made","linkedAtMs"]}',
  ArtifactsAddVersionResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"revision":{"type":["integer"],"minimum":1}},"required":["requestId","artifactId","version","revision"]}',
  ArtifactsCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"}},"required":["requestId","sessionId","artifactId","version"]}',
  ArtifactsFollowed:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"$ref":"ArtifactVersion"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["version","revision"]}',
  ArtifactsGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifact":{"$ref":"SessionArtifact"},"revision":{"type":["integer"],"minimum":1}},"required":["artifact","revision"]}',
  ArtifactsListRepliesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"commentId":{"$ref":"ArtifactCommentId"},"items":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactCommentReply"}},"next":{"$ref":"ArtifactCommentCursor"},"revision":{"type":["integer"],"minimum":1}},"required":["artifactId","commentId","items","revision"]}',
  ArtifactsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":200,"items":{"$ref":"ArtifactLibraryRow"}},"next":{"$ref":"ArtifactLibraryCursor"},"whole":{"type":["boolean"]},"kinds":{"type":["array"],"maxItems":16,"uniqueItems":true,"items":{"$ref":"ArtifactKind"}},"plugins":{"type":["array"],"maxItems":64,"uniqueItems":true,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}}},"required":["items","whole"]}',
  ArtifactsListSessionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"items":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactSession"}},"next":{"$ref":"ListCursor"}},"required":["artifactId","items"]}',
  ArtifactsListVersionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"items":{"type":["array"],"maxItems":200,"items":{"$ref":"SessionArtifact"}},"more":{"type":["boolean"]},"named":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":1}},"required":["artifactId","items","more","named","revision"]}',
  ArtifactsMarkOpenedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"marked":{"type":["boolean"]}},"required":["marked"]}',
  ArtifactsReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"data":{"type":["string"],"maxLength":43692}},"required":["offset","data"]}',
  DefinitionChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["integer"],"minimum":1,"maximum":1000},"latest":{"type":["integer"],"minimum":1,"maximum":1000},"inUse":{"type":["integer"],"minimum":1,"maximum":1000},"archived":{"type":["boolean"]}},"required":["version","latest","inUse","archived"]}',
  DefinitionFieldFate:
    '{"type":["string"],"enum":["same","changed","kept_aside","dropped"]}',
  DefinitionFieldReport:
    '{"type":["object"],"additionalProperties":false,"properties":{"field":{"type":["string"],"minLength":1,"maxLength":64},"fate":{"$ref":"DefinitionFieldFate"}},"required":["field","fate"]}',
  DefinitionFileAbout:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"bytes":{"type":["integer"],"minimum":0,"maximum":262144},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}},"required":["path","bytes","digest"]}',
  DefinitionFound:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"kind":{"$ref":"DefinitionKind"},"source":{"$ref":"DefinitionSource"},"ready":{"$ref":"DefinitionFoundReady"},"problem":{"$ref":"DefinitionInvalidDetails"}},"required":["id","kind","source"]}',
  DefinitionFoundReady:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[a-z0-9]+(-[a-z0-9]+)*$"},"description":{"type":["string"],"maxLength":4096},"standing":{"$ref":"DefinitionStanding"},"latest":{"type":["integer"],"minimum":0,"maximum":1000},"archived":{"type":["boolean"]},"fields":{"type":["array"],"maxItems":64,"items":{"$ref":"DefinitionFieldReport"}},"needs":{"type":["array"],"maxItems":32,"items":{"$ref":"DefinitionSkill"}},"leftOut":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["name","description","standing","latest","archived","fields","needs","leftOut"]}',
  DefinitionInvalidDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"problem":{"$ref":"DefinitionProblem"},"file":{"type":["string"],"maxLength":200},"field":{"type":["string"],"maxLength":64}},"required":["problem","file"]}',
  DefinitionKind: '{"type":["string"],"enum":["agent","skill"]}',
  DefinitionLook:
    '{"type":["object"],"additionalProperties":false,"properties":{"color":{"type":["string"],"minLength":1,"maxLength":32,"pattern":"^[a-z]+$"},"picture":{"type":["string"],"minLength":1,"maxLength":32,"pattern":"^[a-z]+$"}},"required":["color","picture"]}',
  DefinitionNumbers:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["integer"],"minimum":1,"maximum":1000},"turns":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"finished":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"stopped":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"failed":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"turnsLoaded":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"durationMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"turnsWithTokens":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"inputTokens":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"outputTokens":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"toolCalls":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"toolFailures":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"toolDenials":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["version","turns","finished","stopped","failed","turnsLoaded","durationMs","turnsWithTokens","inputTokens","outputTokens","toolCalls","toolFailures","toolDenials","lastAtMs"]}',
  DefinitionProblem:
    '{"type":["string"],"enum":["missing","unreadable","unknown_field","path","twice","too_many","too_large","other_name"]}',
  DefinitionRuns:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"effort":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"skills":{"type":["array"],"maxItems":32,"items":{"$ref":"DefinitionSkill"}}},"required":["skills"]}',
  DefinitionSkill:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[a-z0-9]+(-[a-z0-9]+)*$"},"version":{"type":["integer"],"minimum":1,"maximum":1000}},"required":["name"]}',
  DefinitionSource:
    '{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32}',
  DefinitionStanding: '{"type":["string"],"enum":["new","changed","same"]}',
  DefinitionSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[a-z0-9]+(-[a-z0-9]+)*$"},"description":{"type":["string"],"maxLength":4096},"latest":{"type":["integer"],"minimum":1,"maximum":1000},"inUse":{"type":["integer"],"minimum":1,"maximum":1000},"archived":{"type":["boolean"]},"changedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"look":{"$ref":"DefinitionLook"},"turns":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"runs":{"$ref":"DefinitionRuns"}},"required":["name","description","latest","inUse","archived","changedAtMs","turns"]}',
  DefinitionTurn:
    '{"type":["object"],"additionalProperties":false,"properties":{"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"version":{"type":["integer"],"minimum":1,"maximum":1000},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"outcome":{"$ref":"DefinitionTurnOutcome"},"error":{"type":["string"],"maxLength":128},"model":{"type":["string"],"maxLength":256},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"durationMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"inputTokens":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"outputTokens":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"toolCalls":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"toolFailures":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"toolDenials":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"loads":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["number","version","sessionId","turnId","outcome","endedAtMs","durationMs","toolCalls","toolFailures","toolDenials","loads"]}',
  DefinitionTurnOutcome: '{"type":["string"],"enum":["finished","stopped","failed"]}',
  DefinitionVersion:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["integer"],"minimum":1,"maximum":1000},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"note":{"type":["string"],"maxLength":500},"savedBy":{"type":["string"],"maxLength":256},"savedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["version","digest","note","savedBy","savedAtMs"]}',
  DefinitionsConvertResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"maxLength":55296},"fields":{"type":["array"],"maxItems":64,"items":{"$ref":"DefinitionFieldReport"}}},"required":["text","fields"]}',
  DefinitionsGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"latest":{"type":["integer"],"minimum":1,"maximum":1000},"inUse":{"type":["integer"],"minimum":1,"maximum":1000},"archived":{"type":["boolean"]},"version":{"$ref":"DefinitionVersion"},"files":{"type":["array"],"minItems":1,"maxItems":100,"items":{"$ref":"DefinitionFileAbout"}},"description":{"type":["string"],"maxLength":4096},"runs":{"$ref":"DefinitionRuns"},"bodyStart":{"type":["integer"],"minimum":0,"maximum":262144}},"required":["latest","inUse","archived","version","files","description","bodyStart"]}',
  DefinitionsListFoundResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":20,"items":{"$ref":"DefinitionFound"}},"more":{"type":["boolean"]},"unread":{"type":["array"],"maxItems":3,"items":{"$ref":"DefinitionSource"}}},"required":["items","more","unread"]}',
  DefinitionsListNumbersResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":100,"items":{"$ref":"DefinitionNumbers"}},"more":{"type":["boolean"]}},"required":["items","more"]}',
  DefinitionsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":100,"items":{"$ref":"DefinitionSummary"}},"more":{"type":["boolean"]}},"required":["items","more"]}',
  DefinitionsListTurnsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"DefinitionTurn"}},"more":{"type":["boolean"]}},"required":["items","more"]}',
  DefinitionsListVersionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":20,"items":{"$ref":"DefinitionVersion"}},"more":{"type":["boolean"]}},"required":["items","more"]}',
  DefinitionsReadFileResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"maxLength":55296},"bytes":{"type":["integer"],"minimum":0,"maximum":262144},"next":{"type":["integer"],"minimum":0,"maximum":262144}},"required":["text","bytes"]}',
  FolderChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folder":{"$ref":"FolderPlacement"}},"required":["requestId","folder"]}',
  FolderPlacement:
    '{"type":["object"],"additionalProperties":false,"properties":{"folderId":{"$ref":"ArtifactFolderId"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f/]+$"},"place":{"$ref":"ArtifactPlace"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["folderId","name","place","revision"]}',
  FoldersListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"ArtifactFolder"}},"next":{"$ref":"ListCursor"}},"required":["items"]}',
  GithubAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["integer"],"minimum":0},"login":{"type":["string"],"minLength":1,"maxLength":256}},"required":["id","login"]}',
  GithubAddCommentResult:
    '{"type":["object"],"additionalProperties":false,"required":["comment"],"properties":{"comment":{"$ref":"GithubFeedComment"}}}',
  GithubAddReactionResult:
    '{"type":["object"],"additionalProperties":false,"required":["id","content","created"],"properties":{"id":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"content":{"type":["string"],"minLength":1,"maxLength":32},"created":{"type":["boolean"]}}}',
  GithubCode:
    '{"type":["object"],"additionalProperties":false,"properties":{"userCode":{"type":["string"],"minLength":1,"maxLength":64},"verificationUri":{"type":["string"],"minLength":1,"maxLength":2048},"expiresInSeconds":{"type":["integer"],"minimum":0}},"required":["userCode","verificationUri","expiresInSeconds"]}',
  GithubConnectEnd:
    '{"type":["string"],"enum":["expired","denied","cancelled","rejected","unreachable","store_unavailable","audit_unavailable"]}',
  GithubConnectState:
    '{"type":["string"],"enum":["signed_out","connecting","connected"]}',
  GithubConnection:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"GithubConnectState"},"liveEvents":{"$ref":"GithubLiveEvents"},"account":{"$ref":"GithubAccount"},"code":{"$ref":"GithubCode"},"last":{"$ref":"GithubConnectEnd"},"unrecorded":{"type":["boolean"],"const":true},"installUrl":{"type":["string"],"minLength":1,"maxLength":2048}},"required":["state","installUrl"]}',
  GithubCreateIssueResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"GithubFeedIssue"}}}',
  GithubFeedCheckRun:
    '{"type":["object"],"additionalProperties":false,"required":["name","status","detail"],"properties":{"name":{"type":["string"],"minLength":1,"maxLength":256},"status":{"type":["string"],"enum":["pass","fail","pending"]},"detail":{"type":["string"],"maxLength":512},"durationSeconds":{"type":["integer"],"minimum":0,"maximum":864000},"url":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubFeedComment:
    '{"type":["object"],"additionalProperties":false,"required":["id","author","body","createdAtMs","updatedAtMs","url"],"properties":{"id":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"author":{"type":["string"],"minLength":1,"maxLength":256},"authorAvatarUrl":{"type":["string"],"minLength":1,"maxLength":2048},"body":{"type":["string"],"maxLength":8192},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"url":{"type":["string"],"minLength":1,"maxLength":2048},"likesCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  GithubFeedIssue:
    '{"type":["object"],"additionalProperties":false,"required":["number","repository","title","state","labels","author","comments","createdAtMs","updatedAtMs","url"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"repository":{"type":["string"],"minLength":3,"maxLength":140},"title":{"type":["string"],"minLength":1,"maxLength":512},"state":{"type":["string"],"enum":["open","closed"]},"labels":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":100}},"assignee":{"type":["string"],"minLength":1,"maxLength":256},"author":{"type":["string"],"minLength":1,"maxLength":256},"comments":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"linkedPr":{"type":["string"],"minLength":5,"maxLength":160},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"url":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubFeedPull:
    '{"type":["object"],"additionalProperties":false,"required":["number","repository","title","state","review","reviewers","checks","checkRuns","author","branch","base","additions","deletions","hasConflicts","comments","labels","createdAtMs","updatedAtMs","url"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"repository":{"type":["string"],"minLength":3,"maxLength":140},"title":{"type":["string"],"minLength":1,"maxLength":512},"state":{"type":["string"],"enum":["open","draft","merged","closed"]},"review":{"type":["string"],"enum":["required","changes","approved"]},"reviewers":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":256}},"checks":{"type":["string"],"enum":["pass","fail","pending"]},"checkRuns":{"type":["array"],"maxItems":64,"items":{"$ref":"GithubFeedCheckRun"}},"author":{"type":["string"],"minLength":1,"maxLength":256},"branch":{"type":["string"],"minLength":1,"maxLength":256},"base":{"type":["string"],"minLength":1,"maxLength":256},"additions":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deletions":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"linkedIssue":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"hasConflicts":{"type":["boolean"]},"comments":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"labels":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":100}},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"url":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubFindPullResult:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"found":{"$ref":"GithubFoundPull"}}}',
  GithubFoundPull:
    '{"type":["object"],"additionalProperties":false,"required":["pull","checksComplete","mergeable"],"properties":{"pull":{"$ref":"GithubFeedPull"},"checksComplete":{"type":["boolean"]},"mergeable":{"type":["string"],"enum":["ready","blocked","conflicts","checking"]}}}',
  GithubGetDescriptionResult:
    '{"type":["object"],"additionalProperties":false,"required":["body","truncated"],"properties":{"body":{"type":["string"],"maxLength":65536},"truncated":{"type":["boolean"]}}}',
  GithubGetFeedResult:
    '{"type":["object"],"additionalProperties":false,"required":["viewerLogin","repositories","issues","pullRequests","moreIssuesIn","morePullRequestsIn","truncated","fetchedAtMs"],"properties":{"viewerLogin":{"type":["string"],"minLength":1,"maxLength":256},"repositories":{"type":["array"],"maxItems":64,"items":{"type":["string"],"minLength":3,"maxLength":140}},"issues":{"type":["array"],"maxItems":300,"items":{"$ref":"GithubFeedIssue"}},"pullRequests":{"type":["array"],"maxItems":300,"items":{"$ref":"GithubFeedPull"}},"moreIssuesIn":{"type":["array"],"maxItems":64,"items":{"type":["string"],"minLength":3,"maxLength":140}},"morePullRequestsIn":{"type":["array"],"maxItems":64,"items":{"type":["string"],"minLength":3,"maxLength":140}},"truncated":{"type":["boolean"]},"fetchedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  GithubGetPullResult:
    '{"type":["object"],"additionalProperties":false,"required":["pull","checksComplete","head","body","bodyTruncated","reviews","reviewsTruncated","notesComplete","mergeable","methods"],"properties":{"pull":{"$ref":"GithubFeedPull"},"checksComplete":{"type":["boolean"]},"head":{"type":["string"],"minLength":40,"maxLength":40,"pattern":"^[0-9a-f]{40}$"},"body":{"type":["string"],"maxLength":65536},"bodyTruncated":{"type":["boolean"]},"reviews":{"type":["array"],"maxItems":1000,"items":{"$ref":"GithubPullReview"}},"reviewsTruncated":{"type":["boolean"]},"notesComplete":{"type":["boolean"]},"mergeable":{"type":["string"],"enum":["ready","blocked","conflicts","checking"]},"methods":{"type":["array"],"maxItems":3,"items":{"type":["string"],"enum":["squash","merge","rebase"]}}}}',
  GithubListCommentsResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","truncated"],"properties":{"items":{"type":["array"],"maxItems":100,"items":{"$ref":"GithubFeedComment"}},"truncated":{"type":["boolean"]}}}',
  GithubListIssuesResult:
    '{"type":["object"],"additionalProperties":false,"required":["items"],"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"GithubFeedIssue"}},"next":{"type":["integer"],"minimum":1,"maximum":100000}}}',
  GithubListPullFilesResult:
    '{"type":["object"],"additionalProperties":false,"required":["items"],"properties":{"items":{"type":["array"],"maxItems":30,"items":{"$ref":"GithubPullFile"}},"head":{"type":["string"],"minLength":40,"maxLength":40,"pattern":"^[0-9a-f]{40}$"},"next":{"type":["integer"],"minimum":1,"maximum":3000}}}',
  GithubListRepositoriesResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","complete","installUrl"],"properties":{"items":{"type":["array"],"maxItems":1000,"items":{"$ref":"GithubRepository"}},"complete":{"type":["boolean"]},"installUrl":{"type":["string"],"minLength":1,"maxLength":2048}}}',
  GithubLiveEvents:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"repositories":{"type":["integer"],"minimum":0,"maximum":16},"gaps":{"type":["integer"],"minimum":0,"maximum":16}},"required":["enabled","repositories","gaps"]}',
  GithubMergePullResult:
    '{"type":["object"],"additionalProperties":false,"required":["merged","commit"],"properties":{"merged":{"type":["boolean"],"const":true},"commit":{"type":["string"],"minLength":40,"maxLength":40,"pattern":"^[0-9a-f]{40}$"}}}',
  GithubPullFile:
    '{"type":["object"],"additionalProperties":false,"required":["path","status","additions","deletions","patchTruncated"],"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096},"previousPath":{"type":["string"],"minLength":1,"maxLength":4096},"status":{"type":["string"],"enum":["added","modified","deleted","renamed"]},"additions":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deletions":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"patch":{"type":["string"],"maxLength":65536},"patchTruncated":{"type":["boolean"]}}}',
  GithubPullReview:
    '{"type":["object"],"additionalProperties":false,"required":["id","author","verdict","body","bodyTruncated","notes","submittedAtMs"],"properties":{"id":{"type":["string"],"minLength":1,"maxLength":20},"author":{"type":["string"],"minLength":1,"maxLength":256},"verdict":{"type":["string"],"enum":["approved","changes","commented"]},"body":{"type":["string"],"maxLength":8192},"bodyTruncated":{"type":["boolean"]},"notes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"submittedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  GithubRemoveReactionResult:
    '{"type":["object"],"additionalProperties":false,"required":["removed"],"properties":{"removed":{"type":["boolean"]}}}',
  GithubRepository:
    '{"type":["object"],"additionalProperties":false,"required":["id","fullName","private","archived"],"properties":{"id":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"fullName":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"private":{"type":["boolean"]},"archived":{"type":["boolean"]}}}',
  InstalledPlugin:
    '{"type":["object"],"additionalProperties":false,"properties":{"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"digest":{"$ref":"PluginDigest"},"source":{"$ref":"PluginSource"},"views":{"type":["array"],"items":{"$ref":"PluginView"},"maxItems":4},"commands":{"type":["array"],"items":{"$ref":"PluginCommand"},"maxItems":8},"sessions":{"type":["integer"],"minimum":0},"running":{"type":["integer"],"minimum":0},"keepsSessions":{"type":["boolean"]},"mountedSidebar":{"type":["boolean"]},"setup":{"$ref":"PluginSetupView"}},"required":["pluginId","packageVersion","digest","views","commands"]}',
  Issue:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","number","projectId","title","description","status","priority","labels","external","createdBy","createdAtMs","updatedAtMs","revision","helpers","changeSeq","childCount","doneChildren","entryCount","lastEntryAtMs"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"number":{"type":["integer"],"minimum":1,"maximum":4294967295},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"descriptionCut":{"type":["boolean"],"enum":[true]},"descriptionSourceBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"mirrorOf":{"$ref":"IssueExternal"},"createdBy":{"$ref":"IssueActor"},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lead":{"$ref":"IssueAssignment"},"helpers":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueAssignment"}},"childCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"doneChildren":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"entryCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastEntryAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueActor:
    '{"type":["object"],"additionalProperties":false,"required":["kind","id"],"properties":{"kind":{"type":["string"],"enum":["person","plugin","session","tracker"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"allOf":[{"if":{"properties":{"kind":{"const":"plugin"}},"required":["kind"]},"then":{"required":["person"]},"else":{"not":{"required":["person"]}}}]}',
  IssueAssignment:
    '{"type":["object"],"additionalProperties":false,"required":["sessionId","startedAtMs"],"properties":{"sessionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueCard:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","number","projectId","title","status","priority","labels","external","createdBy","createdAtMs","updatedAtMs","revision","helpers","changeSeq","childCount","doneChildren","descriptionBytes","helperCount","entryCount","lastEntryAtMs"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"number":{"type":["integer"],"minimum":1,"maximum":4294967295},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"descriptionBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"mirrorOf":{"$ref":"IssueExternal"},"createdBy":{"$ref":"IssueActor"},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lead":{"$ref":"IssueAssignment"},"helpers":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueAssignment"}},"childCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"doneChildren":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"helperCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"entryCount":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastEntryAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueChildrenCursor:
    '{"type":["object"],"additionalProperties":false,"required":["number"],"properties":{"number":{"type":["integer"],"minimum":1,"maximum":4294967295}}}',
  IssueCounts:
    '{"type":["object"],"additionalProperties":false,"required":["projects"],"properties":{"projects":{"type":["array"],"maxItems":1024,"items":{"$ref":"IssueProjectCount"}}}}',
  IssueCursor:
    '{"type":["object"],"additionalProperties":false,"required":["incarnation","changeSeq"],"properties":{"incarnation":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]{1,64}$"},"changeSeq":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueDecision:
    '{"type":["object"],"additionalProperties":false,"required":["sessionId","decisionId"],"properties":{"sessionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"decisionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  IssueEntry:
    '{"type":["object"],"additionalProperties":false,"required":["entryId","atMs","author","kind"],"properties":{"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"author":{"$ref":"IssueActor"},"kind":{"type":["string"],"enum":["comment","event"]},"body":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"bodyBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"bodyCut":{"type":["boolean"],"enum":[true]},"intent":{"$ref":"IssueIntent"},"decision":{"$ref":"IssueDecision"},"event":{"$ref":"IssueEvent"}}}',
  IssueEvent:
    '{"type":["object"],"additionalProperties":false,"required":["change"],"properties":{"change":{"type":["string"],"enum":["opened","statusChanged","priorityChanged","titleChanged","descriptionChanged","labelsChanged","parentChanged","handedTo","leadRemoved","helperAdded","helperRemoved","linked","unlinked","subIssueOpened"]},"from":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"to":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"fromBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"toBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fromCut":{"type":["boolean"],"enum":[true]},"toCut":{"type":["boolean"],"enum":[true]},"fromLabels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"toLabels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"sessionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"source":{"type":["string"],"enum":["github","provider"]},"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"childId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"childNumber":{"type":["integer"],"minimum":1,"maximum":4294967295},"opened":{"$ref":"IssueOpenedValues"}}}',
  IssueExternal:
    '{"type":["object"],"additionalProperties":false,"required":["source","reference"],"properties":{"source":{"type":["string"],"enum":["github","provider"]},"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  IssueGithubCheck:
    '{"type":["object"],"additionalProperties":false,"required":["name","state"],"properties":{"name":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256,"minLength":1},"state":{"type":["string"],"enum":["passed","failed","running","queued","skipped"]},"seconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueGithubIssue:
    '{"type":["object"],"additionalProperties":false,"required":["reference","title","closed"],"properties":{"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"closed":{"type":["boolean"]}}}',
  IssueGithubMark:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","mark"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"mark":{"type":["integer"],"minimum":1,"maximum":9007199254740991}}}',
  IssueGithubPull:
    '{"type":["object"],"additionalProperties":false,"required":["reference","title","state","roll","commits","base","reviewers","review","checks","checksTruncated","checking"],"properties":{"reference":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"state":{"type":["string"],"enum":["open","draft","merged","closed"]},"roll":{"type":["string"],"enum":["merged","failed","passed","running","noChecks"]},"commits":{"type":["integer"],"minimum":0,"maximum":1000000},"base":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"mergedBy":{"type":["string"],"minLength":1,"maxLength":39,"x-utf8MaxBytes":39},"conflicts":{"type":["boolean"]},"reviewers":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":39,"x-utf8MaxBytes":39}},"review":{"type":["string"],"enum":["none","commented","approved","changesRequested","unknown"]},"checks":{"type":["array"],"maxItems":50,"items":{"$ref":"IssueGithubCheck"}},"checksTruncated":{"type":["boolean"]},"checking":{"type":["boolean"]}}}',
  IssueGithubReads:
    '{"type":["object"],"additionalProperties":false,"required":["reads"],"properties":{"reads":{"type":["array"],"maxItems":256,"items":{"$ref":"IssueGithubMark"}}}}',
  IssueIntent:
    '{"type":["string"],"enum":["note","plan","update","question","review","done"]}',
  IssueOpenedValues:
    '{"type":["object"],"additionalProperties":false,"required":["title","description","descriptionBytes","status","priority","labels","external"],"properties":{"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"description":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"descriptionBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"descriptionCut":{"type":["boolean"],"enum":[true]},"status":{"$ref":"IssueStatus"},"priority":{"$ref":"IssuePriority"},"labels":{"type":["array"],"maxItems":16,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}},"parentId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"external":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueExternal"}},"leadSessionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  IssuePriority: '{"type":["string"],"enum":["none","urgent","high","medium","low"]}',
  IssueProjectCount:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","open"],"properties":{"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"open":{"type":["integer"],"minimum":0,"maximum":4294967295}}}',
  IssueProvidersCheckResult:
    '{"type":["object"],"additionalProperties":false,"required":["readable"],"properties":{"readable":{"type":["boolean"]}}}',
  IssueProvidersCloseIssueResult:
    '{"type":["object"],"additionalProperties":false,"required":["outcome"],"properties":{"outcome":{"$ref":"ProviderCloseOutcome"}}}',
  IssueSlotPage:
    '{"type":["object"],"additionalProperties":false,"required":["uri","html","inputJson"],"properties":{"uri":{"type":["string"],"minLength":7,"maxLength":2048,"x-utf8MaxBytes":2048,"pattern":"^ui://[^\\\\s]+$"},"html":{"type":["string"],"minLength":1,"maxLength":1048576,"x-utf8MaxBytes":1048576},"inputJson":{"type":["string"],"minLength":2,"maxLength":1048576,"x-utf8MaxBytes":1048576},"prefersBorder":{"type":["boolean"]}}}',
  IssueSourceResult:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","source","sync"],"properties":{"availableProvider":{"type":["string"],"minLength":1,"maxLength":2048},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"source":{"$ref":"IssueSourceView"},"sync":{"$ref":"IssueSyncStatus"}}}',
  IssueSourceState:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","source","sync"],"properties":{"availableProvider":{"type":["string"],"minLength":1,"maxLength":2048},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"source":{"$ref":"IssueSourceView"},"sync":{"$ref":"IssueSyncStatus"},"boardRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssueStatus:
    '{"type":["string"],"enum":["backlog","todo","working","review","done","canceled"]}',
  IssueSyncStatus:
    '{"type":["object"],"additionalProperties":false,"required":["state","sourceRevision"],"properties":{"state":{"type":["string"],"enum":["off","idle","syncing"]},"sourceRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastSyncedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"lastOutcome":{"type":["string"],"enum":["complete","paging","not_connected","unauthorized","not_found","unreachable","rate_limited","too_many_changes"]},"lastAttemptAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssuesAddCommentResult:
    '{"type":["object"],"additionalProperties":false,"required":["entryId","issueId","atMs"],"properties":{"entryId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^ent_[0-9a-f]{32}$"},"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssuesCallSlotResult:
    '{"type":["object"],"additionalProperties":false,"required":["outcome"],"properties":{"outcome":{"type":["string"],"enum":["applied","pending","unknown"]},"comment":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}}}',
  IssuesCreateResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssuesFollowed:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"issue":{"$ref":"IssueCard"},"source":{"$ref":"IssueSourceState"},"sourceUnreadable":{"type":["boolean"],"const":true},"counts":{"$ref":"IssueCounts"},"github":{"$ref":"IssueGithubReads"}}}',
  IssuesGetGithubResult:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","readAtMs","fresh","pullRequests","issues","truncated"],"properties":{"issueId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^iss_[0-9a-f]{32}$"},"readAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"fresh":{"type":["boolean"]},"retryAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pullRequests":{"type":["array"],"maxItems":10,"items":{"$ref":"IssueGithubPull"}},"issues":{"type":["array"],"maxItems":16,"items":{"$ref":"IssueGithubIssue"}},"truncated":{"type":["boolean"]}}}',
  IssuesGetResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue","entries","moreEntries"],"properties":{"issue":{"$ref":"Issue"},"entries":{"type":["array"],"maxItems":100,"items":{"$ref":"IssueEntry"}},"moreEntries":{"type":["boolean"]}}}',
  IssuesGetTextResult:
    '{"type":["object"],"additionalProperties":false,"required":["text","bytes"],"properties":{"text":{"type":["string"],"minLength":0,"maxLength":16384,"x-utf8MaxBytes":16384},"bytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  IssuesListChildrenResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","complete"],"properties":{"items":{"type":["array"],"maxItems":256,"items":{"$ref":"IssueCard"}},"complete":{"type":["boolean"]},"next":{"$ref":"IssueChildrenCursor"}}}',
  IssuesListResult:
    '{"type":["object"],"additionalProperties":false,"required":["items","head","more"],"properties":{"providerBoard":{"$ref":"ProviderBoard"},"items":{"type":["array"],"maxItems":256,"items":{"$ref":"IssueCard"}},"next":{"$ref":"IssueCursor"},"head":{"$ref":"IssueCursor"},"more":{"type":["boolean"]},"restarted":{"type":["boolean"],"enum":[true]}}}',
  IssuesOpenSlotResult:
    '{"type":["object"],"additionalProperties":false,"required":["issueRevision","sourceRevision"],"properties":{"issueRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sourceRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"pageId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"page":{"$ref":"IssueSlotPage"},"transfer":{"$ref":"PluginTransfer"}}}',
  IssuesSetExternalLinkResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssuesSetHelperResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssuesSetLeadResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssuesSetStatusResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  IssuesSyncSourceResult:
    '{"type":["object"],"additionalProperties":false,"required":["status"],"properties":{"status":{"$ref":"IssueSyncStatus"}}}',
  IssuesUpdateResult:
    '{"type":["object"],"additionalProperties":false,"required":["issue"],"properties":{"issue":{"$ref":"Issue"}}}',
  KeptPage:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"title":{"type":["string"],"minLength":1,"maxLength":60,"x-utf8MaxBytes":240},"digest":{"type":["string"],"pattern":"^sha256:[0-9a-f]{64}$","minLength":71,"maxLength":71},"size":{"type":["integer"],"minimum":1,"maximum":262144}},"required":["artifactId","version","title","digest","size"]}',
  KeptPagesFollowed:
    '{"type":["object"],"additionalProperties":false,"properties":{"pages":{"type":["array"],"maxItems":8,"items":{"$ref":"KeptPage"}}},"required":["pages"]}',
  LibraryChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  McpAppsCallToolResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"resultJson":{"type":["string"],"minLength":2,"maxLength":57344,"x-utf8MaxBytes":57344}},"required":["resultJson"]}',
  McpAppsGetResourceResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"uri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"mediaType":{"type":["string"],"const":"text/html;profile=mcp-app"},"size":{"type":["integer"],"minimum":0,"maximum":4194304},"sha256":{"type":["string"],"pattern":"^[0-9a-f]{64}$","minLength":64,"maxLength":64},"ticket":{"type":["string"],"pattern":"^[A-Za-z0-9_-]{43}$","minLength":43,"maxLength":43},"expiresInMs":{"type":["integer"],"const":60000},"csp":{"$ref":"McpUiCsp"},"permissions":{"$ref":"McpUiPermissions"},"domain":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"prefersBorder":{"type":["boolean"]}},"required":["uri","mediaType","size","sha256","ticket","expiresInMs","csp","permissions"]}',
  McpAppsSendMessageResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["turnId"]}',
  McpAuthorizationPhase:
    '{"type":["string"],"enum":["unauthenticated","consent_needed","pending_consent","ready","scope_required","authorization_incomplete","revoking","revocation_incomplete"]}',
  McpInspectedTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"]},"readOnlyHint":{"type":["boolean"]},"destructiveHint":{"type":["boolean"]},"ui":{"$ref":"McpInspectedUi"}},"required":["name"]}',
  McpInspectedUi:
    '{"type":["object"],"additionalProperties":false,"properties":{"uri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"csp":{"$ref":"McpUiCsp"},"permissions":{"$ref":"McpUiPermissions"}},"required":["uri","csp","permissions"]}',
  McpRemoteObservation:
    '{"type":["string"],"enum":["acknowledged","unsupported","unconfirmed"]}',
  McpServerAuthorization:
    '{"type":["object"],"additionalProperties":false,"properties":{"phase":{"$ref":"McpAuthorizationPhase"},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"tokenExpired":{"type":["boolean"]},"refreshFailing":{"type":["boolean"]},"scopeRequired":{"type":["boolean"]},"remoteObservation":{"$ref":"McpRemoteObservation"},"domainsDigest":{"type":["string"]}},"required":["phase","generation","tokenExpired","refreshFailing","scopeRequired"]}',
  McpServerKind: '{"type":["string"],"enum":["stdio","remote"]}',
  McpServerListEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"McpServerKind"},"name":{"type":["string"]},"command":{"type":["string"]},"args":{"type":["array"],"items":{"type":["string"]}},"envNames":{"type":["array"],"items":{"type":["string"]}},"enabled":{"type":["boolean"]},"managed":{"type":["boolean"]},"mcpServerId":{"type":["string"]},"url":{"type":["string"]},"authorization":{"$ref":"McpServerAuthorization"}},"required":["kind","name","enabled","managed"]}',
  McpServerProblemCode:
    '{"type":["string"],"enum":["too_many","duplicate_name","name","command","arguments","environment_name","reserved_environment_name","environment_value","environment_value_missing","environment_name_repeated","url","duplicate_server_id"]}',
  McpServersAuditUnavailableDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]},"code":{"$ref":"McpServersErrorCode"}},"required":["applied"]}',
  McpServersAuthorizeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"type":["string"],"enum":["not_required","pending_consent","ready"]},"attemptId":{"type":["string"]},"consentUrl":{"type":["string"]},"deadlineMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["status"]}',
  McpServersCheckResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"]},"cut":{"$ref":"McpServersInspectCut"},"tools":{"type":["array"],"items":{"$ref":"McpInspectedTool"}}},"required":["complete","tools"]}',
  McpServersConfigTooLargeDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]}},"required":["revision"]}',
  McpServersErrorCode:
    '{"type":["string"],"enum":["not_supported","mcp_server_invalid","mcp_server_reserved_name","mcp_server_not_found","mcp_config_moved","busy","mcp_config_invalid","mcp_config_too_large","mcp_config_unavailable","audit_unavailable","mcp_server_stopping","mcp_server_start_failed","mcp_server_timed_out","mcp_server_gone","mcp_server_malformed","mcp_server_remote_error","mcp_server_unreachable","mcp_server_unauthorized","mcp_server_insufficient_scope","mcp_server_connection_collision","mcp_server_authorization_held","unavailable","mcp_server_registration_unsupported","mcp_server_discovery_failed","mcp_server_authorization_incomplete"]}',
  McpServersInspectCut: '{"type":["string"],"enum":["tools","ui","bytes","stopping"]}',
  McpServersInvalidDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"problem":{"$ref":"McpServerProblemCode"},"server":{"type":["string"]},"name":{"type":["string"]}},"required":["problem"]}',
  McpServersListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"],"const":true},"revision":{"type":["string"]},"items":{"type":["array"],"items":{"$ref":"McpServerListEntry"}}},"required":["complete","revision","items"]}',
  McpServersRevisionConflictDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]}},"required":["revision"]}',
  McpServersRevokeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"settled":{"type":["boolean"]},"localDrained":{"type":["boolean"]},"secretDeleted":{"type":["boolean"]},"remoteObservation":{"$ref":"McpRemoteObservation"},"evidenceAcknowledged":{"type":["boolean"]}},"required":["settled","localDrained","secretDeleted","evidenceAcknowledged"]}',
  McpServersStorageUnavailableDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  McpServersWriteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["string"]},"live":{"type":["boolean"]}},"required":["revision","live"]}',
  McpUiCsp:
    '{"type":["object"],"additionalProperties":false,"properties":{"connectDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64},"resourceDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64},"frameDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64},"baseUriDomains":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"maxItems":64}},"required":["connectDomains","resourceDomains","frameDomains","baseUriDomains"]}',
  McpUiPermissions:
    '{"type":["object"],"additionalProperties":false,"properties":{"camera":{"type":["boolean"]},"microphone":{"type":["boolean"]},"geolocation":{"type":["boolean"]},"clipboardWrite":{"type":["boolean"]}},"required":["camera","microphone","geolocation","clipboardWrite"]}',
  PluginCatalogueEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"digest":{"$ref":"PluginDigest"},"description":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"trust":{"$ref":"PluginCatalogueTrust"},"requestedCapabilities":{"type":["array"],"items":{"$ref":"PluginRight"},"maxItems":43,"uniqueItems":true},"desktop":{"type":["array"],"items":{"$ref":"PluginDesktopRequest"},"maxItems":3,"uniqueItems":true},"replaces":{"$ref":"PluginDigest"}},"required":["pluginId","name","packageVersion","digest","trust","requestedCapabilities","desktop"]}',
  PluginCatalogueTrust: '{"type":["string"],"enum":["nessa","team"]}',
  PluginCommand:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"title":{"type":["string"],"minLength":1,"maxLength":40},"on":{"type":["array"],"items":{"$ref":"ReferenceKind"},"minItems":1,"maxItems":1,"uniqueItems":true},"view":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["id","title","on","view"]}',
  PluginDesktopRequest: '{"type":["string"],"enum":["localCode","notifications","tray"]}',
  PluginDigest: '{"type":["string"],"pattern":"^[0-9a-f]{64}$"}',
  PluginPackage:
    '{"type":["object"],"additionalProperties":false,"properties":{"manifest":{"type":["string"],"maxLength":2796204,"pattern":"^[A-Za-z0-9+/]*={0,2}$"},"assets":{"type":["array"],"maxItems":8,"items":{"$ref":"PluginPackageAsset"}}},"required":["manifest","assets"]}',
  PluginPackageAsset:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"bytes":{"type":["string"],"maxLength":2796204,"pattern":"^[A-Za-z0-9+/]*={0,2}$"}},"required":["path","bytes"]}',
  PluginPackageResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"package":{"$ref":"PluginPackage"},"transfer":{"$ref":"PluginTransfer"},"review":{"$ref":"PluginReview"}},"required":["review"]}',
  PluginRecord:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"pattern":"^[A-Za-z0-9._-]+(/[A-Za-z0-9._-]+)*$"},"json":{"type":["string"],"minLength":1,"maxLength":24576,"x-utf8MaxBytes":24576},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["key","json","revision"]}',
  PluginRecordCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deletions":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["revision","deletions"]}',
  PluginReview:
    '{"type":["object"],"additionalProperties":false,"properties":{"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"packageVersion":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"entrypoint":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"assetCount":{"type":["integer"],"minimum":1,"maximum":8},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"requestedCapabilities":{"type":["array"],"items":{"$ref":"PluginRight"},"maxItems":43,"uniqueItems":true},"server":{"$ref":"PluginServer"},"desktop":{"type":["array"],"items":{"$ref":"PluginDesktopRequest"},"maxItems":3,"uniqueItems":true},"trust":{"$ref":"PluginTrust"},"source":{"$ref":"PluginSource"},"views":{"type":["array"],"items":{"$ref":"PluginView"},"maxItems":4},"tools":{"type":["array"],"items":{"$ref":"PluginTool"},"maxItems":80}},"required":["pluginId","packageVersion","entrypoint","assetCount","digest","requestedCapabilities","desktop","views","tools","trust"]}',
  PluginRight:
    '{"type":["string"],"enum":["sessions.read","sessions.change","sessions.read.everywhere","sessions.change.everywhere","issues.read","issues.change","issues.read.everywhere","issues.change.everywhere","artifacts.read","artifacts.change","artifacts.read.everywhere","artifacts.change.everywhere","records.read","records.change","window.change","window.read.everywhere","window.change.everywhere","machines.read.everywhere","machines.change.everywhere","terminals.read.everywhere","terminals.change.everywhere","sharing.read","sharing.change","sharing.read.everywhere","sharing.change.everywhere","voice.read.everywhere","voice.change.everywhere","usage.read.everywhere","usage.change.everywhere","agents.read","agents.change.everywhere","projects.read","projects.change","projects.read.everywhere","projects.change.everywhere","compute.read.everywhere","compute.change.everywhere","simulators.read.everywhere","simulators.change.everywhere","workflows.read.everywhere","workflows.change.everywhere","messages.read.everywhere","everything"]}',
  PluginServer:
    '{"type":["object"],"additionalProperties":false,"properties":{"entry":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"runtime":{"$ref":"PluginServerRuntime"}},"required":["entry","runtime"]}',
  PluginServerRuntime: '{"type":["string"],"enum":["node","bun"]}',
  PluginSetupView:
    '{"type":["object"],"additionalProperties":false,"properties":{"step":{"type":["string"],"enum":["row","project","live"]},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"trust":{"$ref":"PluginTrust"}},"required":["step","trust"]}',
  PluginSource:
    '{"type":["string"],"minLength":3,"maxLength":253,"x-utf8MaxBytes":253,"pattern":"^([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\\\\.)+[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$"}',
  PluginTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z][a-z0-9-]*$"},"description":{"type":["string"],"minLength":1,"maxLength":400},"everywhere":{"type":["boolean"]}},"required":["name","description","everywhere"]}',
  PluginTransfer:
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"size":{"type":["integer"],"minimum":1,"maximum":3145728},"digest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}},"required":["transferId","size","digest"]}',
  PluginTrust: '{"type":["string"],"enum":["nessa","team","local","blocked"]}',
  PluginView:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"title":{"type":["string"],"minLength":1,"maxLength":40},"places":{"type":["array"],"items":{"$ref":"PluginViewPlace"},"minItems":1,"maxItems":4,"uniqueItems":true},"opens":{"$ref":"PluginViewOpens"}},"required":["id","places","opens"]}',
  PluginViewOpens: '{"type":["string"],"enum":["here","beside"]}',
  PluginViewPlace: '{"type":["string"],"enum":["sidebar","pane","newTab","focus"]}',
  PluginsBeginTransferResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"transferId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["transferId"]}',
  PluginsGetPermissionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requested":{"type":["array"],"maxItems":43,"uniqueItems":true,"items":{"$ref":"PluginRight"}},"turnedOff":{"type":["array"],"maxItems":43,"uniqueItems":true,"items":{"$ref":"PluginRight"}}},"required":["requested","turnedOff"]}',
  PluginsInstallResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"plugin":{"$ref":"InstalledPlugin"}},"required":["requestId","plugin"]}',
  PluginsIssueCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"credentialId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"credential":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"expiresAtSeconds":{"type":["integer"],"minimum":0},"capabilities":{"type":["array"],"items":{"$ref":"PluginRight"},"minItems":1,"maxItems":43,"uniqueItems":true}},"required":["requestId","pluginId","credentialId","credential","expiresAtSeconds","capabilities"]}',
  PluginsListCatalogResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":264,"items":{"$ref":"PluginCatalogueEntry"}}},"required":["items"]}',
  PluginsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":256,"items":{"$ref":"InstalledPlugin"}}},"required":["items"]}',
  PluginsListTrustedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":256,"items":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}},"required":["items"]}',
  PluginsReadTransferResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0,"maximum":3145728},"data":{"type":["string"],"maxLength":43692,"pattern":"^[A-Za-z0-9+/]*={0,2}$"}},"required":["offset","data"]}',
  PluginsRevokeCredentialsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"revoked":{"type":["integer"],"minimum":0}},"required":["requestId","pluginId","revoked"]}',
  PluginsRevokeTrustResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  PluginsSetPermissionResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"turnedOff":{"type":["array"],"maxItems":43,"items":{"$ref":"PluginRight"}}},"required":["requestId","turnedOff"]}',
  PluginsSetPinnedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"plugin":{"$ref":"InstalledPlugin"}},"required":["requestId","plugin"]}',
  PluginsSetSourceBlockedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"ended":{"type":["array"],"maxItems":256,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}}},"required":["requestId","ended"]}',
  PluginsSetVersionApprovedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"changed":{"type":["boolean"]}},"required":["requestId","changed"]}',
  PluginsStopSessionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"stopped":{"type":["integer"],"minimum":0}},"required":["requestId","pluginId","stopped"]}',
  PluginsUninstallResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"}},"required":["requestId","pluginId"]}',
  PluginsUpdateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"review":{"$ref":"PluginReview"},"plugin":{"$ref":"InstalledPlugin"},"turnedOff":{"type":["array"],"maxItems":43,"uniqueItems":true,"items":{"$ref":"PluginRight"}},"added":{"type":["array"],"maxItems":43,"uniqueItems":true,"items":{"$ref":"PluginRight"}}},"required":["requestId","review"]}',
  PluginsWriteTransferResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0,"maximum":3145728},"complete":{"type":["boolean"]}},"required":["received","complete"]}',
  ProviderBoard:
    '{"type":["object"],"additionalProperties":false,"required":["sourceRevision","more","issues"],"properties":{"sourceRevision":{"type":["integer"],"minimum":1},"more":{"type":["boolean"]},"issues":{"type":["array"],"items":{"$ref":"ProviderBoardCard"}}}}',
  ProviderBoardCard:
    '{"type":["object"],"additionalProperties":false,"required":["issueId","title","status","native","labels"],"properties":{"closeToken":{"type":["string"]},"reviews":{"type":["array"],"items":{"$ref":"ProviderReviewSummary"}},"discussion":{"$ref":"ProviderIssueDiscussion"},"issueId":{"type":["string"],"minLength":1},"title":{"type":["string"]},"status":{"$ref":"IssueStatus"},"native":{"type":["string"]},"labels":{"type":["array"],"items":{"type":["string"]}}}}',
  ProviderCloseOutcome:
    '{"type":["string"],"enum":["applied","conflict","unknown","unapplied"]}',
  ProviderIssueComment:
    '{"type":["object"],"additionalProperties":false,"required":["author","body"],"properties":{"author":{"type":["string"]},"body":{"type":["string"]}}}',
  ProviderIssueDiscussion:
    '{"type":["object"],"additionalProperties":false,"required":["body","comments"],"properties":{"body":{"type":["string"]},"comments":{"type":["array"],"items":{"$ref":"ProviderIssueComment"}}}}',
  ProviderReviewDiscussion:
    '{"type":["object"],"additionalProperties":false,"required":["side","line","resolved","comments"],"properties":{"side":{"$ref":"ProviderReviewSide"},"line":{"$ref":"ProviderReviewLine"},"resolved":{"type":["boolean"]},"comments":{"type":["array"],"items":{"type":["string"]}}}}',
  ProviderReviewFile:
    '{"type":["object"],"additionalProperties":false,"required":["path","discussions","originNumber","uploaded"],"properties":{"originNumber":{"type":["integer"],"minimum":1},"uploaded":{"type":["boolean"]},"path":{"type":["string"],"minLength":1},"patch":{"type":["string"]},"discussions":{"type":["array"],"items":{"$ref":"ProviderReviewDiscussion"}}}}',
  ProviderReviewLifecycle:
    '{"type":["string"],"enum":["draft","open","closed","merged","unavailable"]}',
  ProviderReviewLine: '{"type":["integer"],"minimum":1,"maximum":9007199254740991}',
  ProviderReviewRevision:
    '{"type":["object"],"additionalProperties":false,"required":["files"],"properties":{"files":{"type":["array"],"items":{"$ref":"ProviderReviewFile"}}}}',
  ProviderReviewSide: '{"type":["string"],"enum":["before","after"]}',
  ProviderReviewSummary:
    '{"type":["object"],"additionalProperties":false,"required":["title","lifecycle","revisionCount"],"properties":{"title":{"type":["string"]},"lifecycle":{"$ref":"ProviderReviewLifecycle"},"revisionCount":{"type":["integer"],"minimum":0},"snapshotId":{"type":["string"],"minLength":1},"revisions":{"type":["array"],"items":{"$ref":"ProviderReviewRevision"}}}}',
  RecordsDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"deleted":{"type":["boolean"]}},"required":["deleted"]}',
  RecordsGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"record":{"$ref":"PluginRecord"}},"required":[]}',
  RecordsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":100,"items":{"$ref":"PluginRecord"}},"place":{"$ref":"PluginRecordCursor"},"more":{"type":["boolean"]},"restarted":{"type":["boolean"]}},"required":["items","place","more","restarted"]}',
  RecordsSetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["revision"]}',
  WorkflowForm:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":80},"steps":{"type":["array"],"maxItems":64,"items":{"$ref":"WorkflowStep"}},"links":{"type":["array"],"maxItems":192,"items":{"$ref":"WorkflowLink"}},"starts":{"$ref":"WorkflowStarts"}},"required":["name","steps","links"]}',
  WorkflowGap:
    '{"type":["object"],"additionalProperties":false,"properties":{"stepId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"missing":{"$ref":"WorkflowMissing"}},"required":["stepId","missing"]}',
  WorkflowLink:
    '{"type":["object"],"additionalProperties":false,"properties":{"from":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"to":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"when":{"$ref":"WorkflowWay"}},"required":["from","to"]}',
  WorkflowMissing:
    '{"type":["string"],"enum":["nothing_after_start","nothing_leads_here","no_script","no_words","yes_leads_nowhere","no_leads_nowhere"]}',
  WorkflowPlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"x":{"type":["integer"],"minimum":-32768,"maximum":32767},"y":{"type":["integer"],"minimum":-32768,"maximum":32767}},"required":["x","y"]}',
  WorkflowRun:
    '{"type":["object"],"additionalProperties":false,"properties":{"runId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"workflowId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"standing":{"$ref":"WorkflowRunStanding"},"tries":{"type":["integer"],"minimum":1,"maximum":4294967295},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"dueAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"steps":{"type":["array"],"maxItems":64,"items":{"$ref":"WorkflowRunStep"}}},"required":["runId","workflowId","revision","standing","tries","startedAtMs","steps"]}',
  WorkflowRunStanding:
    '{"type":["string"],"enum":["running","stopping","done","failed","stopped"]}',
  WorkflowRunStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"stepId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"standing":{"$ref":"WorkflowStepStanding"},"way":{"$ref":"WorkflowWay"},"gave":{"type":["string"],"maxLength":240},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"failure":{"$ref":"WorkflowStepFailure"},"reason":{"type":["string"],"maxLength":400}},"required":["stepId","standing"]}',
  WorkflowRunSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"runId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"standing":{"$ref":"WorkflowRunStanding"},"tries":{"type":["integer"],"minimum":1,"maximum":4294967295},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"dueAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["runId","standing","tries","startedAtMs"]}',
  WorkflowRunsGetStepResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"json":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384}},"required":[]}',
  WorkflowRunsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":50,"items":{"$ref":"WorkflowRunSummary"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  WorkflowScheduleOff:
    '{"type":["string"],"enum":["not_allowed","unfinished","failing","daily_limit"]}',
  WorkflowStarts:
    '{"type":["object"],"additionalProperties":false,"properties":{"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cron":{"type":["string"],"minLength":1,"maxLength":128},"timeZone":{"type":["string"],"minLength":1,"maxLength":64}},"required":[]}',
  WorkflowStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"stepId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"name":{"type":["string"],"minLength":1,"maxLength":80},"kind":{"$ref":"WorkflowStepKind"},"text":{"type":["string"],"maxLength":16384},"code":{"type":["string"],"maxLength":16384},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"place":{"$ref":"WorkflowPlace"}},"required":["stepId","name","kind"]}',
  WorkflowStepFailure:
    '{"type":["string"],"enum":["script_threw","script_too_slow","script_too_big","not_json","not_yes_or_no","gave_too_much","scripts_unavailable","agent_unavailable","agent_failed","broken"]}',
  WorkflowStepKind:
    '{"type":["string"],"enum":["start","script","agent","if","ask","stop"]}',
  WorkflowStepStanding:
    '{"type":["string"],"enum":["next","now","asking","done","passed_by","failed","cut_off"]}',
  WorkflowSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"workflowId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"name":{"type":["string"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"changedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"starts":{"$ref":"WorkflowStarts"},"nextAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"off":{"$ref":"WorkflowScheduleOff"}},"required":["workflowId","name","revision","changedAtMs"]}',
  WorkflowWay: '{"type":["string"],"enum":["yes","no"]}',
  WorkflowsGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"workflowId":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Za-z0-9_-]+$"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"form":{"$ref":"WorkflowForm"},"gaps":{"maxItems":256,"type":["array"],"items":{"$ref":"WorkflowGap"}},"nextAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"off":{"$ref":"WorkflowScheduleOff"}},"required":["workflowId","revision","form","gaps"]}',
  WorkflowsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"WorkflowSummary"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  WorkflowsRunScriptResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"json":{"type":["string"],"minLength":1,"maxLength":16384,"x-utf8MaxBytes":16384},"failure":{"$ref":"WorkflowStepFailure"},"reason":{"type":["string"],"maxLength":400}},"required":[]}',
  WorkflowsSaveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"gaps":{"maxItems":256,"type":["array"],"items":{"$ref":"WorkflowGap"}}},"required":["revision","gaps"]}',
}
export const areaEventPayloads: Readonly<Record<string, readonly string[] | null>> = {}
export const areaMethodResults: Readonly<Record<string, readonly string[]>> = {
  "issueProviders.closeIssue": ["IssueProvidersCloseIssueResult"],
  "issueProviders.check": ["IssueProvidersCheckResult"],
  "artifacts.read": ["ArtifactsReadResult"],
  "artifacts.get": ["ArtifactsGetResult"],
  "artifacts.listVersions": ["ArtifactsListVersionsResult"],
  "artifacts.list": ["ArtifactsListResult"],
  "artifacts.markOpened": ["ArtifactsMarkOpenedResult"],
  "artifacts.addVersion": ["ArtifactsAddVersionResult"],
  "artifacts.create": ["ArtifactsCreateResult"],
  "records.list": ["RecordsListResult"],
  "records.follow": ["EmptyResult"],
  "records.get": ["RecordsGetResult"],
  "records.set": ["RecordsSetResult"],
  "records.delete": ["RecordsDeleteResult"],
  "artifacts.listComments": ["ArtifactsListCommentsResult"],
  "artifacts.listReplies": ["ArtifactsListRepliesResult"],
  "artifacts.addComment": ["ArtifactCommentResult"],
  "artifacts.addReply": ["ArtifactCommentResult"],
  "artifacts.resolveComment": ["ArtifactCommentResult"],
  "mcpApps.callTool": ["McpAppsCallToolResult"],
  "mcpApps.getResource": ["McpAppsGetResourceResult"],
  "mcpApps.release": ["SessionMutationResult"],
  "mcpApps.sendMessage": ["McpAppsSendMessageResult"],
  "mcpApps.setModelContext": ["SessionMutationResult"],
  "mcpServers.list": ["McpServersListResult"],
  "mcpServers.save": ["McpServersWriteResult"],
  "mcpServers.delete": ["McpServersWriteResult"],
  "mcpServers.check": ["McpServersCheckResult"],
  "mcpServers.authorize": ["McpServersAuthorizeResult"],
  "mcpServers.revoke": ["McpServersRevokeResult"],
  "plugins.listTrusted": ["PluginsListTrustedResult"],
  "plugins.revokeTrust": ["PluginsRevokeTrustResult"],
  "plugins.createStarter": ["PluginPackageResult"],
  "plugins.review": ["PluginReview"],
  "plugins.install": ["PluginsInstallResult"],
  "plugins.update": ["PluginsUpdateResult"],
  "plugins.list": ["PluginsListResult"],
  "plugins.getPackage": ["PluginPackageResult"],
  "plugins.listCatalog": ["PluginsListCatalogResult"],
  "plugins.getCatalogPackage": ["PluginPackageResult"],
  "plugins.uninstall": ["PluginsUninstallResult"],
  "plugins.setVersionApproved": ["PluginsSetVersionApprovedResult"],
  "plugins.setSourceBlocked": ["PluginsSetSourceBlockedResult"],
  "plugins.setPinned": ["PluginsSetPinnedResult"],
  "plugins.getPermissions": ["PluginsGetPermissionsResult"],
  "plugins.setPermission": ["PluginsSetPermissionResult"],
  "plugins.issueCredential": ["PluginsIssueCredentialResult"],
  "plugins.revokeCredentials": ["PluginsRevokeCredentialsResult"],
  "plugins.stopSessions": ["PluginsStopSessionsResult"],
  "plugins.beginTransfer": ["PluginsBeginTransferResult"],
  "plugins.writeTransfer": ["PluginsWriteTransferResult"],
  "plugins.readTransfer": ["PluginsReadTransferResult"],
  "github.setLiveEvents": ["GithubConnection"],
  "github.getStatus": ["GithubConnection"],
  "github.connect": ["GithubConnection"],
  "github.cancelConnect": ["GithubConnection"],
  "github.disconnect": ["GithubConnection"],
  "github.listRepositories": ["GithubListRepositoriesResult"],
  "github.getFeed": ["GithubGetFeedResult"],
  "github.listIssues": ["GithubListIssuesResult"],
  "github.getDescription": ["GithubGetDescriptionResult"],
  "github.findPull": ["GithubFindPullResult"],
  "github.getPull": ["GithubGetPullResult"],
  "github.listPullFiles": ["GithubListPullFilesResult"],
  "github.mergePull": ["GithubMergePullResult"],
  "github.createIssue": ["GithubCreateIssueResult"],
  "github.listComments": ["GithubListCommentsResult"],
  "github.addComment": ["GithubAddCommentResult"],
  "github.addReaction": ["GithubAddReactionResult"],
  "github.removeReaction": ["GithubRemoveReactionResult"],
  "issues.create": ["IssuesCreateResult"],
  "issues.list": ["IssuesListResult"],
  "issues.get": ["IssuesGetResult"],
  "issues.openSlot": ["IssuesOpenSlotResult"],
  "issues.callSlot": ["IssuesCallSlotResult"],
  "issues.closeSlot": ["EmptyResult"],
  "issues.getText": ["IssuesGetTextResult"],
  "issues.update": ["IssuesUpdateResult"],
  "issues.setStatus": ["IssuesSetStatusResult"],
  "issues.setLead": ["IssuesSetLeadResult"],
  "issues.setHelper": ["IssuesSetHelperResult"],
  "issues.addComment": ["IssuesAddCommentResult"],
  "issues.setExternalLink": ["IssuesSetExternalLinkResult"],
  "issues.getSource": ["IssueSourceResult"],
  "issues.setSource": ["IssueSourceResult"],
  "issues.syncSource": ["IssuesSyncSourceResult"],
  "issues.getGithub": ["IssuesGetGithubResult"],
  "issues.follow": ["EmptyResult"],
  "issues.listChildren": ["IssuesListChildrenResult"],
  "artifacts.createBlank": ["ArtifactPlacement"],
  "artifacts.rename": ["ArtifactPlacement"],
  "artifacts.move": ["ArtifactPlacement"],
  "artifacts.delete": ["LibraryChangeResult"],
  "artifacts.listSessions": ["ArtifactsListSessionsResult"],
  "artifacts.linkSession": ["LibraryChangeResult"],
  "artifacts.unlinkSession": ["LibraryChangeResult"],
  "artifacts.follow": ["EmptyResult"],
  "keptPages.add": ["EmptyResult"],
  "keptPages.remove": ["EmptyResult"],
  "keptPages.follow": ["EmptyResult"],
  "folders.list": ["FoldersListResult"],
  "folders.create": ["FolderChangeResult"],
  "folders.rename": ["FolderChangeResult"],
  "folders.move": ["FolderChangeResult"],
  "folders.delete": ["LibraryChangeResult"],
  "workflows.list": ["WorkflowsListResult"],
  "workflows.followList": ["EmptyResult"],
  "workflows.get": ["WorkflowsGetResult"],
  "workflows.save": ["WorkflowsSaveResult"],
  "workflows.delete": ["EmptyResult"],
  "workflows.runScript": ["WorkflowsRunScriptResult"],
  "workflowRuns.list": ["WorkflowRunsListResult"],
  "workflowRuns.followList": ["EmptyResult"],
  "workflowRuns.get": ["WorkflowRun"],
  "workflowRuns.followView": ["EmptyResult"],
  "workflowRuns.getStep": ["WorkflowRunsGetStepResult"],
  "workflowRuns.start": ["WorkflowRunSummary"],
  "workflowRuns.answer": ["EmptyResult"],
  "workflowRuns.stop": ["EmptyResult"],
  "workflowRuns.retry": ["EmptyResult"],
  "definitions.list": ["DefinitionsListResult"],
  "definitions.get": ["DefinitionsGetResult"],
  "definitions.readFile": ["DefinitionsReadFileResult"],
  "definitions.listVersions": ["DefinitionsListVersionsResult"],
  "definitions.listNumbers": ["DefinitionsListNumbersResult"],
  "definitions.listTurns": ["DefinitionsListTurnsResult"],
  "definitions.convert": ["DefinitionsConvertResult"],
  "definitions.save": ["DefinitionChanged"],
  "definitions.setInUse": ["DefinitionChanged"],
  "definitions.setArchived": ["DefinitionChanged"],
  "definitions.setLook": ["DefinitionChanged"],
  "definitions.listFound": ["DefinitionsListFoundResult"],
  "definitions.addFound": ["DefinitionChanged"],
}
export const areaMethodChanges = {
  "records.follow": "PluginRecord",
  "issues.follow": "IssuesFollowed",
  "artifacts.follow": "ArtifactsFollowed",
  "keptPages.follow": "KeptPagesFollowed",
  "workflows.followList": "WorkflowsListResult",
  "workflowRuns.followList": "WorkflowRunsListResult",
  "workflowRuns.followView": "WorkflowRun",
} as const
export const areaMethodErrors: Readonly<Record<string, readonly string[]>> = {
  "issueProviders.closeIssue": [],
  "issueProviders.check": ["audit_unavailable"],
  "artifacts.read": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "attachment_not_found",
    "attachment_unavailable",
    "artifact_not_found",
  ],
  "artifacts.get": ["artifact_not_found", "session_not_found"],
  "artifacts.listVersions": ["artifact_not_found", "session_not_found"],
  "artifacts.list": [],
  "artifacts.markOpened": ["artifact_not_found", "session_not_found"],
  "artifacts.addVersion": [
    "artifact_not_found",
    "session_not_found",
    "capabilities_refused",
    "quota",
    "replace_required",
    "not_a_document",
    "version_limit_reached",
    "attachment_not_found",
  ],
  "artifacts.create": [
    "session_not_found",
    "session_deleted",
    "session_unreadable",
    "session_setup_changed",
    "session_limit_reached",
    "session_closed",
    "audit_unavailable",
    "approval_mode_uncertain",
    "agent_unsupported",
    "agent_not_configured",
    "agent_unavailable",
    "agent_operation_failed",
    "agent_startup_deadline",
    "agent_sign_in_required",
    "agent_exited",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "sandbox_unavailable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "environment_not_configured",
    "environment_unavailable",
    "project_not_found",
    "owner_required",
    "plugin_limit_reached",
    "revoked",
    "submission_unresolved",
    "replace_required",
    "version_limit_reached",
    "artifact_limit_reached",
    "output_limit_reached",
  ],
  "records.list": ["plugin_not_installed"],
  "records.follow": ["follow_limit_reached"],
  "records.get": [],
  "records.set": ["plugin_not_installed", "record_limit_reached"],
  "records.delete": ["plugin_not_installed", "audit_unavailable"],
  "artifacts.listComments": ["artifact_not_found", "session_not_found"],
  "artifacts.listReplies": [
    "artifact_not_found",
    "session_not_found",
    "comment_target_gone",
  ],
  "artifacts.addComment": [
    "artifact_not_found",
    "session_not_found",
    "capabilities_refused",
    "comment_target_gone",
    "quota",
    "rate_limited",
  ],
  "artifacts.addReply": [
    "artifact_not_found",
    "session_not_found",
    "capabilities_refused",
    "comment_target_gone",
    "quota",
    "rate_limited",
  ],
  "artifacts.resolveComment": [
    "artifact_not_found",
    "session_not_found",
    "capabilities_refused",
    "comment_target_gone",
    "rate_limited",
  ],
  "mcpApps.callTool": [
    "session_not_found",
    "session_deleted",
    "session_unreadable",
    "session_setup_changed",
    "session_limit_reached",
    "session_closed",
    "audit_unavailable",
    "approval_mode_uncertain",
    "agent_unsupported",
    "agent_not_configured",
    "agent_unavailable",
    "agent_operation_failed",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "sandbox_unavailable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "environment_not_configured",
    "environment_unavailable",
    "mcp_app_unknown",
    "mcp_server_mismatch",
    "mcp_cancelled",
    "mcp_tool_not_for_app",
    "mcp_request_too_large",
    "mcp_approval_denied",
    "mcp_approval_expired",
    "mcp_server_unavailable",
    "mcp_timed_out",
    "mcp_result_too_large",
    "mcp_unreachable",
    "mcp_unauthorized",
    "mcp_insufficient_scope",
    "mcp_remote_error",
  ],
  "mcpApps.getResource": [
    "session_not_found",
    "session_deleted",
    "session_unreadable",
    "session_setup_changed",
    "session_limit_reached",
    "session_closed",
    "audit_unavailable",
    "approval_mode_uncertain",
    "agent_unsupported",
    "agent_not_configured",
    "agent_unavailable",
    "agent_operation_failed",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "sandbox_unavailable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "environment_not_configured",
    "environment_unavailable",
    "mcp_app_unknown",
    "mcp_server_mismatch",
    "mcp_cancelled",
    "mcp_server_unavailable",
    "mcp_timed_out",
    "mcp_result_too_large",
    "mcp_unreachable",
    "mcp_unauthorized",
    "mcp_insufficient_scope",
    "mcp_remote_error",
  ],
  "mcpApps.release": ["session_not_found", "session_deleted", "session_setup_changed"],
  "mcpApps.sendMessage": [
    "session_not_found",
    "session_deleted",
    "session_unreadable",
    "session_setup_changed",
    "session_limit_reached",
    "session_closed",
    "audit_unavailable",
    "approval_mode_uncertain",
    "agent_unsupported",
    "agent_not_configured",
    "agent_unavailable",
    "agent_operation_failed",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "sandbox_unavailable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "environment_not_configured",
    "environment_unavailable",
    "mcp_app_unknown",
    "mcp_server_mismatch",
    "mcp_cancelled",
    "mcp_request_too_large",
    "mcp_approval_denied",
    "mcp_approval_expired",
    "turn_running",
    "submission_unresolved",
    "approval_mode_not_applied",
    "model_change_uncertain",
    "agent_exited",
    "context_not_restored",
    "profile_required",
    "profile_not_usable",
    "model_account_missing",
    "plugin_limit_reached",
    "revoked",
  ],
  "mcpApps.setModelContext": [
    "session_not_found",
    "session_deleted",
    "session_unreadable",
    "session_setup_changed",
    "session_limit_reached",
    "session_closed",
    "audit_unavailable",
    "approval_mode_uncertain",
    "agent_unsupported",
    "agent_not_configured",
    "agent_unavailable",
    "agent_operation_failed",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "sandbox_unavailable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "environment_not_configured",
    "environment_unavailable",
    "mcp_app_unknown",
    "mcp_server_mismatch",
    "mcp_cancelled",
    "mcp_request_too_large",
  ],
  "mcpServers.list": [
    "mcp_config_invalid",
    "mcp_config_too_large",
    "mcp_config_unavailable",
  ],
  "mcpServers.save": [
    "mcp_server_invalid",
    "mcp_server_reserved_name",
    "mcp_server_not_found",
    "mcp_config_moved",
    "mcp_config_invalid",
    "mcp_config_too_large",
    "mcp_config_unavailable",
    "audit_unavailable",
    "mcp_server_stopping",
    "mcp_server_authorization_held",
  ],
  "mcpServers.delete": [
    "mcp_server_reserved_name",
    "mcp_server_not_found",
    "mcp_config_moved",
    "mcp_config_invalid",
    "mcp_config_too_large",
    "mcp_config_unavailable",
    "audit_unavailable",
    "mcp_server_stopping",
    "mcp_server_authorization_held",
  ],
  "mcpServers.check": [
    "mcp_server_invalid",
    "mcp_server_reserved_name",
    "mcp_server_not_found",
    "mcp_config_invalid",
    "mcp_config_too_large",
    "mcp_config_unavailable",
    "audit_unavailable",
    "mcp_server_stopping",
    "mcp_server_start_failed",
    "mcp_server_timed_out",
    "mcp_server_gone",
    "mcp_server_malformed",
    "mcp_server_remote_error",
    "mcp_server_unreachable",
    "mcp_server_unauthorized",
    "mcp_server_insufficient_scope",
    "mcp_server_connection_collision",
  ],
  "mcpServers.authorize": [
    "mcp_server_not_found",
    "mcp_config_moved",
    "mcp_config_invalid",
    "mcp_config_too_large",
    "mcp_config_unavailable",
    "audit_unavailable",
    "mcp_server_registration_unsupported",
    "mcp_server_discovery_failed",
    "mcp_server_authorization_incomplete",
  ],
  "mcpServers.revoke": [
    "mcp_server_not_found",
    "mcp_config_moved",
    "mcp_config_invalid",
    "mcp_config_too_large",
    "mcp_config_unavailable",
  ],
  "plugins.listTrusted": [],
  "plugins.revokeTrust": [],
  "plugins.createStarter": [
    "plugin_package_invalid",
    "plugin_package_too_large",
    "plugin_transfer_not_found",
    "plugin_transfer_limit_reached",
  ],
  "plugins.review": [
    "plugin_package_invalid",
    "plugin_package_too_large",
    "plugin_transfer_not_found",
  ],
  "plugins.install": [
    "plugin_package_invalid",
    "plugin_package_too_large",
    "plugin_transfer_not_found",
    "plugin_review_stale",
    "plugin_blocked",
    "plugin_exists",
    "plugin_limit_reached",
    "plugin_not_installed",
    "audit_unavailable",
  ],
  "plugins.update": [
    "plugin_package_invalid",
    "plugin_package_too_large",
    "plugin_transfer_not_found",
    "plugin_review_stale",
    "plugin_blocked",
    "plugin_limit_reached",
    "plugin_not_installed",
    "audit_unavailable",
    "plugin_credential_conflict",
  ],
  "plugins.list": [],
  "plugins.getPackage": [
    "plugin_not_installed",
    "plugin_package_invalid",
    "plugin_package_too_large",
    "plugin_transfer_limit_reached",
  ],
  "plugins.listCatalog": [],
  "plugins.getCatalogPackage": [
    "plugin_not_installed",
    "plugin_package_invalid",
    "plugin_package_too_large",
    "plugin_transfer_limit_reached",
  ],
  "plugins.uninstall": [
    "plugin_not_installed",
    "audit_unavailable",
    "plugin_credential_conflict",
  ],
  "plugins.setVersionApproved": [
    "plugin_package_invalid",
    "plugin_package_too_large",
    "plugin_transfer_not_found",
    "plugin_review_stale",
    "plugin_source_missing",
    "plugin_rule_limit_reached",
    "audit_unavailable",
  ],
  "plugins.setSourceBlocked": [
    "plugin_rule_limit_reached",
    "audit_unavailable",
    "plugin_credential_conflict",
  ],
  "plugins.setPinned": ["plugin_not_installed", "audit_unavailable"],
  "plugins.getPermissions": ["plugin_not_installed"],
  "plugins.setPermission": [
    "plugin_not_installed",
    "plugin_permission_not_requested",
    "audit_unavailable",
    "plugin_credential_conflict",
  ],
  "plugins.issueCredential": [
    "plugin_not_installed",
    "plugin_blocked",
    "plugin_review_stale",
    "plugin_requests_nothing",
    "audit_unavailable",
    "plugin_credential_conflict",
  ],
  "plugins.revokeCredentials": ["audit_unavailable", "plugin_credential_conflict"],
  "plugins.stopSessions": ["plugin_not_installed", "audit_unavailable"],
  "plugins.beginTransfer": ["plugin_transfer_limit_reached", "plugin_package_too_large"],
  "plugins.writeTransfer": ["plugin_transfer_not_found", "plugin_transfer_mismatch"],
  "plugins.readTransfer": ["plugin_transfer_not_found"],
  "github.setLiveEvents": [
    "vault_locked",
    "github_live_unavailable",
    "github_live_limit_reached",
  ],
  "github.getStatus": ["vault_locked", "github_live_unavailable"],
  "github.connect": [
    "vault_locked",
    "github_unreachable",
    "github_rejected",
    "audit_unavailable",
    "github_live_unavailable",
  ],
  "github.cancelConnect": [
    "vault_locked",
    "audit_unavailable",
    "github_live_unavailable",
  ],
  "github.disconnect": ["vault_locked", "audit_unavailable", "github_live_unavailable"],
  "github.listRepositories": [
    "vault_locked",
    "github_not_connected",
    "github_unreachable",
  ],
  "github.getFeed": ["vault_locked", "github_not_connected", "github_unreachable"],
  "github.listIssues": ["vault_locked", "github_not_connected", "github_unreachable"],
  "github.getDescription": ["vault_locked", "github_not_connected", "github_unreachable"],
  "github.findPull": [
    "vault_locked",
    "github_not_connected",
    "github_not_found",
    "github_rejected",
    "github_unreachable",
  ],
  "github.getPull": [
    "vault_locked",
    "github_not_connected",
    "github_not_found",
    "github_rejected",
    "github_unreachable",
  ],
  "github.listPullFiles": [
    "vault_locked",
    "github_not_connected",
    "github_not_found",
    "github_rejected",
    "github_unreachable",
  ],
  "github.mergePull": [
    "vault_locked",
    "github_not_connected",
    "github_not_found",
    "github_rejected",
    "github_unreachable",
    "github_head_moved",
    "github_not_mergeable",
    "audit_unavailable",
  ],
  "github.createIssue": [
    "vault_locked",
    "github_not_connected",
    "github_not_found",
    "github_rejected",
    "github_unreachable",
    "audit_unavailable",
  ],
  "github.listComments": ["vault_locked", "github_not_connected", "github_unreachable"],
  "github.addComment": ["vault_locked", "github_not_connected", "github_unreachable"],
  "github.addReaction": ["vault_locked", "github_not_connected", "github_unreachable"],
  "github.removeReaction": ["vault_locked", "github_not_connected", "github_unreachable"],
  "issues.create": [
    "issue_not_found",
    "issue_parent_too_deep",
    "issue_parent_other_project",
    "project_issues_external",
    "issue_link_limit_reached",
    "session_not_found",
    "session_not_started",
  ],
  "issues.list": [],
  "issues.get": ["issue_not_found"],
  "issues.openSlot": [
    "issue_not_found",
    "issue_slot_closed",
    "issue_slot_limit_reached",
    "issue_source_unreachable",
  ],
  "issues.callSlot": ["issue_not_found", "issue_slot_closed", "issue_source_unreachable"],
  "issues.closeSlot": [],
  "issues.getText": ["issue_not_found"],
  "issues.update": [
    "issue_not_found",
    "issue_unchanged",
    "issue_mirror_field",
    "issue_own_parent",
    "issue_parent_cycle",
    "issue_parent_too_deep",
    "issue_parent_other_project",
    "project_issues_external",
  ],
  "issues.setStatus": ["issue_not_found", "issue_status_move"],
  "issues.setLead": [
    "issue_not_found",
    "issue_closed",
    "already_linked",
    "not_linked",
    "session_not_found",
    "session_not_started",
  ],
  "issues.setHelper": [
    "issue_not_found",
    "issue_closed",
    "already_linked",
    "not_linked",
    "issue_helper_limit_reached",
    "session_not_found",
  ],
  "issues.addComment": ["issue_not_found"],
  "issues.setExternalLink": [
    "issue_not_found",
    "already_linked",
    "not_linked",
    "issue_link_limit_reached",
    "issue_mirror_field",
  ],
  "issues.getSource": [],
  "issues.setSource": [
    "issue_source_not_connected",
    "issue_source_not_found",
    "issue_source_unauthorized",
    "issue_source_unreachable",
  ],
  "issues.syncSource": ["project_issues_not_external", "issue_source_pending"],
  "issues.getGithub": [
    "issue_not_found",
    "issue_source_not_connected",
    "issue_source_unauthorized",
    "issue_source_unreachable",
    "issue_source_rate_limited",
  ],
  "issues.follow": ["follow_limit_reached", "issue_not_permitted"],
  "issues.listChildren": ["issue_not_found"],
  "artifacts.createBlank": [
    "artifact_not_found",
    "folder_not_found",
    "project_not_found",
    "different_owner",
    "artifact_storage_full",
  ],
  "artifacts.rename": ["artifact_not_found", "type_changed"],
  "artifacts.move": [
    "artifact_not_found",
    "folder_not_found",
    "project_not_found",
    "different_owner",
  ],
  "artifacts.delete": ["artifact_not_found"],
  "artifacts.listSessions": ["artifact_not_found"],
  "artifacts.linkSession": [
    "artifact_not_found",
    "session_not_found",
    "link_limit_reached",
  ],
  "artifacts.unlinkSession": ["artifact_not_found", "session_not_found"],
  "artifacts.follow": ["follow_limit_reached", "artifact_not_found"],
  "keptPages.add": ["artifact_not_found", "kept_page_limit_reached"],
  "keptPages.remove": [],
  "keptPages.follow": ["follow_limit_reached"],
  "folders.list": [],
  "folders.create": [
    "folder_not_found",
    "project_not_found",
    "different_owner",
    "library_limit_reached",
  ],
  "folders.rename": ["folder_not_found"],
  "folders.move": [
    "folder_not_found",
    "project_not_found",
    "folder_cycle",
    "different_owner",
    "library_limit_reached",
  ],
  "folders.delete": ["folder_not_found"],
  "workflows.list": [],
  "workflows.followList": ["follow_limit_reached"],
  "workflows.get": ["workflow_not_found", "workflow_run_not_found"],
  "workflows.save": [
    "workflow_invalid",
    "workflow_limit_reached",
    "workflow_session_refused",
  ],
  "workflows.delete": ["workflow_not_found", "workflow_running"],
  "workflows.runScript": [],
  "workflowRuns.list": ["workflow_not_found"],
  "workflowRuns.followList": ["follow_limit_reached", "workflow_not_found"],
  "workflowRuns.get": ["workflow_run_not_found"],
  "workflowRuns.followView": ["follow_limit_reached", "workflow_run_not_found"],
  "workflowRuns.getStep": ["workflow_run_not_found"],
  "workflowRuns.start": [
    "workflow_not_found",
    "workflow_unfinished",
    "workflow_run_limit_reached",
    "workflow_session_refused",
  ],
  "workflowRuns.answer": [
    "workflow_run_not_found",
    "workflow_not_asked",
    "workflow_answered",
  ],
  "workflowRuns.stop": ["workflow_run_not_found", "workflow_run_ended"],
  "workflowRuns.retry": [
    "workflow_run_not_found",
    "workflow_run_not_failed",
    "workflow_run_limit_reached",
  ],
  "definitions.list": [],
  "definitions.get": ["definition_not_found", "definition_version_not_found"],
  "definitions.readFile": [
    "definition_not_found",
    "definition_version_not_found",
    "definition_file_not_found",
  ],
  "definitions.listVersions": ["definition_not_found"],
  "definitions.listNumbers": ["definition_not_found"],
  "definitions.listTurns": ["definition_not_found"],
  "definitions.convert": ["definition_invalid"],
  "definitions.save": [
    "definition_not_found",
    "definition_version_not_found",
    "definition_skill_not_found",
    "definition_invalid",
    "definition_changed",
    "definition_archived",
    "definitions_full",
    "definition_versions_full",
  ],
  "definitions.setInUse": [
    "definition_not_found",
    "definition_version_not_found",
    "definition_changed",
    "definition_archived",
  ],
  "definitions.setArchived": ["definition_not_found"],
  "definitions.setLook": ["definition_not_found", "definition_archived"],
  "definitions.listFound": [],
  "definitions.addFound": [
    "definition_not_found",
    "definition_skill_not_found",
    "definition_invalid",
    "definition_changed",
    "definition_archived",
    "definitions_full",
    "definition_versions_full",
  ],
}
