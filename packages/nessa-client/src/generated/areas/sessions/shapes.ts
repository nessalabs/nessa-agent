/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
export type AreaShapeName =
  | "ApprovalModeChange"
  | "AttachmentsBeginUploadResult"
  | "AttachmentsWriteUploadResult"
  | "CatalogueDescriptor"
  | "CatalogueEntryKey"
  | "CatalogueManifestRequest"
  | "CataloguePass"
  | "ChangeFlow"
  | "ChangeGuide"
  | "ChangeOverview"
  | "ChangeSmaller"
  | "ChangeSmallerGroup"
  | "ChangeSmallerRest"
  | "ChangedFile"
  | "ChangedStatus"
  | "ChangesGetGuideResult"
  | "ChangesListResult"
  | "ChangesPath"
  | "ChangesReadFileResult"
  | "ChangesRepository"
  | "ChangesSetGuideResult"
  | "ChangesTotals"
  | "ChangesVersion"
  | "CompactionReportingSupport"
  | "CompanionLends"
  | "DecisionAgentGuess"
  | "DecisionChangeNote"
  | "DecisionDayBucket"
  | "DecisionHelperAnswered"
  | "DecisionHelperFlags"
  | "DecisionHelperNote"
  | "DecisionHelperReturn"
  | "DecisionHelperSettingsState"
  | "DecisionLogRow"
  | "DecisionOverviewTotals"
  | "DecisionProjectSummary"
  | "DecisionRecentActor"
  | "DecisionRecentRow"
  | "DecisionRuleQuestion"
  | "DecisionsDeleteHelperNoteResult"
  | "DecisionsExplainResult"
  | "DecisionsGetHelperQueueResult"
  | "DecisionsGetOverviewResult"
  | "DecisionsListSettledResult"
  | "DecisionsSetAutoPickResult"
  | "DecisionsSetHelperResult"
  | "DecisionsShowAnywayResult"
  | "ElicitationForwardingSupport"
  | "FileLines"
  | "FileRef"
  | "GuidePart"
  | "ImageAttachment"
  | "IncomingElicitationSupport"
  | "LinkedFile"
  | "ModelChange"
  | "ModelChangeEffect"
  | "ModelSwitchReportingSupport"
  | "NativeHookSuppressionSupport"
  | "OwnerDecision"
  | "OwnerDecisionOutcome"
  | "OwnerDecisionState"
  | "PermissionDeferralSupport"
  | "PermissionDenialSupport"
  | "PermissionReviewNotice"
  | "PermissionReviewWaiting"
  | "PermissionRule"
  | "PermissionRuleEffect"
  | "PermissionRuleReach"
  | "PermissionRulesListResult"
  | "PermissionRulesRevokeResult"
  | "PolicyCloseAgentSessionSupport"
  | "PolicyEndTurnSupport"
  | "PreToolPolicySupport"
  | "Project"
  | "ProjectFile"
  | "ProjectFileMatch"
  | "ProjectFilePath"
  | "ProjectFilesGetBranchResult"
  | "ProjectFilesListResult"
  | "ProjectFilesReadResult"
  | "ProjectFilesSearchResult"
  | "ProjectFolderPack"
  | "ProjectIcon"
  | "ProjectPlace"
  | "ProjectRuleHistoryEntry"
  | "ProjectRuleProposal"
  | "ProjectRuleRecord"
  | "ProjectRuleSource"
  | "ProjectTwin"
  | "ProjectTwinOf"
  | "ProjectsChangeRuleResult"
  | "ProjectsCreateResult"
  | "ProjectsGetIconResult"
  | "ProjectsListBranchesResult"
  | "ProjectsListResult"
  | "ProjectsListRulesResult"
  | "ProjectsMarkSteersEvaluatedResult"
  | "ProjectsPackFolderResult"
  | "ProjectsReadFolderPackResult"
  | "ProjectsSetCoordinatorResult"
  | "ProjectsSetDefaultsResult"
  | "ProjectsSetHomeResult"
  | "ProjectsSetOwnBranchesResult"
  | "ProjectsWriteFolderPackResult"
  | "PullGuidesGetResult"
  | "QuestionsReadResult"
  | "RecordPageRequest"
  | "RecordWireRecord"
  | "ReplyStyleChoice"
  | "ReplyStyleEffective"
  | "ReplyStyleMode"
  | "ReplyStyleRoles"
  | "ReplyStyles"
  | "ReviewsReadResult"
  | "RuleChanged"
  | "ScorecardChanges"
  | "ScorecardListMoreRunsResult"
  | "ScorecardListMoreSteersResult"
  | "ScorecardListMoreToolsResult"
  | "ScorecardListRulesResult"
  | "ScorecardListRunsResult"
  | "ScorecardListSteersResult"
  | "ScorecardListToolsResult"
  | "ScorecardLongestWait"
  | "ScorecardOverview"
  | "ScorecardRule"
  | "ScorecardRuleState"
  | "ScorecardRuleUse"
  | "ScorecardRulesSummary"
  | "ScorecardSendSteersResult"
  | "ScorecardSpot"
  | "ScorecardStanding"
  | "ScorecardStandingState"
  | "ScorecardSteer"
  | "ScorecardSteerKind"
  | "ScorecardSteerOrigin"
  | "ScorecardSteerOriginKind"
  | "ScorecardTestsStand"
  | "ScorecardTestsState"
  | "ScorecardTimeSpent"
  | "ScorecardToolFailure"
  | "ScorecardToolGroup"
  | "ScorecardToolGroupKind"
  | "ScorecardToolGroupPart"
  | "ScorecardToolNotRunBy"
  | "ScorecardToolRun"
  | "ScorecardToolRunEnd"
  | "ScorecardToolRunState"
  | "ScorecardToolSection"
  | "ScorecardToolSectionId"
  | "Sequence"
  | "SequenceActor"
  | "SequenceStep"
  | "SessionAgentFeatures"
  | "SessionAgentPlan"
  | "SessionAgentSource"
  | "SessionAgentView"
  | "SessionAirport"
  | "SessionAnswerOption"
  | "SessionAnsweredAsk"
  | "SessionArtifactReference"
  | "SessionAsked"
  | "SessionAttachmentEvidenceFailure"
  | "SessionBrowserAsk"
  | "SessionBrowserStep"
  | "SessionBrowserStepKind"
  | "SessionBrowserTab"
  | "SessionBrowserTool"
  | "SessionBudgetExhausted"
  | "SessionCapabilities"
  | "SessionCarriedTurn"
  | "SessionChild"
  | "SessionCommandOutcome"
  | "SessionCommandReceipt"
  | "SessionCommandStage"
  | "SessionCompanion"
  | "SessionCompanionUse"
  | "SessionCompanionUseNumber"
  | "SessionCreateResult"
  | "SessionDisposition"
  | "SessionEarlier"
  | "SessionEvent"
  | "SessionEventKind"
  | "SessionFigureFacts"
  | "SessionFlight"
  | "SessionHandoff"
  | "SessionHandoffAgent"
  | "SessionIdentity"
  | "SessionKeyAsk"
  | "SessionLease"
  | "SessionLifecycle"
  | "SessionLifecyclePhase"
  | "SessionLive"
  | "SessionMcpTool"
  | "SessionMessage"
  | "SessionMessageDelivery"
  | "SessionMessageDraft"
  | "SessionMessageMcpApp"
  | "SessionMessageReceipt"
  | "SessionMessageRetiredReason"
  | "SessionMessageState"
  | "SessionMessageStatus"
  | "SessionNote"
  | "SessionNoteAuthor"
  | "SessionNoteAuthorKind"
  | "SessionNoticeKind"
  | "SessionObserveCursor"
  | "SessionPageAsk"
  | "SessionPageFile"
  | "SessionPart"
  | "SessionPartPosition"
  | "SessionPending"
  | "SessionPendingMode"
  | "SessionPermission"
  | "SessionPermissionAsk"
  | "SessionPermissionDeadline"
  | "SessionPermissionOption"
  | "SessionPermissionOptionEffect"
  | "SessionPermissionOrigin"
  | "SessionPermissionOriginKind"
  | "SessionPersonWords"
  | "SessionPlanStep"
  | "SessionPromptUsage"
  | "SessionPublishAsk"
  | "SessionPullAsk"
  | "SessionPush"
  | "SessionPushedCommit"
  | "SessionQuestion"
  | "SessionQuestionChoice"
  | "SessionReceipt"
  | "SessionReorderOutcome"
  | "SessionReviewEntry"
  | "SessionRing"
  | "SessionRow"
  | "SessionRuntime"
  | "SessionSandbox"
  | "SessionSelectionErrorDetails"
  | "SessionSelectionOutcome"
  | "SessionSetup"
  | "SessionSetupStep"
  | "SessionSkippedAsk"
  | "SessionStartupFailure"
  | "SessionStartupFailureCode"
  | "SessionTimerClock"
  | "SessionTimerFacts"
  | "SessionTool"
  | "SessionToolChange"
  | "SessionToolStep"
  | "SessionTurnFacts"
  | "SessionUnreadable"
  | "SessionUsageLimit"
  | "SessionView"
  | "SessionViewAction"
  | "SessionViewClock"
  | "SessionViewFollowed"
  | "SessionViewPress"
  | "SessionWeather"
  | "SessionWeatherHour"
  | "SessionWorkOutcome"
  | "SessionWorkStanding"
  | "SessionWorktreeSetup"
  | "SessionWorktreeSetupCause"
  | "SessionWorktreeSetupOutcome"
  | "SessionWorktreeSetupState"
  | "SessionsGetActiveTurnResult"
  | "SessionsGetCatalogEntryResult"
  | "SessionsGetCatalogHeadResult"
  | "SessionsGetNoteResult"
  | "SessionsGetReceiptResult"
  | "SessionsGetRecordsHeadResult"
  | "SessionsGetSetupResult"
  | "SessionsGetWebhookCursorResult"
  | "SessionsGetWorkResult"
  | "SessionsListAllResult"
  | "SessionsListCatalogResult"
  | "SessionsListDecisionsResult"
  | "SessionsListFollowed"
  | "SessionsListRecordsResult"
  | "SessionsListResult"
  | "SessionsLive"
  | "SessionsReorderTurnsResult"
  | "SessionsResetSandboxResult"
  | "SessionsResetWebhookCursorResult"
  | "SessionsSetAgentResult"
  | "SessionsSetApprovalModeResult"
  | "SessionsSetModelResult"
  | "SessionsSetupResult"
  | "SessionsShared"
  | "SessionsWorkResult"
  | "StepAgent"
  | "StepAgents"
  | "StepPick"
  | "TranscriptAttachment"
  | "TranscriptAttachmentRange"
  | "TranscriptPage"
  | "TranscriptTool"
  | "TranscriptTurn"
  | "TurnFollowed"
  | "TurnOutcome"
  | "TurnState"
  | "UploadedFileAttachment"
  | "VoiceCall"
  | "VoiceCallToolResult"
  | "VoiceRenewCallResult"
  | "VoiceStatus"
  | "VoiceTransport"
  | "WorkStep"
export const areaShapeSources: Readonly<Record<AreaShapeName, string>> = {
  ApprovalModeChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"requestedMode":{"$ref":"ApprovalMode"},"status":{"type":["string"],"enum":["changing","recovery_required"]}},"required":["requestId","requestedMode","status"]}',
  AttachmentsBeginUploadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"state":{"type":["string"],"enum":["stored","upload_required"]},"ticket":{"type":["string","null"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"},"expiresAtMs":{"type":["integer","null"],"minimum":0},"digest":{"type":["string","null"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string","null"],"minLength":3,"maxLength":127},"size":{"type":["integer","null"],"minimum":1}},"required":["requestId","state","ticket","expiresAtMs","digest","mediaType","size"]}',
  AttachmentsWriteUploadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0},"digest":{"type":["string","null"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string","null"],"minLength":3,"maxLength":127},"size":{"type":["integer","null"],"minimum":1}},"required":["received","digest","mediaType","size"]}',
  CatalogueDescriptor:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"$ref":"CatalogueEntryKey"},"revision":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"deleted":{"type":["boolean"]}},"required":["key","revision","deleted"]}',
  CatalogueEntryKey:
    '{"type":["object"],"additionalProperties":false,"properties":{"creation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"id":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128}},"required":["creation","id"]}',
  CatalogueManifestRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"pass":{"$ref":"CataloguePass"},"maxEntries":{"type":["integer"],"minimum":1,"maximum":256}},"required":["pass","maxEntries"]}',
  CataloguePass:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"completed":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"boundary":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"after":{"$ref":"CatalogueEntryKey"},"generation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"}},"required":["scope","completed","boundary","generation"]}',
  ChangeFlow:
    '{"type":["object"],"additionalProperties":false,"properties":{"before":{"$ref":"Sequence"},"after":{"$ref":"Sequence"},"unchanged":{"type":["string"],"minLength":1,"maxLength":600,"x-utf8MaxBytes":600}},"required":[],"allOf":[{"oneOf":[{"required":["before","after"],"not":{"required":["unchanged"]}},{"required":["unchanged"],"not":{"anyOf":[{"required":["before"]},{"required":["after"]}]}}]}]}',
  ChangeGuide:
    '{"type":["object"],"additionalProperties":false,"properties":{"overview":{"$ref":"ChangeOverview"},"parts":{"type":["array"],"items":{"$ref":"GuidePart"},"maxItems":64},"smaller":{"$ref":"ChangeSmaller"}},"required":["overview","parts"]}',
  ChangeOverview:
    '{"type":["object"],"additionalProperties":false,"properties":{"title":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320},"summary":{"type":["string"],"minLength":1,"maxLength":600,"x-utf8MaxBytes":2400},"points":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800},"maxItems":5,"minItems":3},"flow":{"$ref":"ChangeFlow"}},"required":["title","summary","points","flow"]}',
  ChangeSmaller:
    '{"type":["object"],"additionalProperties":false,"properties":{"summary":{"type":["string"],"minLength":1,"maxLength":600,"x-utf8MaxBytes":2400},"groups":{"type":["array"],"items":{"$ref":"ChangeSmallerGroup"},"maxItems":16,"minItems":0},"rest":{"$ref":"ChangeSmallerRest"}},"required":["summary","groups"],"allOf":[{"if":{"not":{"required":["rest"]}},"then":{"properties":{"groups":{"minItems":1}}}}]}',
  ChangeSmallerGroup:
    '{"type":["object"],"additionalProperties":false,"properties":{"label":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320},"files":{"type":["array"],"items":{"$ref":"FileRef"},"maxItems":2000,"minItems":1}},"required":["label","files"]}',
  ChangeSmallerRest:
    '{"type":["object"],"additionalProperties":false,"properties":{"label":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320}},"required":["label"]}',
  ChangedFile:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"$ref":"ChangesPath"},"oldPath":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+)*$"},"status":{"$ref":"ChangedStatus"},"additions":{"type":["integer"],"minimum":0},"deletions":{"type":["integer"],"minimum":0},"binary":{"type":["boolean"]},"newBlob":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"},"oldBlob":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"},"largeStamp":{"type":["string","null"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[0-9]+:[0-9]+$"}},"required":["path","oldPath","status","additions","deletions","binary","newBlob","oldBlob","largeStamp"],"allOf":[{"if":{"properties":{"status":{"const":"renamed"}},"required":["status"]},"then":{"properties":{"oldPath":{"type":["string"]}}},"else":{"if":{"properties":{"status":{"const":"submodule"}},"required":["status"]},"else":{"properties":{"oldPath":{"type":["null"]}}}}},{"if":{"properties":{"status":{"const":"added"}},"required":["status"]},"then":{"properties":{"oldBlob":{"type":["null"]}}},"else":{"if":{"properties":{"status":{"enum":["modified","deleted","renamed"]}},"required":["status"]},"then":{"properties":{"oldBlob":{"type":["string"]}}}}},{"if":{"properties":{"status":{"const":"deleted"}},"required":["status"]},"then":{"properties":{"newBlob":{"type":["null"]},"largeStamp":{"type":["null"]}}},"else":{"if":{"properties":{"status":{"const":"submodule"}},"required":["status"]},"then":{"properties":{"largeStamp":{"type":["null"]}}}}},{"oneOf":[{"properties":{"largeStamp":{"type":["null"]}}},{"properties":{"largeStamp":{"type":["string"]},"newBlob":{"type":["null"]},"status":{"enum":["added","modified"]}}}]},{"if":{"properties":{"status":{"enum":["added","modified","renamed"]}},"required":["status"]},"then":{"not":{"properties":{"newBlob":{"type":["null"]},"largeStamp":{"type":["null"]}}}}}]}',
  ChangedStatus:
    '{"type":["string"],"enum":["added","modified","deleted","renamed","submodule"]}',
  ChangesGetGuideResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"guide":{"$ref":"ChangeGuide"},"version":{"$ref":"ChangesVersion"}},"required":[],"allOf":[{"oneOf":[{"required":["root","guide","version"]},{"not":{"anyOf":[{"required":["guide"]},{"required":["version"]}]}}]}]}',
  ChangesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["ready","moved","notRepository","elsewhere","folderMissing"]},"version":{"$ref":"ChangesVersion"},"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"repository":{"$ref":"ChangesRepository"},"items":{"type":["array"],"items":{"$ref":"ChangedFile"},"maxItems":256},"offset":{"type":["integer"],"minimum":0,"maximum":1999},"next":{"type":["integer"],"minimum":1,"maximum":1999},"totals":{"$ref":"ChangesTotals"},"truncated":{"type":["boolean"]}},"required":["state"],"allOf":[{"if":{"properties":{"state":{"const":"ready"}},"required":["state"]},"then":{"required":["version","root","repository","items","offset","totals","truncated"]},"else":{"not":{"anyOf":[{"required":["version"]},{"required":["root"]},{"required":["repository"]},{"required":["items"]},{"required":["offset"]},{"required":["next"]},{"required":["totals"]},{"required":["truncated"]}]}}}]}',
  ChangesPath:
    '{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000]+)*$"}',
  ChangesReadFileResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["ready","binary","tooLarge","changed","missing","moved"]},"size":{"type":["integer"],"minimum":0,"maximum":524288},"offset":{"type":["integer"],"minimum":0,"maximum":524287},"data":{"type":["string"],"maxLength":43692},"limit":{"type":["integer"],"const":524288}},"required":["state"],"allOf":[{"if":{"properties":{"state":{"const":"ready"}},"required":["state"]},"then":{"required":["size","offset","data"]},"else":{"not":{"anyOf":[{"required":["size"]},{"required":["offset"]},{"required":["data"]}]}}},{"if":{"properties":{"state":{"const":"tooLarge"}},"required":["state"]},"then":{"required":["limit"]},"else":{"not":{"anyOf":[{"required":["limit"]}]}}}]}',
  ChangesRepository:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"branch":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"baseRef":{"type":["string","null"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"baseCommit":{"type":["string","null"],"minLength":40,"maxLength":64,"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"},"github":{"type":["string","null"],"minLength":3,"maxLength":256}},"required":["name","branch","baseRef","baseCommit","github"]}',
  ChangesSetGuideResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"root":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"version":{"$ref":"ChangesVersion"}},"required":["root","version"]}',
  ChangesTotals:
    '{"type":["object"],"additionalProperties":false,"properties":{"files":{"type":["integer"],"minimum":0},"additions":{"type":["integer"],"minimum":0},"deletions":{"type":["integer"],"minimum":0}},"required":["files","additions","deletions"]}',
  ChangesVersion:
    '{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}',
  CompactionReportingSupport:
    '{"type":["string"],"enum":["unsupported_not_implemented","supported_with_invocation_correlation"]}',
  CompanionLends: '{"type":["string"],"enum":["everything","reading","nothing"]}',
  DecisionAgentGuess:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"count":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["text","count"]}',
  DecisionChangeNote:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["text","atMs"]}',
  DecisionDayBucket:
    '{"type":["object"],"additionalProperties":false,"properties":{"dayMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"byYou":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"byHelper":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["dayMs","byYou","byHelper"]}',
  DecisionHelperAnswered:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160},"choice":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"reason":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["sessionId","askId","question","choice","reason","atMs"]}',
  DecisionHelperFlags:
    '{"type":["object"],"additionalProperties":false,"properties":{"screen":{"type":["boolean"]},"sendBack":{"type":["boolean"]},"easyChoices":{"type":["string"],"enum":["you","wait","helper"]},"easyAfterSeconds":{"type":["integer"],"minimum":60,"maximum":86400},"askWhy":{"type":["boolean"]},"ruleQuestions":{"type":["boolean"]},"agent":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"model":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["screen","sendBack","easyChoices","easyAfterSeconds","askWhy","ruleQuestions"]}',
  DecisionHelperNote:
    '{"type":["object"],"additionalProperties":false,"properties":{"noteId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"source":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"ruleRev":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["noteId","text","source"]}',
  DecisionHelperReturn:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":160,"x-utf8MaxBytes":160},"why":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["sessionId","askId","question","why","atMs"]}',
  DecisionHelperSettingsState:
    '{"type":["object"],"additionalProperties":false,"properties":{"defaults":{"$ref":"DecisionHelperFlags"},"own":{"$ref":"DecisionHelperFlags"},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["defaults","revision"]}',
  DecisionLogRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"projectId":{"type":["string"],"minLength":1,"maxLength":128},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"ask":{"$ref":"OwnerAsk"},"outcome":{"$ref":"OwnerDecisionOutcome"},"againstRecommendation":{"type":["boolean"]},"reason":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"explainedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"helperReason":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"changes":{"type":["array"],"maxItems":16,"items":{"$ref":"DecisionChangeNote"}},"askedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"shownAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"decidedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["askId","projectId","ask","againstRecommendation","changes","askedAtMs"]}',
  DecisionOverviewTotals:
    '{"type":["object"],"additionalProperties":false,"properties":{"decided":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"byYou":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"byHelper":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"against":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sentBack":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"guessed":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"predicted":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"rules":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["decided","byYou","byHelper","against","sentBack","guessed","predicted","rules"]}',
  DecisionProjectSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128},"name":{"type":["string"],"minLength":1,"maxLength":128},"totals":{"$ref":"DecisionOverviewTotals"},"vision":{"type":["boolean"]}},"required":["projectId","name","totals","vision"]}',
  DecisionRecentActor: '{"type":["string"],"enum":["you","helper","sent-back"]}',
  DecisionRecentRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"answer":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"by":{"$ref":"DecisionRecentActor"},"against":{"type":["boolean"]},"taught":{"type":["string"],"minLength":1,"maxLength":1088,"x-utf8MaxBytes":1088},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"canShowAnyway":{"type":["boolean"]}},"required":["askId","question","answer","by","against","canShowAnyway"]}',
  DecisionRuleQuestion:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"askId":{"type":["string"],"pattern":"^[0-9a-f]{32}$"},"question":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240}},"required":["sessionId","askId","question"]}',
  DecisionsDeleteHelperNoteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"deleted":{"type":["boolean"]}},"required":["deleted"]}',
  DecisionsExplainResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"reason":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"explainedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["askId","reason","explainedAtMs"]}',
  DecisionsGetHelperQueueResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"screening":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"returned":{"type":["array"],"maxItems":64,"items":{"$ref":"DecisionHelperReturn"}},"answered":{"type":["array"],"maxItems":64,"items":{"$ref":"DecisionHelperAnswered"}},"truncated":{"type":["boolean"]}},"required":["screening","returned","answered","truncated"]}',
  DecisionsGetOverviewResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128},"days":{"type":["array"],"maxItems":14,"items":{"$ref":"DecisionDayBucket"}},"totals":{"$ref":"DecisionOverviewTotals"},"projects":{"type":["array"],"maxItems":256,"items":{"$ref":"DecisionProjectSummary"}},"recent":{"type":["array"],"maxItems":20,"items":{"$ref":"DecisionRecentRow"}},"proposals":{"type":["array"],"maxItems":64,"items":{"$ref":"ProjectRuleProposal"}},"guesses":{"type":["array"],"maxItems":20,"items":{"$ref":"DecisionAgentGuess"}},"nextQuestion":{"$ref":"DecisionRuleQuestion"},"helper":{"$ref":"DecisionHelperSettingsState"},"notes":{"type":["array"],"maxItems":64,"items":{"$ref":"DecisionHelperNote"}},"truncated":{"type":["boolean"]},"notesTruncated":{"type":["boolean"]}},"required":["days","totals","projects","recent","proposals","guesses","helper","notes","truncated","notesTruncated"]}',
  DecisionsListSettledResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":100,"items":{"$ref":"DecisionLogRow"}},"next":{"type":["string"],"minLength":1,"maxLength":128}},"required":["items"]}',
  DecisionsSetAutoPickResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  DecisionsSetHelperResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"helper":{"$ref":"DecisionHelperSettingsState"}},"required":["helper"]}',
  DecisionsShowAnywayResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"ask":{"$ref":"OwnerAsk"}},"required":["ask"]}',
  ElicitationForwardingSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_with_correlated_round_trip"]}',
  FileLines:
    '{"type":["object"],"additionalProperties":false,"properties":{"start":{"type":["integer"],"minimum":1},"end":{"type":["integer"],"minimum":1}},"required":["start","end"]}',
  FileRef:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"$ref":"ChangesPath"},"lines":{"$ref":"FileLines"}},"required":["path"]}',
  GuidePart:
    '{"type":["object"],"additionalProperties":false,"properties":{"title":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"body":{"type":["string"],"minLength":1,"maxLength":4000,"x-utf8MaxBytes":16000},"files":{"type":["array"],"items":{"$ref":"FileRef"},"maxItems":2000,"minItems":1}},"required":["title","body","files"]}',
  ImageAttachment:
    '{"type":["object"],"additionalProperties":false,"properties":{"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string"],"enum":["image/png","image/jpeg","image/gif","image/webp"]},"size":{"type":["integer"],"minimum":1,"maximum":5242880}},"required":["digest","mediaType","size"]}',
  IncomingElicitationSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_with_correlated_round_trip"]}',
  LinkedFile:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096,"pattern":"^(?:/(?!\\\\.{1,2}(?:/|$))[^/\\\\u0000-\\\\u001f\\\\u007f\\\\u0080-\\\\u009f]+)+$"}},"required":["path"]}',
  ModelChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"status":{"type":["string"],"enum":["changing","recovery_required"]},"requestedModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["requestId","requestedModel","status"]}',
  ModelChangeEffect: '{"type":["string"],"enum":["subsequentResponses","nextTurn"]}',
  ModelSwitchReportingSupport:
    '{"type":["string"],"enum":["unsupported_not_implemented","supported_after_validated_switch"]}',
  NativeHookSuppressionSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_user_configured_hooks"]}',
  OwnerDecision:
    '{"type":["object"],"additionalProperties":false,"properties":{"ask":{"$ref":"OwnerAsk"},"outcome":{"$ref":"OwnerDecisionOutcome"},"autoPickPaused":{"type":["boolean"],"const":true},"autoPickDueAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"canShowAnyway":{"type":["boolean"],"const":true}},"required":["ask"]}',
  OwnerDecisionOutcome:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"OwnerDecisionState"},"text":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"reason":{"type":["string"],"maxLength":1024,"x-utf8MaxBytes":1024},"choice":{"type":["integer"],"minimum":0,"maximum":3},"by":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"settledBy":{"type":["string"],"enum":["session","pill","voice","auto_pick","helper"]},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","atMs"]}',
  OwnerDecisionState:
    '{"type":["string"],"enum":["decided","returned","replaced","withdrawn"]}',
  PermissionDeferralSupport:
    '{"type":["string"],"enum":["unsupported_not_implemented","unsupported","supported_with_nonterminal_outcome"]}',
  PermissionDenialSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_offered_permission_reviews"]}',
  PermissionReviewNotice:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"tool":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["sessionId","turnId","permissionId","tool"]}',
  PermissionReviewWaiting:
    '{"type":["object"],"additionalProperties":false,"properties":{"reviews":{"type":["array"],"maxItems":128,"items":{"$ref":"PermissionReviewNotice"}}},"required":["reviews"]}',
  PermissionRule:
    '{"type":["object"],"additionalProperties":false,"properties":{"ruleId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"workspace":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"source":{"type":["string"],"enum":["claude","codex"]},"tool":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"reach":{"$ref":"PermissionRuleReach"},"target":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"effect":{"$ref":"PermissionRuleEffect"}},"required":["ruleId","revision","workspace","source","tool","reach","effect"]}',
  PermissionRuleEffect: '{"type":["string"],"enum":["allow","deny"]}',
  PermissionRuleReach:
    '{"type":["string"],"enum":["tool","command","reading","changes","site"]}',
  PermissionRulesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"items":{"type":["array"],"maxItems":256,"items":{"$ref":"PermissionRule"}}},"required":["requestId","items"]}',
  PermissionRulesRevokeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]}},"required":["requestId","applied"]}',
  PolicyCloseAgentSessionSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_session"]}',
  PolicyEndTurnSupport:
    '{"type":["string"],"enum":["unknown","unsupported","supported_for_current_invocation"]}',
  PreToolPolicySupport:
    '{"type":["string"],"enum":["unknown","unsupported_not_implemented","supported_at_permission_gate"]}',
  Project:
    '{"type":["object"],"additionalProperties":false,"properties":{"owner":{"$ref":"WorkOwner"},"projectId":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"name":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320},"folder":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"folderMade":{"type":["boolean"]},"agent":{"type":["string","null"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"notes":{"type":["string"],"maxLength":8192,"x-utf8MaxBytes":8192},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"coordinatorSessionId":{"type":["string","null"]},"coordinatorOn":{"type":["boolean"]},"ownBranches":{"type":["boolean"]},"place":{"$ref":"ProjectPlace"},"twinOf":{"anyOf":[{"$ref":"ProjectTwinOf"},{"type":["null"]}]}},"required":["projectId","name","folder","folderMade","agent","model","approvalMode","notes","createdAtMs","coordinatorSessionId","coordinatorOn","ownBranches","place","twinOf","owner"]}',
  ProjectFile:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"$ref":"ProjectFilePath"},"kind":{"type":["string"],"enum":["folder","file"]},"size":{"type":["integer"],"minimum":0},"change":{"type":["string"],"enum":["added","modified","deleted"]}},"required":["path","kind"]}',
  ProjectFileMatch:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"$ref":"ProjectFilePath"},"line":{"type":["integer"],"minimum":1},"text":{"type":["string"],"maxLength":240}},"required":["path"]}',
  ProjectFilePath:
    '{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}',
  ProjectFilesGetBranchResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"branch":{"type":["string"],"minLength":1,"maxLength":1024},"repository":{"type":["string"],"minLength":3,"maxLength":256}},"required":[]}',
  ProjectFilesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"minItems":0,"maxItems":1000,"items":{"$ref":"ProjectFile"}},"next":{"type":["string"],"maxLength":4097,"x-utf8MaxBytes":4097,"minLength":1}},"required":["items"]}',
  ProjectFilesReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["ready","binary","missing"]},"size":{"type":["integer"],"minimum":0},"offset":{"type":["integer"],"minimum":0},"version":{"type":["string"],"maxLength":64},"data":{"type":["string"],"maxLength":43692}},"required":["state","size","offset","version"]}',
  ProjectFilesSearchResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"minItems":0,"maxItems":200,"items":{"$ref":"ProjectFileMatch"}},"truncated":{"type":["boolean"]}},"required":["items","truncated"]}',
  ProjectFolderPack:
    '{"type":["object"],"additionalProperties":false,"properties":{"size":{"type":["integer"],"minimum":1,"maximum":67108864},"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"history":{"type":["boolean"]}},"required":["size","digest","history"]}',
  ProjectIcon:
    '{"type":["object"],"additionalProperties":false,"properties":{"mediaType":{"type":["string"],"enum":["image/png","image/jpeg","image/svg+xml"]},"data":{"type":["string"],"maxLength":87384}},"required":["mediaType","data"]}',
  ProjectPlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"homeBox":{"type":["string","null"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"twins":{"type":["array"],"minItems":0,"maxItems":32,"items":{"$ref":"ProjectTwin"}}},"required":["revision","homeBox","twins"]}',
  ProjectRuleHistoryEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"action":{"type":["string"],"enum":["confirm","edit","retire","decline"]},"actor":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240}},"required":["revision","action","actor","atMs","text"]}',
  ProjectRuleProposal:
    '{"type":["object"],"additionalProperties":false,"properties":{"proposalId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"proposer":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"source":{"$ref":"ProjectRuleSource"},"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"baseRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"stale":{"type":["boolean"]},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["proposalId","projectId","text","proposer","source","baseRevision","stale","createdAtMs"]}',
  ProjectRuleRecord:
    '{"type":["object"],"additionalProperties":false,"properties":{"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"text":{"type":["string"],"minLength":1,"maxLength":240,"x-utf8MaxBytes":240},"state":{"type":["string"],"enum":["confirmed","retired","declined"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"source":{"$ref":"ProjectRuleSource"},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"history":{"type":["array"],"maxItems":64,"items":{"$ref":"ProjectRuleHistoryEntry"}}},"required":["ruleId","projectId","text","state","revision","source","updatedAtMs"]}',
  ProjectRuleSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"type":["string"],"enum":["vision_doc","decision_ask","confirmed_assumption","rule_question","helper_note","manual"]},"label":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"askId":{"type":["string"],"pattern":"^[0-9a-f]{32}$"},"assumption":{"type":["integer"],"minimum":0,"maximum":3},"visionUrl":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"contentHash":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["kind","label"]}',
  ProjectTwin:
    '{"type":["object"],"additionalProperties":false,"properties":{"box":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"project":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":["box","project"]}',
  ProjectTwinOf:
    '{"type":["object"],"additionalProperties":false,"properties":{"gateway":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":200},"project":{"type":["string"],"minLength":7,"maxLength":13,"pattern":"^(default|ch_[a-z2-7]{10})$"},"coordinator":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"session":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["gateway","project"]}',
  ProjectsChangeRuleResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"rule":{"$ref":"ProjectRuleRecord"},"proposal":{"$ref":"ProjectRuleProposal"},"askId":{"type":["string"],"pattern":"^[0-9a-f]{32}$"},"truncated":{"type":["boolean"]}},"required":["projectId","truncated"]}',
  ProjectsCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"project":{"$ref":"Project"},"issues":{"$ref":"IssueSourceView"}},"required":["project"]}',
  ProjectsGetIconResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"icon":{"anyOf":[{"$ref":"ProjectIcon"},{"type":["null"]}]}},"required":["icon"]}',
  ProjectsListBranchesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"minItems":0,"maxItems":200,"items":{"type":["string"],"minLength":1,"maxLength":1024}},"current":{"type":["string"],"minLength":1,"maxLength":1024},"truncated":{"type":["boolean"]}},"required":["items","truncated"]}',
  ProjectsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"minItems":0,"maxItems":1001,"items":{"$ref":"Project"}},"complete":{"type":["boolean"]},"next":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"}},"required":["items","complete"]}',
  ProjectsListRulesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"items":{"type":["array"],"maxItems":128,"items":{"$ref":"ProjectRuleRecord"}},"proposals":{"type":["array"],"maxItems":64,"items":{"$ref":"ProjectRuleProposal"}},"truncated":{"type":["boolean"]}},"required":["projectId","items","proposals","truncated"]}',
  ProjectsMarkSteersEvaluatedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"marked":{"type":["integer"],"minimum":0,"maximum":4294967295}},"required":["marked"]}',
  ProjectsPackFolderResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pack":{"$ref":"ProjectFolderPack"}},"required":["pack"]}',
  ProjectsReadFolderPackResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"data":{"type":["string"],"maxLength":43692}},"required":["data"]}',
  ProjectsSetCoordinatorResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"project":{"$ref":"Project"}},"required":["project"]}',
  ProjectsSetDefaultsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"project":{"$ref":"Project"}},"required":["project"]}',
  ProjectsSetHomeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"project":{"$ref":"Project"}},"required":["project"]}',
  ProjectsSetOwnBranchesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"project":{"$ref":"Project"}},"required":["project"]}',
  ProjectsWriteFolderPackResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"received":{"type":["integer"],"minimum":0,"maximum":67108864},"seeded":{"type":["boolean"]}},"required":["received","seeded"]}',
  PullGuidesGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"guide":{"$ref":"ChangeGuide"},"current":{"type":["boolean"]}},"required":["current"]}',
  QuestionsReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"totalBytes":{"type":["integer"],"minimum":0,"maximum":268435456},"data":{"type":["string"],"maxLength":43692}},"required":["offset","totalBytes","data"]}',
  RecordPageRequest:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"after":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"target":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"maxRecords":{"type":["integer"],"minimum":1,"maximum":16},"maxPayloadBytes":{"type":["integer"],"minimum":1,"maximum":65546},"maxRecordBytes":{"type":["integer"],"minimum":1,"maximum":65546}},"required":["scope","after","target","maxRecords","maxPayloadBytes","maxRecordBytes"]}',
  RecordWireRecord:
    '{"type":["object"],"additionalProperties":false,"properties":{"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"id":{"type":["string"],"x-utf8MaxBytes":128},"payload":{"type":["string"],"minLength":4,"maxLength":87396,"pattern":"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$"}},"required":["position","id","payload"]}',
  ReplyStyleChoice:
    '{"type":["object"],"additionalProperties":false,"required":["mode"],"properties":{"mode":{"$ref":"ReplyStyleMode"},"text":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}}}',
  ReplyStyleEffective:
    '{"type":["object"],"additionalProperties":false,"required":["coordinator","session"],"properties":{"coordinator":{"$ref":"ReplyStyleChoice"},"session":{"$ref":"ReplyStyleChoice"}}}',
  ReplyStyleMode: '{"type":["string"],"enum":["plain","off","custom"]}',
  ReplyStyleRoles:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"coordinator":{"$ref":"ReplyStyleChoice"},"session":{"$ref":"ReplyStyleChoice"}}}',
  ReplyStyles:
    '{"type":["object"],"additionalProperties":false,"required":["nessa","effective"],"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"nessa":{"$ref":"ReplyStyleRoles"},"project":{"$ref":"ReplyStyleRoles"},"effective":{"$ref":"ReplyStyleEffective"}}}',
  ReviewsReadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0},"totalBytes":{"type":["integer"],"minimum":0,"maximum":268435456},"data":{"type":["string"],"maxLength":43692}},"required":["offset","totalBytes","data"]}',
  RuleChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{"projectId":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"ruleId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["projectId","revision"]}',
  ScorecardChanges:
    '{"type":["object"],"additionalProperties":false,"properties":{"additions":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deletions":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["additions","deletions"]}',
  ScorecardListMoreRunsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":200,"items":{"$ref":"ScorecardToolRun"}},"next":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"left":{"type":["integer"],"minimum":1,"maximum":4294967295}},"required":["items"]}',
  ScorecardListMoreSteersResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":200,"items":{"$ref":"ScorecardSteer"}},"next":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"left":{"type":["integer"],"minimum":1,"maximum":4294967295}},"required":["items"]}',
  ScorecardListMoreToolsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":200,"items":{"$ref":"ScorecardToolGroup"}},"next":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":2560},"left":{"type":["integer"],"minimum":1,"maximum":4294967295}},"required":["items"]}',
  ScorecardListRulesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":128,"items":{"$ref":"ScorecardRule"}}},"required":["items"]}',
  ScorecardListRunsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":200,"items":{"$ref":"ScorecardToolRun"}},"next":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"left":{"type":["integer"],"minimum":1,"maximum":4294967295}},"required":["items"]}',
  ScorecardListSteersResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":200,"items":{"$ref":"ScorecardSteer"}},"next":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"left":{"type":["integer"],"minimum":1,"maximum":4294967295}},"required":["items"]}',
  ScorecardListToolsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":6,"items":{"$ref":"ScorecardToolSection"}}},"required":["items"]}',
  ScorecardLongestWait:
    '{"type":["object"],"additionalProperties":false,"properties":{"ms":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"on":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":2048}},"required":["ms","on"]}',
  ScorecardOverview:
    '{"type":["object"],"additionalProperties":false,"properties":{"standing":{"$ref":"ScorecardStanding"},"tests":{"$ref":"ScorecardTestsStand"},"changes":{"$ref":"ScorecardChanges"},"rules":{"$ref":"ScorecardRulesSummary"},"steers":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"toolCalls":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"costMicros":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"time":{"$ref":"ScorecardTimeSpent"}},"required":["standing"]}',
  ScorecardRule:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"rev":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"text":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":4096},"state":{"$ref":"ScorecardRuleState"},"uses":{"type":["array"],"maxItems":200,"items":{"$ref":"ScorecardRuleUse"}}},"required":["id","rev","text","state","uses"]}',
  ScorecardRuleState:
    '{"type":["string"],"enum":["corrected","followed","not_used","told"]}',
  ScorecardRuleUse:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"turn":{"type":["integer"],"minimum":1,"maximum":4294967295},"note":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":4096},"spot":{"$ref":"ScorecardSpot"}},"required":["id","turn","note","spot"]}',
  ScorecardRulesSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"corrected":{"type":["integer"],"minimum":0,"maximum":4294967295}},"required":["corrected"]}',
  ScorecardSendSteersResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["sessionId"]}',
  ScorecardSpot:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolCallId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["turnId"]}',
  ScorecardStanding:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"ScorecardStandingState"},"isPushed":{"type":["boolean"]},"stillFailing":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":2048},"tool":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":2048},"question":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":4096},"failedTimes":{"type":["integer"],"minimum":3,"maximum":4294967295}},"required":["state"]}',
  ScorecardStandingState:
    '{"type":["string"],"enum":["working","stopped","ready","needs_ok","needs_answer","stuck"]}',
  ScorecardSteer:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"kind":{"$ref":"ScorecardSteerKind"},"origin":{"$ref":"ScorecardSteerOrigin"},"words":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":8192},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sentAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sessionTitle":{"type":["string"],"minLength":0,"maxLength":512,"x-utf8MaxBytes":1024},"before":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":4096},"target":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":2048},"after":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":4096}},"required":["id","kind","origin","atMs","sessionTitle","before"]}',
  ScorecardSteerKind:
    '{"type":["string"],"enum":["steered","stopped","refused","other_answer","changed_plan","undone"]}',
  ScorecardSteerOrigin:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"ScorecardSteerOriginKind"},"detail":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":1024}},"required":["kind"]}',
  ScorecardSteerOriginKind:
    '{"type":["string"],"enum":["person","grant","agent","workflow","event","decision_helper","auto_pick","app","plugin","nudge","internal"]}',
  ScorecardTestsStand:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"ScorecardTestsState"},"command":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":2048}},"required":["state"]}',
  ScorecardTestsState: '{"type":["string"],"enum":["passed","failing","not_run"]}',
  ScorecardTimeSpent:
    '{"type":["object"],"additionalProperties":false,"properties":{"totalMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"waitedOnYouMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"longestWait":{"$ref":"ScorecardLongestWait"}},"required":["totalMs","waitedOnYouMs"]}',
  ScorecardToolFailure:
    '{"type":["string"],"enum":["exit_code","timed_out","refused_by_rule","connection","agent_error"]}',
  ScorecardToolGroup:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":2560},"kind":{"$ref":"ScorecardToolGroupKind"},"target":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":2048},"runs":{"type":["integer"],"minimum":1,"maximum":4294967295},"failures":{"type":["integer"],"minimum":0,"maximum":4294967295},"isFailing":{"type":["boolean"]},"latest":{"$ref":"ScorecardToolRun"}},"required":["key","kind","target","runs","failures","isFailing","latest"]}',
  ScorecardToolGroupKind:
    '{"type":["string"],"enum":["command","edit","read","search","other"]}',
  ScorecardToolGroupPart:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":200,"items":{"$ref":"ScorecardToolGroup"}},"next":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":2560},"left":{"type":["integer"],"minimum":1,"maximum":4294967295}},"required":["items"]}',
  ScorecardToolNotRunBy: '{"type":["string"],"enum":["you","stop"]}',
  ScorecardToolRun:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"turn":{"type":["integer"],"minimum":1,"maximum":4294967295},"turnText":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":4096},"spot":{"$ref":"ScorecardSpot"},"end":{"$ref":"ScorecardToolRunEnd"}},"required":["id","turn","turnText","spot","end"]}',
  ScorecardToolRunEnd:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"ScorecardToolRunState"},"ms":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"why":{"$ref":"ScorecardToolFailure"},"by":{"$ref":"ScorecardToolNotRunBy"}},"required":["state"]}',
  ScorecardToolRunState:
    '{"type":["string"],"enum":["waiting","running","completed","failed","not_run"]}',
  ScorecardToolSection:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"$ref":"ScorecardToolSectionId"},"count":{"type":["integer"],"minimum":0,"maximum":4294967295},"groups":{"$ref":"ScorecardToolGroupPart"}},"required":["id","count","groups"]}',
  ScorecardToolSectionId:
    '{"type":["string"],"enum":["failing","failed","command","edit","look","other"]}',
  Sequence:
    '{"type":["object"],"additionalProperties":false,"properties":{"actors":{"type":["array"],"items":{"$ref":"SequenceActor"},"maxItems":8,"minItems":1},"steps":{"type":["array"],"items":{"$ref":"SequenceStep"},"maxItems":14,"minItems":1}},"required":["actors","steps"]}',
  SequenceActor:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[A-Za-z][A-Za-z0-9_]*$"},"label":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"mark":{"type":["string"],"enum":["new","removed"]}},"required":["id","label"]}',
  SequenceStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"from":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"to":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"label":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":120},"reply":{"type":["boolean"]}},"required":["from","to","label"]}',
  SessionAgentFeatures:
    '{"type":["object"],"additionalProperties":false,"properties":{"permissionDenial":{"$ref":"PermissionDenialSupport"},"nativeHookSuppression":{"$ref":"NativeHookSuppressionSupport"},"nativeHooks":{"$ref":"NativeHooksChoice"},"compactionReporting":{"$ref":"CompactionReportingSupport"},"modelSwitchReporting":{"$ref":"ModelSwitchReportingSupport"},"permissionDeferral":{"$ref":"PermissionDeferralSupport"},"elicitationForwarding":{"$ref":"ElicitationForwardingSupport"},"preToolPolicy":{"$ref":"PreToolPolicySupport"},"policyEndTurn":{"$ref":"PolicyEndTurnSupport"},"policyCloseAgentSession":{"$ref":"PolicyCloseAgentSessionSupport"},"incomingElicitation":{"$ref":"IncomingElicitationSupport"}},"required":["permissionDenial","nativeHookSuppression","nativeHooks","compactionReporting","modelSwitchReporting","permissionDeferral","elicitationForwarding","preToolPolicy","policyEndTurn","policyCloseAgentSession","incomingElicitation"]}',
  SessionAgentPlan:
    '{"type":["object"],"additionalProperties":false,"properties":{"version":{"type":["string"],"minLength":3,"maxLength":513,"x-utf8MaxBytes":513},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"steps":{"type":["array"],"items":{"$ref":"SessionPlanStep"},"minItems":1,"maxItems":64},"running":{"type":["boolean"]}},"required":["version","turnId","steps","running"]}',
  SessionAgentSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["sessionId","turnId"]}',
  SessionAgentView:
    '{"type":["object"],"additionalProperties":false,"properties":{"viewId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"version":{"type":["string"],"minLength":3,"maxLength":21,"pattern":"^[1-9][0-9]{0,9}\\\\.(0|[1-9][0-9]{0,9})$"},"state":{"type":["string"],"enum":["open","answered","ended"]},"pressed":{"type":["string"],"minLength":1,"maxLength":32,"pattern":"^[a-z0-9_-]{1,32}$"},"words":{"type":["string"],"minLength":1,"maxLength":4000,"x-utf8MaxBytes":16000},"kind":{"type":["string"],"enum":["message","timer","key","page","checks","figure","weather","flight"]},"message":{"$ref":"SessionMessageDraft"},"timer":{"$ref":"SessionTimerFacts"},"clock":{"$ref":"SessionViewClock"},"key":{"$ref":"SessionKeyAsk"},"page":{"$ref":"SessionPageAsk"},"checks":{"$ref":"SessionPullAsk"},"figure":{"$ref":"SessionFigureFacts"},"weather":{"$ref":"SessionWeather"},"flight":{"$ref":"SessionFlight"},"actions":{"type":["array"],"items":{"$ref":"SessionViewAction"},"maxItems":3},"fallback":{"type":["string"],"minLength":1,"maxLength":400,"x-utf8MaxBytes":1600}},"required":["viewId","version","state","kind","fallback"]}',
  SessionAirport:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"minLength":3,"maxLength":3,"pattern":"^[A-Z]{3}$"},"city":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":160}},"required":["code","city"]}',
  SessionAnswerOption:
    '{"type":["object"],"additionalProperties":false,"properties":{"value":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"label":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"description":{"type":["string","null"],"maxLength":1024,"x-utf8MaxBytes":1024}},"required":["value","label"]}',
  SessionAnsweredAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"message":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionAsked"}},"choices":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionQuestionChoice"}}},"required":["message","questions","choices"]}',
  SessionArtifactReference:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"quote":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"commentId":{"$ref":"ArtifactCommentId"}},"required":["artifactId","version"]}',
  SessionAsked:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"prompt":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"header":{"type":["string","null"],"maxLength":1024,"x-utf8MaxBytes":1024},"multiSelect":{"type":["boolean"]},"freeText":{"type":["boolean"]},"required":{"type":["boolean"]},"options":{"type":["array"],"maxItems":32,"items":{"$ref":"SessionAnswerOption"}}},"required":["key","prompt","multiSelect","freeText","required","options"]}',
  SessionAttachmentEvidenceFailure:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"const":"audit"},"message":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048}},"required":["code","message"]}',
  SessionBrowserAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"tool":{"$ref":"SessionBrowserTool"},"site":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"sites":{"type":["array"],"maxItems":64,"items":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253}},"tab":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"document":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"request":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"url":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"steps":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionBrowserStep"}},"tabs":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionBrowserTab"}},"tabsOmitted":{"type":["integer"],"minimum":1,"maximum":4294967295}},"required":["tool"]}',
  SessionBrowserStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"SessionBrowserStepKind"},"element":{"type":["integer"],"minimum":1,"maximum":4294967295},"text":{"type":["string"],"maxLength":480,"x-utf8MaxBytes":480},"omitted":{"type":["integer"],"minimum":1,"maximum":4294967295},"key":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"deltaY":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647}},"required":["kind"]}',
  SessionBrowserStepKind:
    '{"type":["string"],"enum":["click","type","press","scroll","select","waitForLoad"]}',
  SessionBrowserTab:
    '{"type":["object"],"additionalProperties":false,"properties":{"title":{"type":["string"],"maxLength":480,"x-utf8MaxBytes":480},"site":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253}},"required":["title","site"]}',
  SessionBrowserTool:
    '{"type":["string"],"enum":["browser_tabs","browser_read","browser_screenshot","browser_navigate","browser_act"]}',
  SessionBudgetExhausted:
    '{"type":["object"],"additionalProperties":false,"required":["scope","period","periodEndMs"],"properties":{"scope":{"type":["string"],"enum":["organization","team","person"]},"period":{"$ref":"BudgetPeriod"},"periodEndMs":{"type":["integer"],"minimum":1704067200000,"maximum":4102444800000}}}',
  SessionCapabilities:
    '{"type":["object"],"additionalProperties":false,"properties":{"queue":{"type":["boolean"]},"steer":{"type":["boolean"]},"resume":{"type":["boolean"]},"permissions":{"type":["boolean"]},"imageInput":{"type":["boolean"]},"agentFeatures":{"$ref":"SessionAgentFeatures"}},"required":["queue","steer","resume","permissions","imageInput","agentFeatures"]}',
  SessionCarriedTurn:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"$ref":"SessionAgentSource"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"said":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"reply":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192}},"required":[]}',
  SessionChild:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string"],"maxLength":2048},"agent":{"type":["string"],"maxLength":256},"model":{"type":["string"],"maxLength":1024},"open":{"type":["boolean"]}},"required":["sessionId","model","open"]}',
  SessionCommandOutcome:
    '{"type":["string"],"enum":["dispatched","withdrawn","cancelled","already_final","no_effect","refused_after_save","unavailable_after_save"]}',
  SessionCommandReceipt:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"stage":{"$ref":"SessionCommandStage"},"outcome":{"$ref":"SessionCommandOutcome"}},"required":["requestId","stage"]}',
  SessionCommandStage:
    '{"type":["string"],"enum":["accepted","attempted","ready","settled"]}',
  SessionCompanion:
    '{"type":["object"],"additionalProperties":false,"properties":{"pluginId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"view":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"at":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"title":{"type":["string"],"minLength":1,"maxLength":80,"x-utf8MaxBytes":320},"status":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"lends":{"$ref":"CompanionLends"},"lastUse":{"$ref":"SessionCompanionUse"}},"required":["view","title","lends"]}',
  SessionCompanionUse:
    '{"type":["object"],"additionalProperties":false,"properties":{"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"tool":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"sent":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionCompanionUseNumber"}},"answered":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionCompanionUseNumber"}}},"required":["number","tool","sent"]}',
  SessionCompanionUseNumber:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"value":{"type":["integer"],"minimum":-9007199254740991,"maximum":9007199254740991}},"required":["name","value"]}',
  SessionCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"required":["sessionId"]}',
  SessionDisposition: '{"type":["string"],"enum":["queued","injected","settled"]}',
  SessionEarlier:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"messages":{"type":["array"],"items":{"$ref":"SessionMessage"},"maxItems":128},"tools":{"type":["array"],"items":{"$ref":"SessionTool"},"maxItems":128},"handoffs":{"type":["array"],"items":{"$ref":"SessionHandoff"},"maxItems":256},"more":{"type":["boolean"]},"truncated":{"type":["boolean"]}},"required":["sessionId","messages","tools","handoffs","more","truncated"]}',
  SessionEvent:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":4096},"kind":{"$ref":"SessionEventKind"},"turnId":{"type":["string"],"minLength":1,"maxLength":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256},"name":{"type":["string"],"minLength":1,"maxLength":1024},"status":{"type":["string"],"minLength":1,"maxLength":256},"outcome":{"type":["string"],"minLength":1,"maxLength":256,"enum":["completed","output_limit","request_limit","refused","cancelled","failed"]}},"required":["id","kind"],"allOf":[{"if":{"properties":{"kind":{"const":"turn.accepted"}}},"then":{"required":["turnId","status"],"properties":{"status":{"const":"accepted"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"turn.started"}}},"then":{"required":["turnId","status"],"properties":{"status":{"const":"running"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"turn.ended"}}},"then":{"required":["turnId","status","outcome"],"properties":{"status":{"const":"settled"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]}]}}},{"if":{"properties":{"kind":{"const":"tool.updated"}}},"then":{"required":["turnId","toolId"],"properties":{"status":{"enum":["pending","running","completed","failed"]}},"not":{"anyOf":[{"required":["outcome"]}]}}},{"if":{"properties":{"kind":{"const":"state.changed"}}},"then":{"oneOf":[{"required":["status"],"properties":{"status":{"const":"opened"}},"not":{"anyOf":[{"required":["turnId"]},{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}},{"required":["turnId","status","outcome"],"properties":{"status":{"const":"settlement_updated"}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]}]}},{"required":["turnId","status"],"properties":{"status":{"enum":["queued","injected","settled","cancelled","not_resumed","waiting_permission","permission_cancelled","permission_declined","permission_deadline_answered","waiting_question","question_closed","stop_requested"]}},"not":{"anyOf":[{"required":["toolId"]},{"required":["name"]},{"required":["outcome"]}]}}]}}]}',
  SessionEventKind:
    '{"type":["string"],"enum":["turn.accepted","turn.started","turn.ended","tool.updated","state.changed"]}',
  SessionFigureFacts:
    '{"type":["object"],"additionalProperties":false,"properties":{"value":{"type":["string"],"minLength":1,"maxLength":24,"x-utf8MaxBytes":96},"label":{"type":["string"],"minLength":1,"maxLength":60,"x-utf8MaxBytes":240},"period":{"type":["string"],"minLength":1,"maxLength":60,"x-utf8MaxBytes":240},"source":{"type":["string"],"minLength":1,"maxLength":60,"x-utf8MaxBytes":240}},"required":["value","label"]}',
  SessionFlight:
    '{"type":["object"],"additionalProperties":false,"properties":{"who":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":160},"number":{"type":["string"],"minLength":1,"maxLength":12,"x-utf8MaxBytes":48},"from":{"$ref":"SessionAirport"},"to":{"$ref":"SessionAirport"},"departs":{"type":["string"],"minLength":25,"maxLength":25,"pattern":"^20[0-9]{2}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}[+-][0-9]{2}:[0-9]{2}$"},"lands":{"type":["string"],"minLength":25,"maxLength":25,"pattern":"^20[0-9]{2}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}[+-][0-9]{2}:[0-9]{2}$"},"gate":{"type":["string"],"minLength":1,"maxLength":12,"x-utf8MaxBytes":48},"status":{"type":["string"],"enum":["on_time","delayed","landed","cancelled"]}},"required":["number","from","to","departs","lands","status"]}',
  SessionHandoff:
    '{"type":["object"],"additionalProperties":false,"properties":{"handoffId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"kind":{"type":["string"],"enum":["switch","restart","fork"]},"atMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"afterTurnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"from":{"$ref":"SessionHandoffAgent"},"to":{"$ref":"SessionHandoffAgent"},"turns":{"type":["array"],"items":{"$ref":"SessionCarriedTurn"},"maxItems":256},"omittedTurns":{"type":["integer"],"minimum":0,"maximum":4294967295}},"required":["handoffId","kind","atMs"]}',
  SessionHandoffAgent:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["model"]}',
  SessionIdentity:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string"],"maxLength":2048},"rootSessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"parentSessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"delegatedBy":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"agent":{"type":["string"],"maxLength":256},"model":{"type":["string"],"maxLength":1024},"approvalMode":{"type":["string"],"maxLength":64},"activeTurnId":{"type":["string"],"maxLength":1024},"subagents":{"type":["array"],"items":{"$ref":"SessionChild"},"maxItems":50},"truncated":{"type":["boolean"]},"ownershipKnown":{"type":["boolean"]},"guidance":{"type":["string"],"maxLength":2048}},"required":["sessionId","rootSessionId","model","approvalMode","subagents","truncated","ownershipKnown","guidance"]}',
  SessionKeyAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"service":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"why":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480}},"required":["name","service","why"]}',
  SessionLease:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["live","ending","ended","interrupted","refused","unreadable"]},"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"environment":{"type":["string"],"enum":["here","ssh","peer","boat","org_sandbox"]},"host":{"type":["string"],"minLength":1,"maxLength":253,"x-utf8MaxBytes":253},"sandbox":{"type":["string"],"enum":["harness_default","none"]},"cause":{"type":["string"],"enum":["stopped","closed","revoked","expired","lost","idle"]},"cleanup":{"type":["string"],"enum":["confirmed","forced","not_held"]},"refusal":{"type":["string"],"enum":["sandbox_unavailable","environment_unreachable","environment_version_mismatch","environment_busy","agent_unavailable","environment_platform_unsupported","environment_install_failed"]},"droppedEvents":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"commands":{"type":["integer"],"minimum":1,"maximum":4}},"required":["state","droppedEvents"]}',
  SessionLifecycle:
    '{"type":["object"],"additionalProperties":false,"properties":{"phase":{"$ref":"SessionLifecyclePhase"},"failure":{"$ref":"SessionStartupFailure"},"evidenceFailure":{"$ref":"SessionAttachmentEvidenceFailure"}},"required":["phase"],"allOf":[{"if":{"properties":{"phase":{"const":"failed"}},"required":["phase"]},"then":{"required":["failure"]},"else":{"not":{"required":["failure"]}}}]}',
  SessionLifecyclePhase:
    '{"type":["string"],"enum":["absent","starting","attached","failed"]}',
  SessionLive:
    '{"type":["object"],"additionalProperties":false,"required":["sessionId","running"],"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"running":{"type":["boolean"]},"runningSinceMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"plan":{"$ref":"SessionPlanProgress"},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionQuestionEntry"}},"rings":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionRing"}}}}',
  SessionMcpTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"resourceUri":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"argumentsJson":{"type":["string"],"maxLength":32768,"x-utf8MaxBytes":32768}},"required":["server","tool"]}',
  SessionMessage:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"turn":{"type":["integer"],"minimum":0,"maximum":4294967295},"userText":{"type":["string"],"minLength":0,"maxLength":65536,"x-utf8MaxBytes":65536},"retried":{"type":["boolean"]},"resumedFrom":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"resumeAttempt":{"type":["integer"],"minimum":1,"maximum":255},"retryOwed":{"type":["boolean"]},"notSent":{"type":["boolean"]},"retryAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"artifact":{"$ref":"SessionArtifactReference"},"press":{"$ref":"SessionViewPress"},"personWords":{"type":["array"],"items":{"$ref":"SessionPersonWords"},"minItems":1,"maxItems":4},"mcpApp":{"$ref":"SessionMessageMcpApp"},"agent":{"$ref":"SessionAgentSource"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"status":{"$ref":"SessionMessageStatus"},"error":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"authenticationRequired":{"type":["boolean"]},"requiredWorkFailed":{"type":["boolean"]},"usageLimit":{"$ref":"SessionUsageLimit"},"budgetExhausted":{"$ref":"SessionBudgetExhausted"},"turnFacts":{"$ref":"SessionTurnFacts"},"steeringTarget":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"parts":{"type":["array"],"maxItems":4096,"items":{"$ref":"SessionPart"}},"steeringOffset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"startsAt":{"$ref":"SessionPartPosition"},"plan":{"$ref":"SessionAgentPlan"},"views":{"type":["array"],"items":{"$ref":"SessionAgentView"},"minItems":1,"maxItems":4},"submittedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"permissionDenials":{"type":["integer"],"minimum":1,"maximum":4294967295},"humanPermissionWaitMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"usage":{"$ref":"SessionPromptUsage"}},"required":["turnId","turn","userText","attachments","files","status","parts"]}',
  SessionMessageDelivery: '{"type":["string"],"enum":["record_only","next_turn"]}',
  SessionMessageDraft:
    '{"type":["object"],"additionalProperties":false,"properties":{"to":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"address":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"subject":{"type":["string"],"minLength":1,"maxLength":120,"x-utf8MaxBytes":480},"text":{"type":["string"],"minLength":1,"maxLength":4000,"x-utf8MaxBytes":16000}},"required":["to","text"]}',
  SessionMessageMcpApp:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["turnId","toolId","server","tool"]}',
  SessionMessageReceipt:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deliveryState":{"$ref":"SessionMessageState"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"SessionMessageRetiredReason"}},"required":["requestId","messageId","acceptedAtMs","deliveryState"]}',
  SessionMessageRetiredReason:
    '{"type":["string"],"enum":["expired","permission_lost","withdrawn"]}',
  SessionMessageState:
    '{"type":["string"],"enum":["recorded","pending","assigned","retired"]}',
  SessionMessageStatus:
    '{"type":["string"],"enum":["queued","running","completed","cancelled","failed","injected","unresolved"]}',
  SessionNote:
    '{"type":["object"],"additionalProperties":false,"properties":{"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"text":{"type":["string"],"minLength":1,"maxLength":8192,"x-utf8MaxBytes":8192},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"delivery":{"$ref":"SessionMessageDelivery"},"deliveryState":{"$ref":"SessionMessageState"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"SessionMessageRetiredReason"},"afterTurnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"author":{"$ref":"SessionNoteAuthor"}},"required":["messageId","text","acceptedAtMs","delivery","deliveryState","author"]}',
  SessionNoteAuthor:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"SessionNoteAuthorKind"},"surface":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"person":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"personName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":256},"you":{"type":["boolean"]},"agent":{"$ref":"SessionAgentSource"}},"required":["kind","surface"]}',
  SessionNoteAuthorKind: '{"type":["string"],"enum":["owner","grant","agent"]}',
  SessionNoticeKind: '{"type":["string"],"enum":["review","hook","deadline","question"]}',
  SessionObserveCursor:
    '{"type":["object"],"additionalProperties":false,"properties":{"incarnation":{"type":["string"],"minLength":1,"x-utf8MaxBytes":128},"boundary":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"creation":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"},"id":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"owner":{"$ref":"WorkOwner"}},"required":["incarnation","boundary","creation","id"]}',
  SessionPageAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"title":{"type":["string"],"minLength":1,"maxLength":60,"x-utf8MaxBytes":240},"height":{"type":["string"],"enum":["short","medium","tall"]},"file":{"$ref":"SessionPageFile"}},"required":["artifactId","title","height"]}',
  SessionPageFile:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1},"version":{"$ref":"ArtifactVersion"},"digest":{"type":["string"],"pattern":"^sha256:[0-9a-f]{64}$","minLength":71,"maxLength":71},"size":{"type":["integer"],"minimum":1,"maximum":262144}},"required":["name","version","digest","size"]}',
  SessionPart:
    '{"type":["object"],"additionalProperties":false,"properties":{"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"kind":{"type":["string"],"enum":["text","thought","tool","local_notice"]},"text":{"type":["string"],"maxLength":65536,"x-utf8MaxBytes":65536},"toolId":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"noticeId":{"type":["string"],"maxLength":20,"x-utf8MaxBytes":20,"pattern":"^[1-9][0-9]{0,19}$|^$"},"noticeKind":{"$ref":"SessionNoticeKind"},"skipped":{"$ref":"SessionSkippedAsk"},"answered":{"$ref":"SessionAnsweredAsk"},"messageId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["offset","kind","text","toolId","noticeId"]}',
  SessionPartPosition:
    '{"type":["object"],"additionalProperties":false,"properties":{"part":{"type":["integer"],"minimum":0,"maximum":4294967295},"byte":{"type":["integer"],"minimum":0,"maximum":4294967295}},"required":["part","byte"]}',
  SessionPending:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"text":{"type":["string"],"minLength":0,"maxLength":49152,"x-utf8MaxBytes":49152},"attachments":{"type":["array"],"maxItems":10,"items":{"$ref":"ImageAttachment"}},"uploads":{"type":["array"],"maxItems":10,"items":{"$ref":"UploadedFileAttachment"}},"files":{"type":["array"],"maxItems":10,"items":{"$ref":"LinkedFile"}},"mcpApp":{"$ref":"SessionMessageMcpApp"},"agent":{"$ref":"SessionAgentSource"},"plugin":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64,"pattern":"^[a-z0-9][a-z0-9_-]*$"},"mode":{"$ref":"SessionPendingMode"}},"required":["turnId","text","attachments","files","mode"]}',
  SessionPendingMode: '{"type":["string"],"enum":["queued","steering"]}',
  SessionPermission:
    '{"type":["object"],"additionalProperties":false,"properties":{"reviewId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"permissionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":2048},"options":{"type":["array"],"items":{"$ref":"SessionPermissionOption"},"maxItems":64,"minItems":1},"toolName":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"origin":{"$ref":"SessionPermissionOrigin"},"ask":{"$ref":"SessionPermissionAsk"},"argumentsJson":{"type":["string"],"maxLength":33554432,"x-utf8MaxBytes":33554432},"deadline":{"$ref":"SessionPermissionDeadline"},"browser":{"$ref":"SessionBrowserAsk"},"publish":{"$ref":"SessionPublishAsk"},"push":{"$ref":"SessionPush"}},"required":["reviewId","turnId","permissionId","toolId","title","options","toolName","argumentsJson","origin","ask"]}',
  SessionPermissionAsk: '{"type":["string"],"enum":["tool","message"]}',
  SessionPermissionDeadline:
    '{"type":["object"],"additionalProperties":false,"properties":{"waitMs":{"type":["integer"],"minimum":1,"maximum":86400000},"dueAtMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"effect":{"$ref":"SessionPermissionOptionEffect"},"reason":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512,"pattern":"^[^\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]*[^\\\\s\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f][^\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]*$"},"stopsTurn":{"type":["boolean"]}},"required":["waitMs","dueAtMs","effect","reason","stopsTurn"],"allOf":[{"if":{"properties":{"effect":{"const":"allow"}},"required":["effect"]},"then":{"properties":{"stopsTurn":{"const":false}}}}]}',
  SessionPermissionOption:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"label":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"effect":{"$ref":"SessionPermissionOptionEffect"},"remembers":{"type":["boolean"]}},"required":["id","label","effect","remembers"]}',
  SessionPermissionOptionEffect: '{"type":["string"],"enum":["allow","deny"]}',
  SessionPermissionOrigin:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"SessionPermissionOriginKind"},"server":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"tool":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128}},"required":["kind"]}',
  SessionPermissionOriginKind: '{"type":["string"],"enum":["harness","mcpApp"]}',
  SessionPersonWords:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256},"text":{"type":["string"],"maxLength":49152}},"required":["turnId","text"]}',
  SessionPlanStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800},"status":{"type":["string"],"enum":["pending","in_progress","done","failed","skipped"]},"note":{"type":["string"],"minLength":1,"maxLength":200,"x-utf8MaxBytes":800}},"required":["text","status"]}',
  SessionPromptUsage:
    '{"type":["object"],"additionalProperties":false,"properties":{"inputTokens":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"outputTokens":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reasoningTokens":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheReadTokens":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"contextUsedTokens":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"contextSizeTokens":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"costAmount":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"costCurrency":{"type":["string"],"minLength":1,"maxLength":16,"x-utf8MaxBytes":16}},"required":[]}',
  SessionPublishAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"artifactId":{"$ref":"ArtifactId"},"version":{"$ref":"ArtifactVersion"},"title":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255},"kind":{"$ref":"PageKind"},"access":{"$ref":"PageAccess"},"name":{"type":["string"],"minLength":1,"maxLength":30,"pattern":"^[a-z0-9]+(-[a-z0-9]+)*$"},"together":{"type":["boolean"]},"pageId":{"$ref":"CloudPageId"},"url":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024,"pattern":"^https?://[^\\\\s\\"\\\\\\\\<>\\\\u0000-\\\\u001f\\\\u007f]+$"},"takenDown":{"type":["boolean"]},"note":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["artifactId","version","title","kind","access","together","takenDown"]}',
  SessionPullAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"repository":{"type":["string"],"minLength":3,"maxLength":140,"pattern":"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}$"},"number":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["repository","number"]}',
  SessionPush:
    '{"type":["object"],"additionalProperties":false,"properties":{"remote":{"type":["string"],"minLength":1},"branch":{"type":["string"],"minLength":1},"commits":{"type":["array"],"maxItems":20,"items":{"$ref":"SessionPushedCommit"}},"more":{"type":["integer"],"minimum":0},"forced":{"type":["boolean"]}},"required":["remote","branch","commits","more","forced"]}',
  SessionPushedCommit:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"pattern":"^([0-9a-f]{40}|[0-9a-f]{64})$"},"title":{"type":["string"],"maxLength":200}},"required":["id","title"]}',
  SessionQuestion:
    '{"type":["object"],"additionalProperties":false,"properties":{"questionSetId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"questionId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"message":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024},"questions":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionAsked"}}},"required":["questionSetId","turnId","questionId","message","questions"]}',
  SessionQuestionChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"key":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"values":{"type":["array"],"maxItems":32,"items":{"type":["string"],"minLength":1,"maxLength":1024,"x-utf8MaxBytes":1024}},"ownWords":{"type":["string","null"],"maxLength":1024,"x-utf8MaxBytes":1024}},"required":["key","values"]}',
  SessionReceipt:
    '{"type":["object"],"additionalProperties":false,"properties":{"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"disposition":{"$ref":"SessionDisposition"}},"required":["turnId","disposition"]}',
  SessionReorderOutcome:
    '{"type":["string"],"enum":["applied","unchanged","queue_changed","priority_conflict"]}',
  SessionReviewEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"reviewId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"origin":{"type":["string"],"enum":["harness","mcpApp"]},"toolName":{"type":["string"],"maxLength":64,"x-utf8MaxBytes":64}},"required":["reviewId","origin","toolName"]}',
  SessionRing:
    '{"type":["object"],"additionalProperties":false,"properties":{"viewId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"label":{"type":["string"],"minLength":1,"maxLength":60,"x-utf8MaxBytes":240},"dueAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["viewId","label","dueAtMs"]}',
  SessionRow:
    '{"type":["object"],"additionalProperties":false,"required":["sessionId","title","preview","createdAtMs","updatedAtMs","archived"],"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"preview":{"type":["string","null"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"createdAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"updatedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"archived":{"type":["boolean"]},"projectId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"ask":{"$ref":"OwnerAsk"}}}',
  SessionRuntime:
    '{"type":["object"],"additionalProperties":false,"properties":{"model":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"provider":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"workspace":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"modelName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"contextWindowTokens":{"type":["integer"],"minimum":1,"maximum":4294967295},"reasoning":{"type":["boolean"]}},"required":["model","provider","workspace","agent","modelName","contextWindowTokens","reasoning"]}',
  SessionSandbox:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["asleep","waking","awake","sleeping","unavailable"]},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sinceMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"wakeBudgetMs":{"type":["integer"],"minimum":1,"maximum":600000}},"required":["state","generation","sinceMs"]}',
  SessionSelectionErrorDetails:
    '{"type":["object"],"additionalProperties":false,"properties":{"selectionOutcome":{"$ref":"SessionSelectionOutcome"}},"required":["selectionOutcome"]}',
  SessionSelectionOutcome: '{"type":["string"],"enum":["notApplied"]}',
  SessionSetup:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["running","ready","failed"]},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"steps":{"type":["array"],"minItems":1,"maxItems":8,"items":{"$ref":"SessionSetupStep"}}},"required":["state","steps"]}',
  SessionSetupStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"step":{"type":["string"],"enum":["creating","waking","installing","connecting","starting"]},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["step","startedAtMs"]}',
  SessionSkippedAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["toolId","toolName"]}',
  SessionStartupFailure:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"$ref":"SessionStartupFailureCode"},"message":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"exit":{"$ref":"SessionAgentExit"}},"required":["code","message"]}',
  SessionStartupFailureCode:
    '{"type":["string"],"enum":["audit","provider","storage","cleanup","agent_unavailable","context_not_restored","agent_exited"]}',
  SessionTimerClock:
    '{"type":["object"],"additionalProperties":false,"properties":{"viewId":{"type":["string"],"pattern":"^[0-9a-f]{32}$","minLength":32,"maxLength":32},"clock":{"$ref":"SessionViewClock"}},"required":["viewId","clock"]}',
  SessionTimerFacts:
    '{"type":["object"],"additionalProperties":false,"properties":{"label":{"type":["string"],"minLength":1,"maxLength":60,"x-utf8MaxBytes":240},"seconds":{"type":["integer"],"minimum":1,"maximum":86400}},"required":["label","seconds"]}',
  SessionTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"backgroundTaskId":{"type":["string"],"minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9_-]+$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":2048},"kind":{"type":["string"],"enum":["","read","edit","search","fetch","execute","think","delete","move","switch_mode","other"]},"status":{"type":["string"],"minLength":0,"maxLength":64,"x-utf8MaxBytes":64},"details":{"type":["string"],"maxLength":16384,"x-utf8MaxBytes":16384},"input":{"type":["string"],"maxLength":32768,"x-utf8MaxBytes":32768},"mcp":{"$ref":"SessionMcpTool"},"structuredContent":{"type":["string"],"maxLength":16384,"x-utf8MaxBytes":16384},"nativeHooks":{"$ref":"NativeHooksChoice"},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"changes":{"type":["array"],"maxItems":16,"items":{"$ref":"SessionToolChange"}},"changesCut":{"type":["boolean"]},"steps":{"type":["array"],"maxItems":32,"items":{"$ref":"SessionToolStep"}},"stepsCut":{"type":["boolean"]}},"required":["turnId","toolId","title","kind","status","details","input"]}',
  SessionToolChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"before":{"type":["string"],"maxLength":7000,"x-utf8MaxBytes":7000},"after":{"type":["string"],"maxLength":7000,"x-utf8MaxBytes":7000},"cut":{"type":["boolean"]}},"required":["path","after","cut"]}',
  SessionToolStep:
    '{"type":["object"],"additionalProperties":false,"properties":{"toolId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"title":{"type":["string"],"minLength":0,"maxLength":2048,"x-utf8MaxBytes":2048},"kind":{"type":["string"],"enum":["","read","edit","search","fetch","execute","think","delete","move","switch_mode","other"]},"status":{"type":["string"],"minLength":0,"maxLength":64,"x-utf8MaxBytes":64},"startedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"endedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["toolId","title","kind","status"]}',
  SessionTurnFacts:
    '{"type":["object"],"additionalProperties":false,"properties":{"initiatorId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"owningGroupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"payerKind":{"type":["string"],"enum":["team","organization"]},"payerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"payerFallback":{"type":["boolean"]},"profileId":{"type":["string"],"pattern":"^pf_[a-z2-7]{10}$","minLength":13,"maxLength":13},"profileRevision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["initiatorId","owningGroupId","payerKind","payerId","payerFallback","profileId","profileRevision"]}',
  SessionUnreadable:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]*)$"},"afterTurnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}},"required":["id"]}',
  SessionUsageLimit:
    '{"type":["object"],"additionalProperties":false,"properties":{"provider":{"type":["string"],"enum":["claude","codex","antigravity"]},"recovery":{"type":["string"],"enum":["timed_reset","user_action","unknown"]},"resetsAtMs":{"type":["integer"],"minimum":1704067200000,"maximum":4102444800000},"autoResuming":{"type":["boolean"]},"planName":{"type":["string"],"minLength":1,"maxLength":80},"upgradeUrl":{"type":["string"],"maxLength":512,"x-utf8MaxBytes":512,"pattern":"^https://[A-Za-z0-9.-]+(?::[0-9]{1,5})?(?:[/?#][!-~]*)?$"}},"required":["provider","recovery"]}',
  SessionView:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"revision":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"serverNowMs":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"messages":{"type":["array"],"items":{"$ref":"SessionMessage"},"maxItems":128},"pending":{"type":["array"],"items":{"$ref":"SessionPending"},"maxItems":128},"permissions":{"type":["array"],"items":{"$ref":"SessionReviewEntry"},"maxItems":144},"tools":{"type":["array"],"items":{"$ref":"SessionTool"},"maxItems":128},"plan":{"$ref":"SessionAgentPlan"},"capabilities":{"$ref":"SessionCapabilities"},"lifecycle":{"$ref":"SessionLifecycle"},"truncated":{"type":["boolean"]},"earlier":{"type":["boolean"]},"interactionViewError":{"type":["string"],"minLength":1,"maxLength":2048,"x-utf8MaxBytes":2048},"queueComplete":{"type":["boolean"]},"transcriptState":{"type":["string"],"enum":["not_loaded","partial","complete_empty","complete","stale","unknown"]},"runtime":{"$ref":"SessionRuntime"},"setup":{"type":["array"],"maxItems":2,"items":{"$ref":"SessionSetup"}},"companions":{"type":["array"],"maxItems":9,"items":{"$ref":"SessionCompanion"}},"changedViews":{"type":["array"],"items":{"$ref":"SessionAgentView"},"minItems":1,"maxItems":8},"timerClocks":{"type":["array"],"items":{"$ref":"SessionTimerClock"},"minItems":1,"maxItems":16},"lease":{"$ref":"SessionLease"},"artifacts":{"type":["array"],"items":{"$ref":"SessionArtifact"},"maxItems":64},"artifactsTotal":{"type":["integer"],"minimum":0,"maximum":4294967295},"artifactsUnread":{"type":["boolean"]},"notes":{"type":["array"],"items":{"$ref":"SessionNote"},"maxItems":64},"handoffs":{"type":["array"],"items":{"$ref":"SessionHandoff"},"maxItems":256},"unreadable":{"type":["array"],"items":{"$ref":"SessionUnreadable"},"maxItems":32},"unreadableTruncated":{"type":["boolean"]},"title":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"questions":{"type":["array"],"maxItems":8,"items":{"$ref":"SessionQuestionEntry"}},"approvalMode":{"$ref":"ApprovalMode"},"approvalModes":{"type":["array"],"items":{"$ref":"ApprovalModeChoice"},"maxItems":3},"approvalModeChange":{"$ref":"ApprovalModeChange"},"modelChange":{"$ref":"ModelChange"},"usageLimitAutoContinue":{"type":["boolean"]},"modelChangeEffect":{"$ref":"ModelChangeEffect"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sideOf":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"sideSession":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"sideAsk":{"$ref":"OwnerAsk"},"postsOnly":{"type":["boolean"],"const":true},"sandbox":{"$ref":"SessionSandbox"},"usage":{"$ref":"SessionPromptUsage"},"permissionDenials":{"type":["integer"],"minimum":1,"maximum":4294967295}},"required":["sessionId","revision","serverNowMs","messages","pending","permissions","tools","capabilities","lifecycle","truncated","earlier","queueComplete","transcriptState","title","questions","artifacts","artifactsTotal","notes","handoffs","unreadable","unreadableTruncated","approvalMode","approvalModes","agent","model"]}',
  SessionViewAction:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":1,"maxLength":32,"pattern":"^[a-z0-9_-]{1,32}$"},"label":{"type":["string"],"minLength":1,"maxLength":24,"x-utf8MaxBytes":96},"answer":{"type":["string"],"minLength":1,"maxLength":400,"x-utf8MaxBytes":1600},"sends":{"type":["boolean"]}},"required":["id","label","answer"]}',
  SessionViewClock:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["running","paused","cancelled","finished"]},"revision":{"type":["integer"],"minimum":1,"maximum":4294967295},"lengthMs":{"type":["integer"],"minimum":1000,"maximum":9007199254740991},"endsAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"leftMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"openUntilMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","revision","lengthMs"]}',
  SessionViewFollowed:
    '{"type":["object"],"additionalProperties":false,"properties":{"cursor":{"$ref":"SessionViewCursor"},"view":{"$ref":"SessionView"}},"required":["cursor","view"]}',
  SessionViewPress:
    '{"type":["object"],"additionalProperties":false,"properties":{"viewId":{"type":["string"],"minLength":32,"maxLength":32,"pattern":"^[0-9a-f]{32}$"},"version":{"type":["string"],"minLength":3,"maxLength":21,"pattern":"^[1-9][0-9]{0,9}\\\\.(0|[1-9][0-9]{0,9})$"},"action":{"type":["string"],"minLength":1,"maxLength":32,"pattern":"^[a-z0-9_-]{1,32}$"},"words":{"type":["string"],"minLength":1,"maxLength":4000,"x-utf8MaxBytes":16000}},"required":["viewId","version","action"]}',
  SessionWeather:
    '{"type":["object"],"additionalProperties":false,"properties":{"place":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":160},"unit":{"type":["string"],"enum":["C","F"]},"hours":{"type":["array"],"items":{"$ref":"SessionWeatherHour"},"minItems":2,"maxItems":8}},"required":["place","unit","hours"]}',
  SessionWeatherHour:
    '{"type":["object"],"additionalProperties":false,"properties":{"at":{"type":["string"],"minLength":25,"maxLength":25,"pattern":"^20[0-9]{2}-[0-9]{2}-[0-9]{2}T[0-9]{2}:00:00[+-][0-9]{2}:[0-9]{2}$"},"temperature":{"type":["integer"],"minimum":-150,"maximum":150},"sky":{"type":["string"],"enum":["clear","cloudy","drizzle","rain","heavy_rain","snow"]}},"required":["at","temperature","sky"]}',
  SessionWorkOutcome:
    '{"type":["string"],"enum":["done","nothing_new","nothing_to_undo","no_worktree","other_repository","worktree_unfinished","worktree_unreadable","worktree_on_other_branch","conflict","combining","open_edits","branch_gone","branch_in_use","branch_moving","project_unfinished","being_set_up"]}',
  SessionWorkStanding:
    '{"type":["object"],"additionalProperties":false,"properties":{"into":{"type":["string"],"minLength":1,"maxLength":1024},"canAdd":{"type":["boolean"]},"canUndo":{"type":["boolean"]},"combining":{"type":["boolean"]},"unsolved":{"type":["array"],"minItems":0,"maxItems":100,"items":{"type":["string"],"minLength":1,"maxLength":4096}}},"required":["into","canAdd","canUndo","combining","unsolved"]}',
  SessionWorktreeSetup:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"SessionWorktreeSetupState"},"commands":{"type":["array"],"minItems":1,"maxItems":8,"items":{"type":["string"],"minLength":1,"maxLength":1000,"x-utf8MaxBytes":1000}},"step":{"type":["integer"],"minimum":0,"maximum":7},"cause":{"$ref":"SessionWorktreeSetupCause"},"said":{"type":["string"],"maxLength":4096}},"required":["state","commands"]}',
  SessionWorktreeSetupCause:
    '{"type":["string"],"enum":["tool_missing","lock_file_old","no_network","disk_full","took_too_long","nessa_stopped","unknown"]}',
  SessionWorktreeSetupOutcome:
    '{"type":["string"],"enum":["done","nothing_to_ask","other_commands","not_failed","turned_off"]}',
  SessionWorktreeSetupState:
    '{"type":["string"],"enum":["asks","running","done","failed"]}',
  SessionsGetActiveTurnResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"turnId":{"type":["string","null"],"minLength":1,"maxLength":256}},"required":["sessionId","turnId"]}',
  SessionsGetCatalogEntryResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"pass":{"$ref":"CataloguePass"},"descriptor":{"$ref":"CatalogueDescriptor"},"entry":{"$ref":"CatalogueDescriptor"},"payload":{"type":["string"],"pattern":"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$","maxLength":1398104}},"required":["pass","descriptor","entry","payload"]}',
  SessionsGetCatalogHeadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"head":{"type":["string"],"minLength":1,"maxLength":20,"pattern":"^(0|[1-9][0-9]{0,19})$"}},"required":["scope","head"]}',
  SessionsGetNoteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"found":{"type":["boolean"]},"ofRequestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"messageId":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"acceptedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"deliveryState":{"$ref":"SessionMessageState"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"retiredReason":{"$ref":"SessionMessageRetiredReason"}},"required":["found","ofRequestId"]}',
  SessionsGetReceiptResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"found":{"type":["boolean"]},"ofRequestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"stage":{"$ref":"SessionCommandStage"},"outcome":{"$ref":"SessionCommandOutcome"}},"required":["found","ofRequestId"]}',
  SessionsGetRecordsHeadResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"head":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20}},"required":["scope","head"]}',
  SessionsGetSetupResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"$ref":"SessionWorktreeSetup"}},"required":[]}',
  SessionsGetWebhookCursorResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"scope":{"$ref":"RecordScope"},"position":{"type":["string"],"pattern":"^(0|[1-9][0-9]{0,19})$","maxLength":20},"resetRequired":{"type":["boolean"]},"requestId":{"type":["string","null"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"observedSourceHead":{"$ref":"SessionsGetRecordsHeadResult"}},"required":["scope","position","resetRequired","requestId"]}',
  SessionsGetWorkResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"work":{"$ref":"SessionWorkStanding"}},"required":[]}',
  SessionsListAllResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"SessionSummary"},"maxItems":256},"complete":{"type":["boolean"]},"next":{"$ref":"SessionObserveCursor"}},"required":["items","complete"]}',
  SessionsListCatalogResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"request":{"$ref":"CatalogueManifestRequest"},"items":{"type":["array"],"items":{"$ref":"CatalogueDescriptor"},"maxItems":256},"hasMore":{"type":["boolean"]}},"required":["request","items","hasMore"]}',
  SessionsListDecisionsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":100,"items":{"$ref":"OwnerDecision"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  SessionsListFollowed:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"rows":{"type":["array"],"items":{"$ref":"SessionRow"},"maxItems":500},"removed":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"live":{"$ref":"SessionsLive"},"shared":{"$ref":"SessionsShared"}}}',
  SessionsListRecordsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"request":{"$ref":"RecordPageRequest"},"items":{"type":["array"],"minItems":1,"maxItems":16,"items":{"$ref":"RecordWireRecord"}}},"required":["request","items"]}',
  SessionsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"SessionSummary"},"maxItems":500},"complete":{"type":["boolean"]},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sharedSessionIds":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"maxItems":256,"uniqueItems":true}},"required":["items","complete","serverNowMs"]}',
  SessionsLive:
    '{"type":["object"],"additionalProperties":false,"required":["part","of","serverNowMs","sessions"],"properties":{"part":{"type":["integer"],"minimum":0,"maximum":4095},"of":{"type":["integer"],"minimum":1,"maximum":4096},"serverNowMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sessions":{"type":["array"],"items":{"$ref":"SessionLive"},"maxItems":500}}}',
  SessionsReorderTurnsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"outcome":{"$ref":"SessionReorderOutcome"}},"required":["requestId","outcome"]}',
  SessionsResetSandboxResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"sandbox":{"$ref":"SessionSandbox"}},"required":["requestId","sandbox"]}',
  SessionsResetWebhookCursorResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"receiptId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"scope":{"$ref":"RecordScope"},"position":{"type":["string"],"const":"0"},"appliedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","receiptId","scope","position","appliedAtMs"]}',
  SessionsSetAgentResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"approvalMode":{"$ref":"ApprovalMode"}},"required":["requestId","applied"],"if":{"properties":{"applied":{"const":true}}},"then":{"required":["approvalMode"]},"else":{"not":{"required":["approvalMode"]}}}',
  SessionsSetApprovalModeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"mode":{"$ref":"ApprovalMode"}},"required":["requestId","mode"]}',
  SessionsSetModelResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"},"effect":{"$ref":"ModelChangeEffect"}},"required":["requestId","model","approvalMode","effect"]}',
  SessionsSetupResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"outcome":{"$ref":"SessionWorktreeSetupOutcome"}},"required":["requestId","outcome"]}',
  SessionsShared:
    '{"type":["object"],"additionalProperties":false,"required":["part","of","complete","sessions"],"properties":{"part":{"type":["integer"],"minimum":0,"maximum":4095},"of":{"type":["integer"],"minimum":1,"maximum":4096},"complete":{"type":["boolean"]},"sessions":{"type":["array"],"items":{"$ref":"SessionSummary"},"maxItems":500}}}',
  SessionsWorkResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"outcome":{"$ref":"SessionWorkOutcome"},"files":{"type":["array"],"minItems":0,"maxItems":100,"items":{"type":["string"],"minLength":1,"maxLength":4096}},"truncated":{"type":["boolean"]}},"required":["requestId","outcome","files","truncated"]}',
  StepAgent:
    '{"type":["object"],"additionalProperties":false,"required":["step"],"properties":{"step":{"$ref":"WorkStep"},"suggested":{"$ref":"StepPick"},"picked":{"$ref":"StepPick"},"used":{"$ref":"StepPick"}}}',
  StepAgents:
    '{"type":["object"],"additionalProperties":false,"required":["projectId","steps"],"properties":{"projectId":{"type":["string"],"minLength":13,"maxLength":13,"pattern":"^ch_[a-z2-7]{10}$"},"steps":{"type":["array"],"items":{"$ref":"StepAgent"},"minItems":5,"maxItems":5}}}',
  StepPick:
    '{"type":["object"],"additionalProperties":false,"required":["agent","model"],"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"effort":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32}}}',
  TranscriptAttachment:
    '{"type":["object"],"additionalProperties":false,"properties":{"attachmentId":{"type":["string"],"maxLength":71,"minLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string"],"maxLength":256},"size":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"name":{"type":["string"],"maxLength":1024}},"required":["attachmentId","mediaType","size"]}',
  TranscriptAttachmentRange:
    '{"type":["object"],"additionalProperties":false,"properties":{"attachmentId":{"type":["string"],"maxLength":71,"minLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string"],"maxLength":256},"size":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"data":{"type":["string"],"maxLength":32768},"nextOffset":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["attachmentId","mediaType","size","offset","data"]}',
  TranscriptPage:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"rootSessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"parentSessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"omittedTurns":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"items":{"$ref":"TranscriptTurn"},"maxItems":50},"next":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["sessionId","rootSessionId","omittedTurns","items"]}',
  TranscriptTool:
    '{"type":["object"],"additionalProperties":false,"properties":{"toolId":{"type":["string"],"maxLength":32768},"title":{"type":["string"],"maxLength":32768},"status":{"type":["string"],"maxLength":32768},"input":{"type":["string"],"maxLength":32768},"details":{"type":["string"],"maxLength":32768}},"required":["toolId","title","status","input","details"]}',
  TranscriptTurn:
    '{"type":["object"],"additionalProperties":false,"properties":{"turn":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"turnId":{"type":["string"],"maxLength":32768},"said":{"type":["string"],"maxLength":32768},"reply":{"type":["string"],"maxLength":32768},"tools":{"type":["array"],"items":{"$ref":"TranscriptTool"},"maxItems":100},"attachments":{"type":["array"],"items":{"$ref":"TranscriptAttachment"},"maxItems":100},"personWords":{"type":["array"],"items":{"$ref":"SessionPersonWords"},"minItems":1,"maxItems":4},"clipped":{"type":["boolean"]}},"required":["turn","said","reply","clipped"]}',
  TurnFollowed:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"TurnState"},"turnId":{"type":["string"],"minLength":1,"maxLength":256},"outcome":{"$ref":"TurnOutcome"},"text":{"type":["string"]}},"required":["state"]}',
  TurnOutcome:
    '{"type":["string"],"enum":["completed","output_limit","request_limit","refused","cancelled","failed"]}',
  TurnState: '{"type":["string"],"enum":["working","waiting_for_person","ended"]}',
  UploadedFileAttachment:
    '{"type":["object"],"additionalProperties":false,"properties":{"digest":{"type":["string"],"minLength":71,"maxLength":71,"pattern":"^sha256:[0-9a-f]{64}$"},"mediaType":{"type":["string"],"minLength":3,"maxLength":127,"pattern":"^[a-z0-9][a-z0-9!#$&^_.+-]*/[a-z0-9][a-z0-9!#$&^_.+-]*$"},"size":{"type":["integer"],"minimum":1,"maximum":67108864},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":255,"pattern":"^[^/\\\\\\\\\\\\u0000-\\\\u001f\\\\u007f-\\\\u009f]+$"}},"required":["digest","mediaType","size","name"]}',
  VoiceCall:
    '{"type":["object"],"additionalProperties":false,"properties":{"transport":{"$ref":"VoiceTransport"},"callUrl":{"type":["string"],"minLength":1,"maxLength":2048},"clientSecret":{"type":["string"],"minLength":1,"maxLength":4096},"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"model":{"type":["string"],"minLength":1,"maxLength":128},"grantId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"leaseExpiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["transport","callUrl","clientSecret","expiresAtMs","model"]}',
  VoiceCallToolResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"text":{"type":["string"],"maxLength":16384,"x-utf8MaxBytes":16384},"next":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["text"]}',
  VoiceRenewCallResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"expiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["expiresAtMs"]}',
  VoiceStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"keySaved":{"type":["boolean"]},"model":{"type":["string"],"minLength":1,"maxLength":128}},"required":["keySaved","model"]}',
  VoiceTransport: '{"type":["string"],"enum":["webrtc","scripted"]}',
  WorkStep:
    '{"type":["string"],"enum":["planning","plan_review","work","work_review","docs"]}',
}
export const areaEventPayloads: Readonly<Record<string, readonly string[] | null>> = {
  "reviews.waitingChanged": ["PermissionReviewWaiting"],
  "projects.ruleChanged": ["RuleChanged"],
}
export const areaMethodResults: Readonly<Record<string, readonly string[]>> = {
  "sessions.create": ["SessionCreateResult"],
  "sessions.get": ["SessionView"],
  "sessions.getRecordsHead": ["SessionsGetRecordsHeadResult"],
  "sessions.listRecords": ["SessionsListRecordsResult"],
  "sessions.list": ["SessionsListResult"],
  "sessions.listAll": ["SessionsListAllResult"],
  "sessions.send": ["SessionReceipt"],
  "sessions.steer": ["SessionReceipt"],
  "turns.remove": ["SessionMutationResult"],
  "turns.stop": ["SessionCommandReceipt"],
  "sessions.getReceipt": ["SessionsGetReceiptResult"],
  "sessions.addNote": ["SessionMessageReceipt"],
  "sessions.getNote": ["SessionsGetNoteResult"],
  "reviews.answer": ["SessionMutationResult"],
  "reviews.read": ["ReviewsReadResult"],
  "questions.read": ["QuestionsReadResult"],
  "questions.answer": ["SessionMutationResult"],
  "reviews.cancel": ["SessionMutationResult"],
  "timers.press": ["SessionMutationResult"],
  "sessions.close": ["SessionMutationResult"],
  "sessions.archive": ["SessionMutationResult"],
  "sessions.unarchive": ["SessionMutationResult"],
  "sessions.setCompanion": ["SessionMutationResult"],
  "sessions.removeCompanion": ["SessionMutationResult"],
  "sessions.rename": ["SessionMutationResult"],
  "sessions.listDecisions": ["SessionsListDecisionsResult"],
  "decisions.setAutoPick": ["DecisionsSetAutoPickResult"],
  "decisions.explain": ["DecisionsExplainResult"],
  "decisions.listSettled": ["DecisionsListSettledResult"],
  "decisions.getOverview": ["DecisionsGetOverviewResult"],
  "decisions.getHelper": ["DecisionHelperSettingsState"],
  "decisions.setHelper": ["DecisionsSetHelperResult"],
  "decisions.getHelperQueue": ["DecisionsGetHelperQueueResult"],
  "decisions.showAnyway": ["DecisionsShowAnywayResult"],
  "decisions.deleteHelperNote": ["DecisionsDeleteHelperNoteResult"],
  "projects.listRules": ["ProjectsListRulesResult"],
  "projects.changeRule": ["ProjectsChangeRuleResult"],
  "sessions.delete": ["SessionMutationResult"],
  "sessions.reorderTurns": ["SessionsReorderTurnsResult"],
  "attachments.beginUpload": ["AttachmentsBeginUploadResult"],
  "attachments.writeUpload": ["AttachmentsWriteUploadResult"],
  "sessions.setApprovalMode": ["SessionsSetApprovalModeResult"],
  "sessions.getCatalogHead": ["SessionsGetCatalogHeadResult"],
  "sessions.listCatalog": ["SessionsListCatalogResult"],
  "sessions.getCatalogEntry": ["SessionsGetCatalogEntryResult"],
  "sessions.followView": ["EmptyResult"],
  "turns.followView": ["EmptyResult"],
  "sessions.followList": ["EmptyResult"],
  "permissionRules.list": ["PermissionRulesListResult"],
  "permissionRules.revoke": ["PermissionRulesRevokeResult"],
  "projects.create": ["ProjectsCreateResult"],
  "projects.list": ["ProjectsListResult"],
  "projects.setCoordinator": ["ProjectsSetCoordinatorResult"],
  "projects.setOwnBranches": ["ProjectsSetOwnBranchesResult"],
  "projects.setDefaults": ["ProjectsSetDefaultsResult"],
  "projects.setHome": ["ProjectsSetHomeResult"],
  "projects.packFolder": ["ProjectsPackFolderResult"],
  "projects.readFolderPack": ["ProjectsReadFolderPackResult"],
  "projects.getIcon": ["ProjectsGetIconResult"],
  "projects.writeFolderPack": ["ProjectsWriteFolderPackResult"],
  "replyStyles.get": ["ReplyStyles"],
  "replyStyles.set": ["ReplyStyles"],
  "stepAgents.get": ["StepAgents"],
  "stepAgents.set": ["StepAgents"],
  "sessions.follow": ["EmptyResult"],
  "sessions.getEarlier": ["SessionEarlier"],
  "sessions.getIdentity": ["SessionIdentity"],
  "sessions.getTranscript": ["TranscriptPage"],
  "sessions.searchTranscript": ["TranscriptPage"],
  "attachments.read": ["TranscriptAttachmentRange"],
  "sessions.getActiveTurn": ["SessionsGetActiveTurnResult"],
  "sessions.setModel": ["SessionsSetModelResult"],
  "sessions.setAgent": ["SessionsSetAgentResult"],
  "sessions.startFresh": ["SessionMutationResult"],
  "sessions.getSetup": ["SessionsGetSetupResult"],
  "sessions.answerSetup": ["SessionsSetupResult"],
  "sessions.retrySetup": ["SessionsSetupResult"],
  "sessions.closeSetup": ["SessionsSetupResult"],
  "sessions.getWork": ["SessionsGetWorkResult"],
  "sessions.addWork": ["SessionsWorkResult"],
  "sessions.undoWork": ["SessionsWorkResult"],
  "sessions.fork": ["SessionCreateResult"],
  "sessions.getWebhookCursor": ["SessionsGetWebhookCursorResult"],
  "sessions.resetWebhookCursor": ["SessionsResetWebhookCursorResult"],
  "sessions.resetSandbox": ["SessionsResetSandboxResult"],
  "voice.getStatus": ["VoiceStatus"],
  "voice.setKey": ["VoiceStatus"],
  "voice.deleteKey": ["VoiceStatus"],
  "voice.startCall": ["VoiceCall"],
  "voice.callTool": ["VoiceCallToolResult"],
  "voice.renewCall": ["VoiceRenewCallResult"],
  "voice.endCall": ["EmptyResult"],
  "changes.list": ["ChangesListResult"],
  "changes.readFile": ["ChangesReadFileResult"],
  "changes.getGuide": ["ChangesGetGuideResult"],
  "pullGuides.get": ["PullGuidesGetResult"],
  "changes.setGuide": ["ChangesSetGuideResult"],
  "projectFiles.list": ["ProjectFilesListResult"],
  "projectFiles.search": ["ProjectFilesSearchResult"],
  "projectFiles.read": ["ProjectFilesReadResult"],
  "projectFiles.getBranch": ["ProjectFilesGetBranchResult"],
  "projects.listBranches": ["ProjectsListBranchesResult"],
  "sessions.setProfile": ["SessionMutationResult"],
  "scorecard.getOverview": ["ScorecardOverview"],
  "scorecard.listTools": ["ScorecardListToolsResult"],
  "scorecard.listMoreTools": ["ScorecardListMoreToolsResult"],
  "scorecard.listRuns": ["ScorecardListRunsResult"],
  "scorecard.listMoreRuns": ["ScorecardListMoreRunsResult"],
  "scorecard.listRules": ["ScorecardListRulesResult"],
  "scorecard.listSteers": ["ScorecardListSteersResult"],
  "scorecard.listMoreSteers": ["ScorecardListMoreSteersResult"],
  "scorecard.sendSteers": ["ScorecardSendSteersResult"],
  "projects.markSteersEvaluated": ["ProjectsMarkSteersEvaluatedResult"],
}
export const areaMethodChanges = {
  "sessions.followView": "SessionViewFollowed",
  "turns.followView": "TurnFollowed",
  "sessions.followList": "SessionsListFollowed",
  "sessions.follow": "SessionEvent",
} as const
export const areaMethodErrors: Readonly<Record<string, readonly string[]>> = {
  "sessions.create": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "submission_unresolved",
    "project_not_found",
    "plugin_limit_reached",
    "revoked",
    "owner_required",
    "profile_required",
    "profile_not_usable",
    "model_account_missing",
    "drive_policy_unenforceable",
    "approval_mode_not_applied",
    "model_change_not_applied",
    "turn_running",
    "not_a_repository",
    "branch_not_found",
    "folder_on_other_branch",
    "own_copy_not_made",
    "definition_not_found",
    "definition_not_usable",
  ],
  "sessions.get": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "profile_required",
    "profile_not_usable",
    "model_account_missing",
    "owner_required",
    "revoked",
  ],
  "sessions.getRecordsHead": [
    "wrong_owner",
    "wrong_receiver",
    "stale_epoch",
    "unverifiable",
    "identity_changed",
    "read_timeout",
    "history_pruned",
    "record_too_large",
    "source_preparing",
  ],
  "sessions.listRecords": [
    "wrong_owner",
    "wrong_receiver",
    "stale_epoch",
    "unverifiable",
    "identity_changed",
    "read_timeout",
    "history_pruned",
    "record_too_large",
    "source_preparing",
  ],
  "sessions.list": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_setup_changed",
  ],
  "sessions.listAll": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_setup_changed",
  ],
  "sessions.send": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "submission_unresolved",
    "steering_unconfirmed",
    "revoked",
    "revoked_after_save",
    "unavailable_after_save",
    "share_comment_only",
    "stale_permission",
    "ask_not_settled",
    "selection_changed",
    "turn_running",
    "approval_mode_not_applied",
    "model_change_not_applied",
    "profile_required",
    "profile_not_usable",
    "owner_required",
    "model_account_missing",
    "drive_policy_unenforceable",
    "plugin_limit_reached",
    "image_input_unsupported",
    "attachment_not_found",
    "attachment_unavailable",
    "comment_target_gone",
    "note_limit_reached",
    "output_limit_reached",
  ],
  "sessions.steer": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "submission_unresolved",
    "steering_unconfirmed",
    "revoked",
    "revoked_after_save",
    "unavailable_after_save",
    "share_comment_only",
    "stale_permission",
    "ask_not_settled",
    "selection_changed",
    "turn_running",
    "approval_mode_not_applied",
    "model_change_not_applied",
    "profile_required",
    "profile_not_usable",
    "owner_required",
    "model_account_missing",
    "drive_policy_unenforceable",
    "plugin_limit_reached",
    "image_input_unsupported",
    "attachment_not_found",
    "attachment_unavailable",
    "comment_target_gone",
    "note_limit_reached",
    "output_limit_reached",
  ],
  "turns.remove": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
  ],
  "turns.stop": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "submission_unresolved",
    "steering_unconfirmed",
    "turn_running",
    "revoked",
    "revoked_after_save",
    "unavailable_after_save",
    "share_comment_only",
  ],
  "sessions.getReceipt": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_closed",
    "session_setup_changed",
    "agent_unavailable",
    "agent_operation_failed",
    "revoked",
    "share_comment_only",
    "submission_unresolved",
    "project_not_found",
  ],
  "sessions.addNote": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "note_limit_reached",
    "revoked",
    "share_comment_only",
  ],
  "sessions.getNote": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_closed",
    "session_setup_changed",
    "agent_unavailable",
    "agent_operation_failed",
    "revoked",
    "share_comment_only",
  ],
  "reviews.answer": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "stale_permission",
    "submission_unresolved",
    "revoked",
    "share_comment_only",
  ],
  "reviews.read": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_closed",
    "session_setup_changed",
    "agent_unavailable",
    "agent_operation_failed",
    "revoked",
    "share_comment_only",
    "stale_permission",
  ],
  "questions.read": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_closed",
    "session_setup_changed",
    "agent_unavailable",
    "agent_operation_failed",
    "revoked",
    "share_comment_only",
    "stale_permission",
  ],
  "questions.answer": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "stale_permission",
    "submission_unresolved",
    "revoked",
    "share_comment_only",
  ],
  "reviews.cancel": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "stale_permission",
    "submission_unresolved",
    "revoked",
    "share_comment_only",
  ],
  "timers.press": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
  ],
  "sessions.close": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "attachment_cleanup_unavailable",
  ],
  "sessions.setCompanion": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "plugin_limit_reached",
  ],
  "sessions.removeCompanion": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
  ],
  "sessions.reorderTurns": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "submission_unresolved",
  ],
  "attachments.beginUpload": [
    "session_not_found",
    "session_deleted",
    "image_input_unsupported",
    "attachment_limit_reached",
    "audit_unavailable",
  ],
  "attachments.writeUpload": [
    "upload_ticket_invalid",
    "upload_failed",
    "image_input_unsupported",
    "unsupported_image",
    "image_too_large",
    "audit_unavailable",
  ],
  "sessions.setApprovalMode": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "approval_mode_not_applied",
    "model_change_not_applied",
  ],
  "sessions.getCatalogHead": [
    "wrong_owner",
    "wrong_receiver",
    "stale_epoch",
    "unverifiable",
    "identity_changed",
    "read_timeout",
    "source_unavailable",
    "oversized_entry",
  ],
  "sessions.listCatalog": [
    "wrong_owner",
    "wrong_receiver",
    "stale_epoch",
    "unverifiable",
    "identity_changed",
    "read_timeout",
    "source_unavailable",
    "oversized_entry",
  ],
  "sessions.getCatalogEntry": [
    "wrong_owner",
    "wrong_receiver",
    "stale_epoch",
    "unverifiable",
    "identity_changed",
    "read_timeout",
    "source_unavailable",
    "oversized_entry",
  ],
  "sessions.followView": ["follow_limit_reached"],
  "turns.followView": ["follow_limit_reached", "turn_not_found"],
  "sessions.followList": ["follow_limit_reached"],
  "projects.create": [
    "owner_required",
    "project_folder_not_found",
    "project_folder_not_a_directory",
    "project_folder_refused",
    "project_resource_not_found",
    "project_limit_reached",
    "project_issues_source_not_found",
    "project_issues_source_not_connected",
    "project_issues_source_unauthorized",
    "project_issues_source_unreachable",
  ],
  "projects.list": ["owner_required"],
  "projects.setCoordinator": ["owner_required"],
  "projects.setOwnBranches": ["owner_required"],
  "projects.setDefaults": ["owner_required"],
  "projects.setHome": ["owner_required", "box_not_found"],
  "projects.packFolder": ["owner_required", "project_folder_too_large"],
  "projects.readFolderPack": ["owner_required", "folder_pack_gone"],
  "projects.getIcon": ["owner_required"],
  "projects.writeFolderPack": [
    "owner_required",
    "project_folder_too_large",
    "folder_pack_mismatch",
  ],
  "stepAgents.get": ["project_not_found"],
  "stepAgents.set": ["project_not_found"],
  "sessions.follow": [
    "follow_limit_reached",
    "events_unsupported",
    "event_history_pruned",
    "event_history_gap",
    "event_too_large",
  ],
  "sessions.getEarlier": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
  ],
  "sessions.getIdentity": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_closed",
    "session_setup_changed",
    "agent_operation_failed",
  ],
  "sessions.getTranscript": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_closed",
    "session_setup_changed",
    "agent_operation_failed",
  ],
  "sessions.searchTranscript": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_closed",
    "session_setup_changed",
    "agent_operation_failed",
  ],
  "attachments.read": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_closed",
    "session_setup_changed",
    "agent_operation_failed",
    "attachment_not_found",
    "attachment_unavailable",
  ],
  "sessions.getActiveTurn": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
  ],
  "sessions.setModel": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "selection_changed",
    "model_change_not_applied",
    "turn_running",
    "profile_not_usable",
  ],
  "sessions.setAgent": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "model_change_not_applied",
    "turn_running",
    "profile_not_usable",
  ],
  "sessions.startFresh": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
  ],
  "sessions.getSetup": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
  ],
  "sessions.answerSetup": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
  ],
  "sessions.retrySetup": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
  ],
  "sessions.closeSetup": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
  ],
  "sessions.getWork": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
  ],
  "sessions.addWork": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "turn_running",
  ],
  "sessions.undoWork": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "turn_running",
  ],
  "sessions.fork": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "submission_unresolved",
    "project_not_found",
    "plugin_limit_reached",
    "revoked",
    "owner_required",
    "profile_required",
    "profile_not_usable",
    "model_account_missing",
    "drive_policy_unenforceable",
    "approval_mode_not_applied",
    "model_change_not_applied",
    "turn_running",
  ],
  "sessions.getWebhookCursor": ["session_not_found"],
  "sessions.resetWebhookCursor": ["session_not_found"],
  "sessions.resetSandbox": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "agent_unsupported",
    "sandbox_reset_denied",
    "environment_not_configured",
    "turn_running",
    "session_setup_changed",
  ],
  "voice.getStatus": ["vault_locked"],
  "voice.setKey": ["vault_locked", "audit_unavailable"],
  "voice.deleteKey": ["vault_locked", "audit_unavailable"],
  "voice.startCall": [
    "session_not_found",
    "session_deleted",
    "vault_locked",
    "voice_key_missing",
    "voice_key_rejected",
    "voice_unreachable",
    "audit_unavailable",
  ],
  "voice.callTool": [
    "voice_grant_unknown",
    "session_not_found",
    "session_deleted",
    "decision_not_waiting",
    "audit_unavailable",
  ],
  "voice.renewCall": ["voice_grant_unknown"],
  "voice.endCall": ["voice_grant_unknown", "audit_unavailable"],
  "changes.list": [
    "session_not_found",
    "not_a_repository",
    "changes_git_unavailable",
    "changes_git_failed",
  ],
  "changes.readFile": [
    "session_not_found",
    "not_a_repository",
    "changes_git_unavailable",
    "changes_git_failed",
  ],
  "changes.getGuide": [
    "session_not_found",
    "not_a_repository",
    "changes_git_unavailable",
    "changes_git_failed",
  ],
  "pullGuides.get": [],
  "changes.setGuide": [
    "session_not_found",
    "not_a_repository",
    "changes_git_unavailable",
    "changes_git_failed",
    "guide_unknown_path",
    "guide_incomplete",
    "guide_parts_out_of_range",
    "guide_bad_range",
    "guide_bad_sequence",
    "guide_too_large",
  ],
  "projectFiles.list": ["project_not_found", "path_not_found", "not_a_folder"],
  "projectFiles.search": ["project_not_found"],
  "projectFiles.read": ["project_not_found"],
  "projectFiles.getBranch": ["project_not_found"],
  "projects.listBranches": ["project_not_found", "not_a_repository"],
  "sessions.setProfile": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "profile_not_usable",
    "session_setup_changed",
    "revoked",
  ],
  "scorecard.getOverview": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
  ],
  "scorecard.listTools": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
  ],
  "scorecard.listMoreTools": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "moved",
  ],
  "scorecard.listRuns": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
  ],
  "scorecard.listMoreRuns": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "moved",
  ],
  "scorecard.listRules": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
  ],
  "scorecard.listSteers": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "project_not_found",
  ],
  "scorecard.listMoreSteers": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "project_not_found",
    "moved",
  ],
  "scorecard.sendSteers": [
    "session_not_found",
    "session_deleted",
    "capabilities_refused",
    "session_unreadable",
    "deferred_source_unavailable",
    "deferred_source_changed",
    "session_limit_reached",
    "session_closed",
    "session_setup_changed",
    "audit_unavailable",
    "context_not_restored",
    "agent_not_configured",
    "agent_unsupported",
    "agent_unavailable",
    "agent_sign_in_required",
    "agent_startup_deadline",
    "agent_exited",
    "agent_operation_failed",
    "sandbox_unavailable",
    "environment_not_configured",
    "environment_unavailable",
    "model_unavailable",
    "model_not_offered_by_provider",
    "approval_mode_unavailable",
    "approval_mode_uncertain",
    "model_change_uncertain",
    "submission_unresolved",
    "project_not_found",
    "plugin_limit_reached",
    "revoked",
    "owner_required",
    "profile_required",
    "profile_not_usable",
    "model_account_missing",
    "drive_policy_unenforceable",
    "approval_mode_not_applied",
    "model_change_not_applied",
    "turn_running",
  ],
  "projects.markSteersEvaluated": ["project_not_found"],
}
