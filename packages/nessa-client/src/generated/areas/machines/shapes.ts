/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
export type AreaShapeName =
  | "Agent37Status"
  | "AgentAccount"
  | "AgentAccountId"
  | "AgentAccountKind"
  | "AgentAccountSignIn"
  | "AgentAccountState"
  | "AgentAccountVariable"
  | "AgentAccountsGetSignInCommandResult"
  | "AgentAccountsListResult"
  | "AgentCatalogStatus"
  | "AgentDescription"
  | "AgentLaunch"
  | "AgentLaunchSource"
  | "AgentLaunchSourceChoice"
  | "AgentModelOption"
  | "AgentOption"
  | "AgentRuntimeGeneration"
  | "AgentRuntimeInvalidReason"
  | "AgentRuntimeNote"
  | "AgentRuntimeNoteKind"
  | "AgentRuntimeState"
  | "AgentRuntimeStatus"
  | "AgentRuntimeUpdate"
  | "AgentRuntimeUpdateTrouble"
  | "AgentStartedSource"
  | "AgentsApplyLaunchSourcesResult"
  | "AgentsCheckRuntimesResult"
  | "AgentsListDetailsResult"
  | "AgentsListResult"
  | "AgentsListRuntimesResult"
  | "AgentsNativeHooks"
  | "AgentsSetEnabledResult"
  | "AgentsSetExecutablePathResult"
  | "AgentsSetLaunchSourceResult"
  | "AgentsSetNativeHooksResult"
  | "AgentsUpdateRuntimesResult"
  | "AwayKey"
  | "AwayKeys"
  | "AwsChange"
  | "AwsChangeAction"
  | "AwsDatabaseSize"
  | "AwsGatewaySize"
  | "AwsMade"
  | "AwsMadeState"
  | "AwsProfile"
  | "AwsProfileKind"
  | "AwsRegion"
  | "AwsSetupForm"
  | "AwsSetupGetGatewayResult"
  | "AwsSetupGetResult"
  | "AwsSetupGetTemplateResult"
  | "AwsSetupListProfilesResult"
  | "AwsSetupOffer"
  | "AwsSetupResult"
  | "AwsSetupSignIn"
  | "AwsSetupSizes"
  | "AwsSetupStep"
  | "AwsSetupTrouble"
  | "AwsSetupView"
  | "AwsSignInAccount"
  | "AwsSignInCause"
  | "AwsSignInGetResult"
  | "AwsSignInResult"
  | "AwsSignInStep"
  | "AwsSignInView"
  | "BoatSignInState"
  | "BoatStatus"
  | "BoxesDeleteResult"
  | "BoxesListResult"
  | "BoxesRemoveResult"
  | "BoxesWakeResult"
  | "BudgetChangeResult"
  | "BudgetLimitView"
  | "BudgetScopeRef"
  | "BudgetsListResult"
  | "CatalogSnapshotId"
  | "Cloud"
  | "CloudBoxCreateResult"
  | "CloudBoxRefusedFor"
  | "CloudBoxResult"
  | "CloudBoxState"
  | "CloudBoxSummary"
  | "CloudChoice"
  | "CloudMachine"
  | "ComputeAccount"
  | "ComputeAccounts"
  | "ComputeAddress"
  | "ComputeAddresses"
  | "ComputeCloud"
  | "ComputeGroup"
  | "ComputeGroupSummary"
  | "ComputeGroups"
  | "ComputeJobRead"
  | "ComputeJobState"
  | "ComputeMachine"
  | "ComputeMachineState"
  | "ComputeOffer"
  | "ComputeOffers"
  | "ComputePrice"
  | "ComputePrices"
  | "ComputeRunResult"
  | "ComputeStopResult"
  | "CostMicros"
  | "DeviceDisk"
  | "DeviceMachine"
  | "FolderCall"
  | "FolderCallAction"
  | "FolderCallsTakeResult"
  | "GatewayEpoch"
  | "Handover"
  | "HandoverAsk"
  | "HandoverAskList"
  | "HandoverList"
  | "HandoverResult"
  | "HandoverSide"
  | "HandoverStage"
  | "HandoversChanged"
  | "LiveFeed"
  | "MachineEntry"
  | "MachineEntryKind"
  | "MachineFoldersListPlacesResult"
  | "MachineFoldersListResult"
  | "MachineFoldersSearchResult"
  | "MachinePlace"
  | "MachinePlaceKind"
  | "MachinesGetOverviewResult"
  | "MessageAddress"
  | "MessageContact"
  | "MessageEntries"
  | "MessageEntry"
  | "MessageFile"
  | "MessageMember"
  | "MessageMoment"
  | "MessageOutcome"
  | "MessagePeople"
  | "MessagePerson"
  | "MessagePicture"
  | "MessagePictureKind"
  | "MessageReaction"
  | "MessageReactionKind"
  | "MessageSent"
  | "MessageTalk"
  | "MessageTalks"
  | "MessagesAccess"
  | "MessagesMissing"
  | "ModelAccountChangeResult"
  | "ModelAccountView"
  | "ModelProviderName"
  | "ModelUsageOutcome"
  | "ModelUsageRow"
  | "ModelUsageTokens"
  | "NativeHooksAgent"
  | "PairingAccountDevices"
  | "PairingActivationStop"
  | "PairingInitiator"
  | "PairingInitiatorKind"
  | "PairingIntroduction"
  | "PairingLinkingApply"
  | "PairingOwnerPhase"
  | "PairingOwnerStatus"
  | "PairingReceiver"
  | "PairingTerminal"
  | "PairingTerminalCause"
  | "PairingTunnelMode"
  | "PairingTunnelStatus"
  | "PairingWaiting"
  | "PairingsApproveResult"
  | "PairingsCreateResult"
  | "PairingsGetAccountDevicesResult"
  | "PairingsGetTunnelResult"
  | "PairingsListResult"
  | "PairingsSetAccountDevicesResult"
  | "PairingsSetLinkingResult"
  | "PairingsSetTunnelResult"
  | "PeerGateway"
  | "PeerGatewaysListResult"
  | "PeerGatewaysSetCopiedResult"
  | "PeerPhase"
  | "PeerSync"
  | "PeerSyncState"
  | "PhoneAuthorizationStatus"
  | "PhoneConsent"
  | "PhoneDiscovery"
  | "PhoneOriginal"
  | "PhoneOwnerSource"
  | "RemoteGateway"
  | "RemoteGatewaysChanged"
  | "RemoteGatewaysGetCredentialResult"
  | "RemoteGatewaysListResult"
  | "Secret"
  | "Secrets"
  | "SessionCard"
  | "SessionCopiesPackResult"
  | "SessionCopy"
  | "SessionCopyStands"
  | "SessionFolderAsk"
  | "SessionPlace"
  | "SessionPlaceList"
  | "SessionPlacesMoveResult"
  | "SessionWork"
  | "Simulator"
  | "SimulatorAppearance"
  | "SimulatorElement"
  | "SimulatorLook"
  | "SimulatorModel"
  | "SimulatorPicture"
  | "SimulatorPower"
  | "SimulatorScreen"
  | "SimulatorSpot"
  | "SimulatorTextSize"
  | "Simulators"
  | "SimulatorsInstall"
  | "SimulatorsMissing"
  | "SimulatorsPart"
  | "UsageGetSummaryResult"
  | "UsageListModelRequestsResult"
  | "UsageRow"
  | "VaultPassphraseChangeState"
  | "VaultPassphraseChangeStatus"
  | "VaultRecoveryCode"
  | "VaultState"
  | "VaultStatus"
  | "Worktree"
  | "WorktreeContents"
  | "WorktreeHeldBy"
  | "WorktreeRemoval"
  | "WorktreeRestoral"
  | "WorktreeSettings"
  | "WorktreeSetup"
  | "WorktreeStands"
  | "WorktreesListResult"
  | "WorktreesListSetupsResult"
  | "WorktreesRemoveResult"
  | "WorktreesRestoreResult"
export const areaShapeSources: Readonly<Record<AreaShapeName, string>> = {
  Agent37Status:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"template":{"type":["string"]}},"required":["state"]}',
  AgentAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"accountId":{"$ref":"AgentAccountId"},"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"label":{"type":["string"],"minLength":1,"maxLength":40,"x-utf8MaxBytes":160},"kind":{"$ref":"AgentAccountKind"},"state":{"$ref":"AgentAccountState"},"signIn":{"$ref":"AgentAccountSignIn"},"loginExpiresAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"isDefault":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"keySet":{"type":["boolean"]}},"required":["accountId","agent","label","kind","state","signIn","isDefault","revision","keySet"]}',
  AgentAccountId:
    '{"type":["string"],"pattern":"^(default|acct_[a-z2-7]{10})$","minLength":7,"maxLength":15,"x-utf8MaxBytes":15}',
  AgentAccountKind: '{"type":["string"],"enum":["default","folder","apiKey"]}',
  AgentAccountSignIn: '{"type":["string"],"enum":["signedIn","signedOut","unknown"]}',
  AgentAccountState: '{"type":["string"],"enum":["active","removing"]}',
  AgentAccountVariable:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"value":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}},"required":["name","value"]}',
  AgentAccountsGetSignInCommandResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"program":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"args":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"maxItems":16},"environment":{"type":["array"],"items":{"$ref":"AgentAccountVariable"},"maxItems":8}},"required":["program","args","environment"]}',
  AgentAccountsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"AgentAccount"},"maxItems":256}},"required":["items"]}',
  AgentCatalogStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"revision":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"source":{"type":["string"],"enum":["baseline","remote"]},"overrideState":{"type":["string"],"enum":["none","applied","invalid"]},"overrideProblem":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512}},"required":["revision","source","overrideState"]}',
  AgentDescription:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"kind":{"type":["string"],"enum":["compiled","standard-acp"]},"displayName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"needsSignIn":{"type":["boolean"]},"accountKinds":{"type":["array"],"items":{"$ref":"AgentAccountKind"},"minItems":1,"maxItems":3,"uniqueItems":true},"credential":{"type":["string"],"enum":["native","kept"]},"nativeHooks":{"type":["boolean"]},"hasMock":{"type":["boolean"]},"ownSignIn":{"type":["boolean"]},"terminalSignIn":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"usageLimits":{"type":["boolean"]},"offeredAtSetup":{"type":["boolean"]},"catalogProvider":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"modelMaker":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"runsTeamProfiles":{"type":["boolean"]},"mark":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"figure":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"signInArt":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"keyHint":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"terminalApps":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"maxItems":8,"uniqueItems":true},"bundledEntry":{"type":["string"],"minLength":1,"maxLength":512,"x-utf8MaxBytes":512},"bundledModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"folderVariable":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"composerDefaultModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"enabled":{"type":["boolean"]},"launch":{"$ref":"AgentLaunch"}},"required":["name","kind","enabled","displayName","needsSignIn","accountKinds","credential","nativeHooks","hasMock","ownSignIn","terminalSignIn","usageLimits","offeredAtSetup","catalogProvider","modelMaker","runsTeamProfiles","mark","signInArt","terminalApps"]}',
  AgentLaunch:
    '{"type":["object"],"additionalProperties":false,"properties":{"program":{"type":["string"],"minLength":1,"maxLength":128,"x-utf8MaxBytes":128},"arguments":{"type":["array"],"maxItems":8,"items":{"type":["string"],"maxLength":128,"x-utf8MaxBytes":128}},"launchDigest":{"type":["string"],"minLength":64,"maxLength":64,"pattern":"^[0-9a-f]{64}$"}},"required":["program","arguments","launchDigest"]}',
  AgentLaunchSource: '{"type":["string"],"enum":["default","mock"]}',
  AgentLaunchSourceChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"source":{"$ref":"AgentLaunchSource"}},"required":["agent","source"]}',
  AgentModelOption:
    '{"type":["object"],"additionalProperties":false,"properties":{"modelId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"displayName":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"maxContextWindowTokens":{"type":["integer"],"minimum":1,"maximum":4294967295},"reasoning":{"type":["boolean"]},"imageInput":{"type":["boolean"]},"approvalModes":{"type":["array"],"items":{"$ref":"ApprovalModeChoice"},"maxItems":3},"effortLevels":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"maxItems":16},"startLevels":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"maxItems":16},"fastMode":{"type":["boolean"]},"unlisted":{"type":["boolean"],"const":true}},"required":["modelId","displayName","maxContextWindowTokens","reasoning","imageInput","approvalModes","effortLevels","startLevels","fastMode"]}',
  AgentOption:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"defaultModel":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"models":{"type":["array"],"items":{"$ref":"AgentModelOption"},"maxItems":256},"launchSource":{"$ref":"AgentStartedSource"}},"required":["agent","defaultModel","models","launchSource"]}',
  AgentRuntimeGeneration:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["agent","generation"]}',
  AgentRuntimeInvalidReason:
    '{"type":["string"],"enum":["pinned_missing","not_regular_file","not_executable","unsafe_folder","temporary_folder","unsupported_shim","version_unreadable"]}',
  AgentRuntimeNote:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"AgentRuntimeNoteKind"},"names":{"type":["array"],"minItems":1,"maxItems":8,"items":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64}}},"required":["kind","names"]}',
  AgentRuntimeNoteKind:
    '{"type":["string"],"enum":["anthropic_model_in_settings","provider_credentials_in_shell"]}',
  AgentRuntimeState:
    '{"type":["string"],"enum":["resolving","ready","missing","unresolved","outdated","blocked","shadowed","invalid","managed"]}',
  AgentRuntimeStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"state":{"$ref":"AgentRuntimeState"},"provisional":{"type":["boolean"]},"pinned":{"type":["boolean"]},"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"version":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"required":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"newerPath":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"invalidReason":{"$ref":"AgentRuntimeInvalidReason"},"installCommand":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"updateCommand":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"update":{"$ref":"AgentRuntimeUpdate"},"updateTrouble":{"$ref":"AgentRuntimeUpdateTrouble"},"notes":{"type":["array"],"maxItems":4,"items":{"$ref":"AgentRuntimeNote"}},"generation":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["agent","state","provisional","pinned","generation"]}',
  AgentRuntimeUpdate: '{"type":["string"],"enum":["possible","running"]}',
  AgentRuntimeUpdateTrouble:
    '{"type":["string"],"enum":["failed","timed_out","not_enough","not_recorded"]}',
  AgentStartedSource: '{"type":["string"],"enum":["default","mock","mockMissing"]}',
  AgentsApplyLaunchSourcesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"restarting":{"type":["boolean"]}},"required":["restarting"]}',
  AgentsCheckRuntimesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"generations":{"type":["array"],"items":{"$ref":"AgentRuntimeGeneration"},"maxItems":64},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["generations","gatewayEpoch"]}',
  AgentsListDetailsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"AgentDescription"},"maxItems":64},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["items","snapshotId","gatewayEpoch"]}',
  AgentsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"AgentOption"},"maxItems":64},"defaultAgent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"nativeHooks":{"$ref":"AgentsNativeHooks"},"launchSources":{"type":["array"],"items":{"$ref":"AgentLaunchSourceChoice"},"maxItems":64},"runtimes":{"type":["array"],"items":{"$ref":"AgentRuntimeStatus"},"maxItems":64},"catalog":{"$ref":"AgentCatalogStatus"},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["items","defaultAgent","nativeHooks","launchSources","runtimes","catalog","snapshotId","gatewayEpoch"]}',
  AgentsListRuntimesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"AgentRuntimeStatus"},"maxItems":64},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["items","snapshotId","gatewayEpoch"]}',
  AgentsNativeHooks:
    '{"type":["object"],"additionalProperties":false,"properties":{"claude":{"$ref":"NativeHooksChoice"},"codex":{"$ref":"NativeHooksChoice"}},"required":["claude","codex"]}',
  AgentsSetEnabledResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"enabled":{"type":["boolean"]},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["agent","enabled","snapshotId","gatewayEpoch"]}',
  AgentsSetExecutablePathResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"$ref":"AgentRuntimeStatus"},"snapshotId":{"$ref":"CatalogSnapshotId"},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["status","snapshotId","gatewayEpoch"]}',
  AgentsSetLaunchSourceResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"applied":{"type":["boolean"]}},"required":["applied"]}',
  AgentsSetNativeHooksResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"agent":{"$ref":"NativeHooksAgent"},"enabled":{"type":["boolean"]}},"required":["requestId","agent","enabled"]}',
  AgentsUpdateRuntimesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"generations":{"type":["array"],"items":{"$ref":"AgentRuntimeGeneration"},"maxItems":64},"gatewayEpoch":{"$ref":"GatewayEpoch"}},"required":["generations","gatewayEpoch"]}',
  AwayKey:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"saved":{"type":["boolean"]}},"required":["agent","saved"]}',
  AwayKeys:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"AwayKey"},"maxItems":16},"complete":{"type":["boolean"],"const":true}},"required":["items","complete"]}',
  AwsChange:
    '{"type":["object"],"additionalProperties":false,"properties":{"action":{"$ref":"AwsChangeAction"},"logicalId":{"type":["string"]},"kind":{"type":["string"]},"replaces":{"type":["boolean"]}},"required":["action","logicalId","kind","replaces"]}',
  AwsChangeAction: '{"type":["string"],"enum":["add","modify","remove"]}',
  AwsDatabaseSize:
    '{"type":["string"],"enum":["db.t4g.micro","db.t4g.small","db.t4g.medium","db.t4g.large"]}',
  AwsGatewaySize:
    '{"type":["string"],"enum":["t3.micro","t3.small","t3.medium","t3.large"]}',
  AwsMade:
    '{"type":["object"],"additionalProperties":false,"properties":{"logicalId":{"type":["string"]},"kind":{"type":["string"]},"state":{"$ref":"AwsMadeState"},"failure":{"type":["string"]},"beganAtMs":{"type":["integer"],"minimum":0},"endedAtMs":{"type":["integer"],"minimum":0},"reason":{"type":["string"]}},"required":["logicalId","kind","state","beganAtMs"]}',
  AwsMadeState:
    '{"type":["string"],"enum":["working","done","failed","stopped","undoing","undone","kept","notRemoved"]}',
  AwsProfile:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":128},"region":{"type":["string"],"minLength":5,"maxLength":32},"kind":{"$ref":"AwsProfileKind"},"account":{"type":["string"],"minLength":12,"maxLength":12},"identity":{"type":["string"],"minLength":1,"maxLength":512}},"required":["name","kind"]}',
  AwsProfileKind:
    '{"type":["string"],"enum":["console","keys","singleSignOn","assumedRole","process","other"]}',
  AwsRegion:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":5,"maxLength":32},"name":{"type":["string"],"minLength":1,"maxLength":64}},"required":["id","name"]}',
  AwsSetupForm:
    '{"type":["object"],"additionalProperties":false,"properties":{"gatewayAddress":{"type":["string"],"minLength":1,"maxLength":253},"adminEmail":{"type":["string"],"minLength":3,"maxLength":254},"sizes":{"$ref":"AwsSetupSizes"},"signIn":{"$ref":"AwsSetupSignIn"}},"required":["gatewayAddress","adminEmail","sizes"]}',
  AwsSetupGetGatewayResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"origin":{"type":["string"],"minLength":1,"maxLength":512},"pointAt":{"type":["string"],"minLength":7,"maxLength":15},"recorded":{"type":["boolean"]},"issuer":{"type":["string"],"minLength":1}},"required":["recorded"]}',
  AwsSetupGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"$ref":"AwsSetupView"}},"required":[]}',
  AwsSetupGetTemplateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"template":{"type":["string"],"maxLength":51200}},"required":["template"]}',
  AwsSetupListProfilesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"AwsProfile"},"maxItems":64},"truncated":{"type":["boolean"]},"regions":{"type":["array"],"items":{"$ref":"AwsRegion"},"maxItems":64}},"required":["items","truncated","regions"]}',
  AwsSetupOffer: '{"type":["string"],"enum":["create","update"]}',
  AwsSetupResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"$ref":"AwsSetupView"}},"required":["setup"]}',
  AwsSetupSignIn:
    '{"type":["object"],"additionalProperties":false,"properties":{"issuer":{"type":["string"],"minLength":1},"clientId":{"type":["string"],"minLength":1},"enterpriseName":{"type":["string"],"minLength":1}},"required":["issuer","clientId"]}',
  AwsSetupSizes:
    '{"type":["object"],"additionalProperties":false,"properties":{"gateway":{"$ref":"AwsGatewaySize"},"database":{"$ref":"AwsDatabaseSize"},"twoZones":{"type":["boolean"]}},"required":["gateway","database","twoZones"]}',
  AwsSetupStep:
    '{"type":["string"],"enum":["looking","foreign","offering","planning","shown","executing","following","protecting","verifying","removable","removing","ready","undone","notServing"]}',
  AwsSetupTrouble:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"]},"message":{"type":["string"]}},"required":["code","message"]}',
  AwsSetupView:
    '{"type":["object"],"additionalProperties":false,"properties":{"setup":{"type":["integer"],"minimum":0},"run":{"type":["integer"],"minimum":0},"profile":{"type":["string"]},"region":{"type":["string"]},"release":{"type":["string"]},"step":{"$ref":"AwsSetupStep"},"offer":{"$ref":"AwsSetupOffer"},"form":{"$ref":"AwsSetupForm"},"changes":{"type":["array"],"items":{"$ref":"AwsChange"},"maxItems":256},"made":{"type":["array"],"items":{"$ref":"AwsMade"},"maxItems":256},"undoing":{"type":["boolean"]},"truncated":{"type":["boolean"]},"trouble":{"$ref":"AwsSetupTrouble"}},"required":["setup","run","profile","region","release","step","changes","made","undoing","truncated"]}',
  AwsSignInAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"id":{"type":["string"],"minLength":12,"maxLength":12},"name":{"type":["string"],"minLength":1,"maxLength":128}},"required":["id","name"]}',
  AwsSignInCause:
    '{"type":["string"],"enum":["cancelled","expired","notAllowed","refused","unreachable","unknownAddress","noAccess","notSaved","notRecorded"]}',
  AwsSignInGetResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"signIn":{"$ref":"AwsSignInView"}},"required":[]}',
  AwsSignInResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"signIn":{"$ref":"AwsSignInView"}},"required":["signIn"]}',
  AwsSignInStep:
    '{"type":["string"],"enum":["opening","waiting","finishing","account","role","done","failed"]}',
  AwsSignInView:
    '{"type":["object"],"additionalProperties":false,"properties":{"attempt":{"type":["integer"],"minimum":0},"step":{"$ref":"AwsSignInStep"},"url":{"type":["string"],"minLength":1,"maxLength":4096},"accounts":{"type":["array"],"items":{"$ref":"AwsSignInAccount"},"maxItems":256},"truncated":{"type":["boolean"]},"account":{"$ref":"AwsSignInAccount"},"roles":{"type":["array"],"items":{"type":["string"],"minLength":1,"maxLength":64},"maxItems":256},"profile":{"type":["string"],"minLength":1,"maxLength":128},"cause":{"$ref":"AwsSignInCause"}},"required":["attempt","step"]}',
  BoatSignInState:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["waiting","failed"]},"url":{"type":["string"],"maxLength":4096},"cause":{"type":["string"],"maxLength":64}},"required":["state"]}',
  BoatStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"type":["string"],"enum":["locked","disconnected","connected"]},"environment":{"type":["string"]},"image":{"type":["string"]},"via":{"type":["string"],"enum":["signIn","token"]},"login":{"type":["string"],"maxLength":256},"signInAvailable":{"type":["boolean"]},"signIn":{"$ref":"BoatSignInState"}},"required":["state"]}',
  BoxesDeleteResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"deleted":{"type":["boolean"]}},"required":["boxId","deleted"]}',
  BoxesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"],"const":true},"items":{"type":["array"],"items":{"$ref":"CloudBoxSummary"}},"otherMachines":{"type":["array"],"items":{"$ref":"CloudMachine"}},"unread":{"type":["array"],"items":{"$ref":"Cloud"}}},"required":["complete","items","otherMachines","unread"]}',
  BoxesRemoveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"boxId":{"type":["string"]}},"required":["requestId","boxId"]}',
  BoxesWakeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"url":{"type":["string"]}},"required":["boxId","url"]}',
  BudgetChangeResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  BudgetLimitView:
    '{"type":["object"],"additionalProperties":false,"required":["scope","period","limitMicros","spentMicros","reservedMicros","periodEndMs","revision"],"properties":{"scope":{"$ref":"BudgetScopeRef"},"period":{"$ref":"BudgetPeriod"},"limitMicros":{"$ref":"CostMicros"},"spentMicros":{"$ref":"CostMicros"},"reservedMicros":{"$ref":"CostMicros"},"periodEndMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"setBy":{"type":["string"]},"setAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  BudgetScopeRef:
    '{"type":["object"],"additionalProperties":false,"required":["kind"],"properties":{"kind":{"type":["string"],"enum":["organization","team","person"]},"id":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256}}}',
  BudgetsListResult:
    '{"type":["object"],"additionalProperties":false,"required":["revision","items"],"properties":{"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":1024,"items":{"$ref":"BudgetLimitView"}},"next":{"type":["string"],"minLength":1,"maxLength":512}}}',
  CatalogSnapshotId: '{"type":["integer"],"minimum":1,"maximum":9007199254740991}',
  Cloud: '{"type":["string"],"enum":["boat","agent37"]}',
  CloudBoxCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloudBox":{"$ref":"CloudBoxSummary"},"credential":{"type":["string"]}},"required":["cloudBox","credential"]}',
  CloudBoxRefusedFor:
    '{"type":["string"],"enum":["gone","another_machine","not_as_agreed","lost_its_label"]}',
  CloudBoxResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloudBox":{"$ref":"CloudBoxSummary"}},"required":["cloudBox"]}',
  CloudBoxState:
    '{"type":["string"],"enum":["asking","setting_up","running","stopping","sleeping","refused","removing","failed"]}',
  CloudBoxSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"boxId":{"type":["string"]},"name":{"type":["string"]},"cloud":{"$ref":"Cloud"},"machine":{"type":["string"],"minLength":1},"url":{"type":["string"],"minLength":1},"state":{"$ref":"CloudBoxState"},"mayRun":{"type":["boolean"]},"refusedFor":{"$ref":"CloudBoxRefusedFor"},"extraMachines":{"type":["array"],"items":{"type":["string"],"minLength":1}},"lostItsLabel":{"type":["boolean"]},"onAnotherAccount":{"type":["boolean"]},"createdAtMs":{"type":["integer"],"minimum":0},"updatedAtMs":{"type":["integer"],"minimum":0}},"required":["boxId","name","cloud","state","mayRun","extraMachines","lostItsLabel","onAnotherAccount","createdAtMs","updatedAtMs"]}',
  CloudChoice:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"Cloud"}},"required":["cloud"]}',
  CloudMachine:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"Cloud"},"id":{"type":["string"],"minLength":1}},"required":["cloud","id"]}',
  ComputeAccount:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"ComputeCloud"},"connected":{"type":["boolean"]},"sweepProblem":{"type":["string"],"maxLength":600},"endsMachinesItself":{"type":["boolean"]}},"required":["cloud","connected","endsMachinesItself"]}',
  ComputeAccounts:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ComputeAccount"},"maxItems":8},"complete":{"type":["boolean"],"const":true}},"required":["items","complete"]}',
  ComputeAddress:
    '{"type":["object"],"additionalProperties":false,"properties":{"machine":{"type":["integer"],"minimum":0,"maximum":63},"address":{"type":["string"]}},"required":["machine"]}',
  ComputeAddresses:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ComputeAddress"},"maxItems":64},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  ComputeCloud: '{"type":["string"],"enum":["boat","modal","lambda"]}',
  ComputeGroup:
    '{"type":["object"],"additionalProperties":false,"properties":{"group":{"type":["string"]},"ready":{"type":["boolean"]},"machines":{"type":["array"],"items":{"$ref":"ComputeMachine"}},"complete":{"type":["boolean"]}},"required":["group","ready","machines","complete"]}',
  ComputeGroupSummary:
    '{"type":["object"],"additionalProperties":false,"properties":{"group":{"type":["string"]},"machines":{"type":["integer"],"minimum":1},"ready":{"type":["boolean"]},"endsAtSeconds":{"type":["integer"],"minimum":0}},"required":["group","machines","ready","endsAtSeconds"]}',
  ComputeGroups:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ComputeGroupSummary"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  ComputeJobRead:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"ComputeJobState"},"code":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"output":{"type":["string"],"maxLength":32768},"outputBytes":{"type":["integer"],"minimum":0}},"required":["state","output","outputBytes"]}',
  ComputeJobState: '{"type":["string"],"enum":["running","ended","stopped","lost"]}',
  ComputeMachine:
    '{"type":["object"],"additionalProperties":false,"properties":{"machine":{"type":["integer"],"minimum":0,"maximum":65535},"id":{"type":["string"]},"shape":{"type":["string"]},"region":{"type":["string"]},"state":{"$ref":"ComputeMachineState"},"endsAtSeconds":{"type":["integer"],"minimum":0}},"required":["machine","id","shape","state","endsAtSeconds"]}',
  ComputeMachineState:
    '{"type":["string"],"enum":["starting","ready","stopping","broken"]}',
  ComputeOffer:
    '{"type":["object"],"additionalProperties":false,"properties":{"shape":{"type":["string"],"minLength":1},"gpu":{"type":["string"]},"gpus":{"type":["integer"],"minimum":0},"centsPerHour":{"type":["integer"],"minimum":0},"regions":{"type":["array"],"items":{"type":["string"]}}},"required":["shape","gpus"]}',
  ComputeOffers:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"ComputeOffer"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  ComputePrice:
    '{"type":["object"],"additionalProperties":false,"properties":{"cloud":{"$ref":"ComputeCloud"},"shape":{"type":["string"],"minLength":1},"gpu":{"type":["string"]},"gpus":{"type":["integer"],"minimum":0},"cpus":{"type":["integer"],"minimum":1},"memoryGib":{"type":["integer"],"minimum":1},"microsPerHour":{"type":["integer"],"minimum":1}},"required":["cloud","shape","gpus","microsPerHour"]}',
  ComputePrices:
    '{"type":["object"],"additionalProperties":false,"properties":{"checkedOn":{"type":["string"]},"items":{"type":["array"],"items":{"$ref":"ComputePrice"}},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  ComputeRunResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["integer"],"minimum":-2147483648,"maximum":2147483647},"stdout":{"type":["string"],"maxLength":32768},"stderr":{"type":["string"],"maxLength":16384},"cut":{"type":["boolean"]}},"required":["code","stdout","stderr","cut"]}',
  ComputeStopResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"stopped":{"type":["integer"],"minimum":0}},"required":["stopped"]}',
  CostMicros: '{"type":["integer"],"minimum":0,"maximum":9007199254740991}',
  DeviceDisk:
    '{"type":["object"],"additionalProperties":false,"required":["mount","totalBytes","usedBytes"],"properties":{"mount":{"type":["string"],"maxLength":128},"totalBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"usedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  DeviceMachine:
    '{"type":["object"],"additionalProperties":false,"required":["hostname","os","osVersion","arch","cpus","cpuPermille","memoryTotalBytes","memoryUsedBytes","diskTotalBytes","diskUsedBytes"],"properties":{"hostname":{"type":["string"],"maxLength":128},"os":{"type":["string"],"maxLength":128},"osVersion":{"type":["string"],"maxLength":128},"arch":{"type":["string"],"maxLength":128},"cpus":{"type":["integer"],"minimum":0,"maximum":4294967295},"cpuPermille":{"type":["integer"],"minimum":0,"maximum":1000},"memoryTotalBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"memoryUsedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"diskTotalBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"diskUsedBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"disks":{"type":["array"],"items":{"$ref":"DeviceDisk"},"maxItems":16}}}',
  FolderCall:
    '{"type":["object"],"additionalProperties":false,"properties":{"callId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"action":{"$ref":"FolderCallAction"},"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"why":{"type":["string"],"minLength":1,"maxLength":500,"x-utf8MaxBytes":2000},"after":{"type":["string"],"maxLength":4096,"x-utf8MaxBytes":4096},"offset":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"version":{"type":["string"],"maxLength":256,"x-utf8MaxBytes":256},"content":{"type":["string"],"maxLength":49152,"x-utf8MaxBytes":49152},"oldText":{"type":["string"],"maxLength":49152,"x-utf8MaxBytes":49152},"newText":{"type":["string"],"maxLength":49152,"x-utf8MaxBytes":49152}},"required":["callId","sessionId","action","path"]}',
  FolderCallAction: '{"type":["string"],"enum":["ask","list","read","write","edit"]}',
  FolderCallsTakeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"call":{"anyOf":[{"$ref":"FolderCall"},{"type":["null"]}]},"endedCallIds":{"type":["array"],"maxItems":500,"items":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"}},"atWork":{"type":["boolean"]}},"required":["call","endedCallIds","atWork"]}',
  GatewayEpoch:
    '{"type":["string"],"pattern":"^[0-9a-f]{32}$","minLength":32,"maxLength":32,"x-utf8MaxBytes":32}',
  Handover:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"side":{"$ref":"HandoverSide"},"stage":{"$ref":"HandoverStage"},"username":{"type":["string"],"minLength":1,"maxLength":64},"trouble":{"type":["string","null"],"minLength":1,"maxLength":2000},"told":{"type":["string","null"],"minLength":1,"maxLength":2000}},"required":["sessionId","side","stage","username","trouble","told"]}',
  HandoverAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"invitationId":{"type":["string"],"minLength":43,"maxLength":43,"pattern":"^invitation_[0-9a-f]{32}$"},"username":{"type":["string"],"minLength":1,"maxLength":64},"title":{"type":["string","null"],"minLength":1,"maxLength":512},"bytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"askedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["invitationId","username","title","bytes","askedAtMs"]}',
  HandoverAskList:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"HandoverAsk"},"maxItems":100},"complete":{"type":["boolean"]},"trouble":{"type":["string","null"],"minLength":1,"maxLength":2000}},"required":["items","complete","trouble"]}',
  HandoverList:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"Handover"},"maxItems":500},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  HandoverResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"handover":{"anyOf":[{"$ref":"Handover"},{"type":["null"]}]},"stays":{"type":["string","null"],"minLength":1,"maxLength":2000}},"required":["handover","stays"]}',
  HandoverSide: '{"type":["string"],"enum":["given","received"]}',
  HandoverStage:
    '{"type":["string"],"enum":["asked","theirs","returning","arriving","here","over"]}',
  HandoversChanged: '{"type":["object"],"additionalProperties":false,"properties":{}}',
  LiveFeed:
    '{"type":["object"],"additionalProperties":false,"properties":{"ticket":{"type":["string"],"minLength":1,"maxLength":64}},"required":["ticket"]}',
  MachineEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":1020},"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"kind":{"$ref":"MachineEntryKind"},"repository":{"type":["boolean"]},"changedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["name","path","kind","repository"]}',
  MachineEntryKind: '{"type":["string"],"enum":["folder","file"]}',
  MachineFoldersListPlacesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":4,"items":{"$ref":"MachinePlace"}}},"required":["items"]}',
  MachineFoldersListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"items":{"type":["array"],"maxItems":500,"items":{"$ref":"MachineEntry"}},"next":{"type":["string"],"minLength":1,"maxLength":2048}},"required":["path","items"]}',
  MachineFoldersSearchResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":60,"items":{"$ref":"MachineEntry"}},"truncated":{"type":["boolean"]}},"required":["items","truncated"]}',
  MachinePlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"MachinePlaceKind"},"name":{"type":["string"],"minLength":1,"maxLength":255,"x-utf8MaxBytes":1020},"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096}},"required":["kind","name","path"]}',
  MachinePlaceKind:
    '{"type":["string"],"enum":["home","desktop","documents","downloads"]}',
  MachinesGetOverviewResult:
    '{"type":["object"],"additionalProperties":false,"required":[],"properties":{"hub":{"$ref":"DeviceMachine"},"listening":{"type":["string"],"maxLength":64}}}',
  MessageAddress:
    '{"type":["object"],"additionalProperties":false,"properties":{"address":{"type":["string"],"maxLength":320},"label":{"type":["string"],"maxLength":128}},"required":["address"]}',
  MessageContact:
    '{"type":["object"],"additionalProperties":false,"properties":{"names":{"type":["array"],"items":{"type":["string"],"maxLength":512},"maxItems":5},"complete":{"type":["boolean"]},"picture":{"$ref":"MessagePicture"}},"required":["names","complete"]}',
  MessageEntries:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"MessageEntry"},"maxItems":200},"next":{"type":["string"],"maxLength":128}},"required":["items"]}',
  MessageEntry:
    '{"type":["object"],"additionalProperties":false,"properties":{"messageId":{"type":["string"],"maxLength":128},"talkId":{"type":["string"],"maxLength":512},"talkName":{"type":["string"],"maxLength":1024},"fromMe":{"type":["boolean"]},"from":{"$ref":"MessageMember"},"at":{"$ref":"MessageMoment"},"text":{"type":["string"],"maxLength":65536},"unread":{"type":["boolean"]},"reaction":{"$ref":"MessageReaction"},"files":{"type":["array"],"items":{"$ref":"MessageFile"},"maxItems":50},"moreFiles":{"type":["integer"],"minimum":1,"maximum":9007199254740991},"cut":{"type":["boolean"],"const":true}},"required":["messageId","talkId","talkName","fromMe","at","text","unread","files"]}',
  MessageFile:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"maxLength":1024},"path":{"type":["string"],"maxLength":4096}},"required":["name"]}',
  MessageMember:
    '{"type":["object"],"additionalProperties":false,"properties":{"address":{"type":["string"],"maxLength":320},"name":{"type":["string"],"maxLength":512}},"required":["address"]}',
  MessageMoment:
    '{"type":["object"],"additionalProperties":false,"properties":{"unixMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"here":{"type":["string"],"maxLength":32}},"required":["unixMs","here"]}',
  MessageOutcome: '{"type":["string"],"enum":["sent","unknown"]}',
  MessagePeople:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"MessagePerson"},"maxItems":200},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  MessagePerson:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"maxLength":512},"addresses":{"type":["array"],"items":{"$ref":"MessageAddress"},"maxItems":50},"last":{"$ref":"MessageMoment"},"moreAddresses":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["name","addresses"]}',
  MessagePicture:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"MessagePictureKind"},"data":{"type":["string"],"maxLength":349528}},"required":["kind","data"]}',
  MessagePictureKind: '{"type":["string"],"enum":["jpeg","png"]}',
  MessageReaction:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"MessageReactionKind"},"emoji":{"type":["string"],"maxLength":64},"to":{"type":["string"],"maxLength":128}},"required":["kind","to"]}',
  MessageReactionKind:
    '{"type":["string"],"enum":["loved","liked","disliked","laughed","emphasized","questioned","other"]}',
  MessageSent:
    '{"type":["object"],"additionalProperties":false,"properties":{"outcome":{"$ref":"MessageOutcome"},"text":{"type":["string"],"minLength":1,"maxLength":4000,"x-utf8MaxBytes":16000}},"required":["outcome","text"]}',
  MessageTalk:
    '{"type":["object"],"additionalProperties":false,"properties":{"talkId":{"type":["string"],"maxLength":512},"name":{"type":["string"],"maxLength":1024},"group":{"type":["boolean"]},"people":{"type":["array"],"items":{"$ref":"MessageMember"},"maxItems":50},"unread":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"last":{"$ref":"MessageMoment"},"newest":{"$ref":"MessageEntry"},"morePeople":{"type":["integer"],"minimum":1,"maximum":9007199254740991}},"required":["talkId","name","group","people","unread"]}',
  MessageTalks:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"MessageTalk"},"maxItems":200},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  MessagesAccess:
    '{"type":["object"],"additionalProperties":false,"properties":{"missing":{"$ref":"MessagesMissing"},"program":{"type":["string"],"maxLength":4096}},"required":[]}',
  MessagesMissing: '{"type":["string"],"enum":["mac","full_disk_access","messages"]}',
  ModelAccountChangeResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"applied":{"type":["boolean"]},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","applied","revision"]}',
  ModelAccountView:
    '{"type":["object"],"additionalProperties":false,"properties":{"groupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"revision":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"items":{"type":["array"],"maxItems":2,"uniqueItems":true,"items":{"$ref":"ModelProviderName"}},"fallsBackToOrganization":{"type":["boolean"]}},"required":["groupId","revision","items","fallsBackToOrganization"]}',
  ModelProviderName: '{"type":["string"],"enum":["anthropic","openai"]}',
  ModelUsageOutcome:
    '{"type":["string"],"enum":["settled","forfeit","refused_budget","refused_key_removed","provider_refused"]}',
  ModelUsageRow:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["string"],"minLength":36,"maxLength":36},"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"turnId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"runEpoch":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"storeIncarnation":{"type":["string"],"minLength":36,"maxLength":36},"providerRequestId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"owningGroupId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"initiatorId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"originKind":{"type":["string"],"enum":["person","grant","agent","resumed","continued","event","autoPick","decisionHelper","plugin","internal"]},"payerKind":{"type":["string"],"enum":["team","organization"]},"payerId":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"payerFallback":{"type":["boolean"]},"provider":{"$ref":"ModelProviderName"},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"usage":{"$ref":"ModelUsageTokens"},"costMicros":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reservedMicros":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"priceVersion":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"outcome":{"$ref":"ModelUsageOutcome"},"admittedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"settledAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["requestId","sessionId","turnId","runEpoch","storeIncarnation","owningGroupId","initiatorId","originKind","payerKind","payerId","payerFallback","provider","costMicros","reservedMicros","priceVersion","outcome","admittedAtMs"]}',
  ModelUsageTokens:
    '{"type":["object"],"additionalProperties":false,"properties":{"uncachedInput":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"output":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reasoning":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheRead":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheWrite5m":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheWrite30m":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheWrite1h":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"cacheWrite12h":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"unsplitInput":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"unsplitCeiling":{"type":["string"],"enum":["uncached","cacheWrite5m","cacheWrite30m","cacheWrite1h","cacheWrite12h"]},"serverToolUses":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["uncachedInput","output","reasoning","cacheRead","cacheWrite5m","cacheWrite30m","cacheWrite1h","cacheWrite12h","unsplitInput","serverToolUses"]}',
  NativeHooksAgent: '{"type":["string"],"enum":["claude","codex"]}',
  PairingAccountDevices: '{"type":["string"],"enum":["ask","always"]}',
  PairingActivationStop: '{"type":["string"],"enum":["retryable","permanent"]}',
  PairingInitiator:
    '{"type":["object"],"additionalProperties":false,"properties":{"kind":{"$ref":"PairingInitiatorKind"},"principalId":{"type":["string"],"minLength":1,"maxLength":256},"deviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32}},"required":["kind"]}',
  PairingInitiatorKind:
    '{"type":["string"],"enum":["local_operator","principal","device","system"]}',
  PairingIntroduction:
    '{"type":["object"],"additionalProperties":false,"required":["source","deviceName","platform","phoneKey"],"properties":{"source":{"type":["string"],"const":"nessaCloud"},"deviceName":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"platform":{"type":["string"],"enum":["ios"]},"phoneKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32}}}',
  PairingLinkingApply: '{"type":["string"],"enum":["unchanged","started","restarting"]}',
  PairingOwnerPhase:
    '{"type":["string"],"enum":["available","claimed","approved","staging","active","terminal"]}',
  PairingOwnerStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"samePerson":{"type":["boolean"]},"invitationId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":16,"minItems":16},"consentId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":16,"minItems":16},"generation":{"type":["integer"],"minimum":1},"class":{"type":["string"],"minLength":1,"maxLength":64},"grant":{"$ref":"ProductGrant"},"createdAtMs":{"type":["integer"],"minimum":0},"expiresAtMs":{"type":["integer"],"minimum":0},"phase":{"$ref":"PairingOwnerPhase"},"claimedDeviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiver":{"$ref":"PairingReceiver"},"terminal":{"$ref":"PairingTerminal"},"cleanupPending":{"type":["boolean"]},"introduction":{"$ref":"PairingIntroduction"}},"required":["invitationId","consentId","generation","class","grant","createdAtMs","expiresAtMs","phase","cleanupPending"]}',
  PairingReceiver:
    '{"type":["object"],"additionalProperties":false,"properties":{"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"accessEpoch":{"type":["integer"],"minimum":1}},"required":["receiverId","accessEpoch"]}',
  PairingTerminal:
    '{"type":["object"],"additionalProperties":false,"properties":{"cause":{"$ref":"PairingTerminalCause"},"initiator":{"$ref":"PairingInitiator"}},"required":["cause","initiator"]}',
  PairingTerminalCause:
    '{"type":["string"],"enum":["credential_revoked","denied","cancelled","expired","restarted","signed_out"]}',
  PairingTunnelMode: '{"type":["string"],"enum":["quick","named"]}',
  PairingTunnelStatus: '{"type":["string"],"enum":["off","starting","ready","failed"]}',
  PairingWaiting:
    '{"type":["object"],"additionalProperties":false,"required":["items"],"properties":{"items":{"type":["array"],"maxItems":4,"items":{"$ref":"PairingOwnerStatus"}}}}',
  PairingsApproveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"status":{"$ref":"PairingOwnerStatus"},"activationStopped":{"$ref":"PairingActivationStop"}},"required":["status"]}',
  PairingsCreateResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"maxLength":9,"minLength":9},"status":{"$ref":"PairingOwnerStatus"}},"required":["code","status"]}',
  PairingsGetAccountDevicesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"allow":{"$ref":"PairingAccountDevices"}},"required":["allow"]}',
  PairingsGetTunnelResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"mode":{"$ref":"PairingTunnelMode"},"hostname":{"type":["string"],"maxLength":270},"hasToken":{"type":["boolean"]},"ingress":{"type":["string"],"maxLength":64},"status":{"$ref":"PairingTunnelStatus"},"address":{"type":["string"],"maxLength":270},"failure":{"type":["string"],"maxLength":32},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255}},"required":["enabled","mode","hasToken","ingress","status"]}',
  PairingsListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"complete":{"type":["boolean"],"const":true},"items":{"type":["array"],"items":{"$ref":"PairingOwnerStatus"}}},"required":["complete","items"]}',
  PairingsSetAccountDevicesResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"allow":{"$ref":"PairingAccountDevices"}},"required":["allow"]}',
  PairingsSetLinkingResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"applies":{"$ref":"PairingLinkingApply"}},"required":["enabled","applies"]}',
  PairingsSetTunnelResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"enabled":{"type":["boolean"]},"mode":{"$ref":"PairingTunnelMode"},"applies":{"$ref":"PairingLinkingApply"}},"required":["enabled","mode","applies"]}',
  PeerGateway:
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"phase":{"$ref":"PeerPhase"},"address":{"type":["string"],"minLength":1,"maxLength":64},"relay":{"type":["string"],"minLength":3,"maxLength":255,"x-utf8MaxBytes":255},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiverId":{"type":["string"],"minLength":1,"maxLength":256},"sync":{"$ref":"PeerSync"}},"required":["peerKey","phase"]}',
  PeerGatewaysListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"PeerGateway"},"maxItems":64}},"required":["items"]}',
  PeerGatewaysSetCopiedResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"peerKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"maxItems":32,"minItems":32},"sessions":{"type":["array"],"items":{"type":["string"],"minLength":36,"maxLength":36},"minItems":0,"maxItems":256},"keepBytes":{"type":["integer"],"minimum":1048576,"maximum":268435456},"replicaReset":{"type":["boolean"]}},"required":["peerKey","sessions","keepBytes","replicaReset"]}',
  PeerPhase: '{"type":["string"],"enum":["pending","active","revoked","unreadable"]}',
  PeerSync:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"PeerSyncState"},"lastSyncedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sessions":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state"]}',
  PeerSyncState:
    '{"type":["string"],"enum":["waiting","synced","syncing","unreachable","away","failed","quota"]}',
  PhoneAuthorizationStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"original":{"$ref":"PhoneOriginal"},"originalDigest":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32},"invitationId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"consentId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"generation":{"type":["integer"],"minimum":1},"createdAtMs":{"type":["integer"],"minimum":0},"expiresAtMs":{"type":["integer"],"minimum":0},"phase":{"$ref":"PairingOwnerPhase"},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"receiver":{"$ref":"PairingReceiver"},"terminal":{"$ref":"PairingTerminal"},"cleanupPending":{"type":["boolean"]},"activationStopped":{"$ref":"PairingActivationStop"}},"required":["original","originalDigest","invitationId","consentId","generation","createdAtMs","expiresAtMs","phase","cleanupPending"]}',
  PhoneConsent:
    '{"type":["object"],"additionalProperties":false,"properties":{"class":{"type":["string"],"minLength":1,"maxLength":64},"grants":{"type":["array"],"items":{"$ref":"ProductGrant"},"minItems":1,"maxItems":64}},"required":["class","grants"]}',
  PhoneDiscovery:
    '{"type":["object"],"additionalProperties":false,"properties":{"source":{"$ref":"PhoneOwnerSource"},"nativeEndpoint":{"type":["string"],"minLength":1,"maxLength":256},"gatewayKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":44,"maxItems":44},"consent":{"$ref":"PhoneConsent"}},"required":["source","nativeEndpoint","gatewayKey","consent"]}',
  PhoneOriginal:
    '{"type":["object"],"additionalProperties":false,"properties":{"requestId":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":16,"maxItems":16},"discovery":{"$ref":"PhoneDiscovery"},"deviceKey":{"type":["array"],"items":{"type":["integer"],"minimum":0,"maximum":255},"minItems":32,"maxItems":32}},"required":["requestId","discovery","deviceKey"]}',
  PhoneOwnerSource:
    '{"type":["object"],"additionalProperties":false,"properties":{"ownerId":{"type":["string"],"minLength":1,"maxLength":256},"organizationId":{"type":["string"],"minLength":1,"maxLength":256},"membershipId":{"type":["string"],"minLength":1,"maxLength":256},"audience":{"type":["string"],"minLength":1,"maxLength":256},"credentialId":{"type":["string"],"minLength":1,"maxLength":256},"resourceId":{"type":["string"],"minLength":1,"maxLength":256}},"required":["ownerId","organizationId","membershipId","audience","credentialId","resourceId"]}',
  RemoteGateway:
    '{"type":["object"],"additionalProperties":false,"properties":{"remoteGatewayId":{"type":["string"],"minLength":1,"maxLength":64},"sshAlias":{"type":["string"],"minLength":1,"maxLength":255,"pattern":"^[A-Za-z0-9._@:][A-Za-z0-9._@:-]*$"},"gatewayId":{"type":["string"],"minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9._:-]+$"},"buildVersion":{"type":["string"],"minLength":1,"maxLength":128},"localPort":{"type":["integer"],"minimum":1,"maximum":65535},"addedAtSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["remoteGatewayId","sshAlias","gatewayId","buildVersion","localPort","addedAtSeconds"]}',
  RemoteGatewaysChanged:
    '{"type":["object"],"additionalProperties":false,"properties":{}}',
  RemoteGatewaysGetCredentialResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"remoteGatewayId":{"type":["string"],"minLength":1,"maxLength":64},"credential":{"type":["string"],"minLength":1,"maxLength":16384}},"required":["remoteGatewayId","credential"]}',
  RemoteGatewaysListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"RemoteGateway"},"maxItems":64}},"required":["items"]}',
  Secret:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"minLength":1,"maxLength":64,"pattern":"^[A-Z][A-Z0-9_]*$"},"service":{"type":["string"],"minLength":1,"maxLength":64,"x-utf8MaxBytes":64},"lastFour":{"type":["string"],"minLength":4,"maxLength":4},"keptIn":{"type":["string"],"enum":["memory","vault"]},"endsAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"inSession":{"type":["boolean"]}},"required":["name","lastFour","keptIn"]}',
  Secrets:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":128,"items":{"$ref":"Secret"}},"vaultLocked":{"type":["boolean"]}},"required":["items","vaultLocked"]}',
  SessionCard:
    '{"type":["object"],"additionalProperties":false,"properties":{"agent":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"model":{"type":["string"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"approvalMode":{"$ref":"ApprovalMode"}},"required":["agent","model","approvalMode"]}',
  SessionCopiesPackResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"card":{"$ref":"SessionCard"}},"required":["card"]}',
  SessionCopy:
    '{"type":["object"],"additionalProperties":false,"properties":{"stands":{"$ref":"SessionCopyStands"},"trip":{"type":["integer","null"],"minimum":1,"maximum":4294967295},"agents":{"type":["array","null"],"items":{"type":["string"],"minLength":1,"maxLength":32,"x-utf8MaxBytes":32},"maxItems":64}},"required":["stands","trip","agents"]}',
  SessionCopyStands: '{"type":["string"],"enum":["none","held","open"]}',
  SessionFolderAsk:
    '{"type":["object"],"additionalProperties":false,"properties":{"askId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"path":{"type":["string"],"minLength":1,"maxLength":4096,"x-utf8MaxBytes":4096},"why":{"type":["string"],"minLength":1,"maxLength":500,"x-utf8MaxBytes":2000}},"required":["askId","path","why"]}',
  SessionPlace:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"work":{"$ref":"SessionWork"},"boxId":{"type":["string","null"],"minLength":1,"maxLength":256,"x-utf8MaxBytes":256},"trouble":{"type":["string","null"],"minLength":1,"maxLength":2000},"told":{"type":["string","null"],"minLength":1,"maxLength":2000},"folderAsk":{"anyOf":[{"$ref":"SessionFolderAsk"},{"type":["null"]}]}},"required":["sessionId","work","boxId","trouble","told","folderAsk"]}',
  SessionPlaceList:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"SessionPlace"},"maxItems":500},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  SessionPlacesMoveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"place":{"anyOf":[{"$ref":"SessionPlace"},{"type":["null"]}]},"stays":{"type":["string","null"],"minLength":1,"maxLength":2000}},"required":["place","stays"]}',
  SessionWork: '{"type":["string"],"enum":["here","going","there","returning"]}',
  Simulator:
    '{"type":["object"],"additionalProperties":false,"properties":{"simulatorId":{"type":["string"],"minLength":36,"maxLength":36,"pattern":"^[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}$"},"name":{"type":["string"],"maxLength":1024},"system":{"type":["string"],"maxLength":64},"power":{"$ref":"SimulatorPower"},"model":{"$ref":"SimulatorModel"}},"required":["simulatorId","name","system","power"]}',
  SimulatorAppearance: '{"type":["string"],"enum":["light","dark"]}',
  SimulatorElement:
    '{"type":["object"],"additionalProperties":false,"properties":{"elementId":{"type":["string"],"minLength":1,"maxLength":64},"role":{"type":["string"],"maxLength":256},"label":{"type":["string"],"maxLength":2048},"value":{"type":["string"],"maxLength":2048},"enabled":{"type":["boolean"]},"x":{"type":["integer"],"minimum":0,"maximum":10000},"y":{"type":["integer"],"minimum":0,"maximum":10000},"width":{"type":["integer"],"minimum":0,"maximum":10000},"height":{"type":["integer"],"minimum":0,"maximum":10000}},"required":["elementId","role","enabled","x","y","width","height"]}',
  SimulatorLook:
    '{"type":["object"],"additionalProperties":false,"properties":{"appearance":{"$ref":"SimulatorAppearance"},"textSize":{"$ref":"SimulatorTextSize"}},"required":[]}',
  SimulatorModel:
    '{"type":["object"],"additionalProperties":false,"properties":{"name":{"type":["string"],"maxLength":1024},"width":{"type":["integer"],"minimum":1,"maximum":20000},"height":{"type":["integer"],"minimum":1,"maximum":20000},"folds":{"type":["boolean"]}},"required":["name","width","height","folds"]}',
  SimulatorPicture:
    '{"type":["object"],"additionalProperties":false,"properties":{"mediaType":{"type":["string"],"enum":["image/jpeg"]},"data":{"type":["string"],"minLength":1,"maxLength":65536}},"required":["mediaType","data"]}',
  SimulatorPower: '{"type":["string"],"enum":["off","starting","on","stopping"]}',
  SimulatorScreen:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"SimulatorElement"},"maxItems":2000},"complete":{"type":["boolean"]}},"required":["items","complete"]}',
  SimulatorSpot:
    '{"type":["object"],"additionalProperties":false,"properties":{"x":{"type":["integer"],"minimum":0,"maximum":10000},"y":{"type":["integer"],"minimum":0,"maximum":10000}},"required":["x","y"]}',
  SimulatorTextSize:
    '{"type":["string"],"enum":["extra_small","small","medium","large","extra_large","extra_extra_large","extra_extra_extra_large","accessibility_medium","accessibility_large","accessibility_extra_large","accessibility_extra_extra_large","accessibility_extra_extra_extra_large"]}',
  Simulators:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"items":{"$ref":"Simulator"},"maxItems":200},"complete":{"type":["boolean"]},"missing":{"$ref":"SimulatorsMissing"},"install":{"$ref":"SimulatorsInstall"},"freeMegabytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["items","complete"]}',
  SimulatorsInstall:
    '{"type":["object"],"additionalProperties":false,"properties":{"part":{"$ref":"SimulatorsPart"},"percent":{"type":["integer"],"minimum":0,"maximum":100},"failed":{"type":["string"],"maxLength":2400}},"required":["part"]}',
  SimulatorsMissing:
    '{"type":["string"],"enum":["mac","silicon","macos","xcode","xcode_opened","system","phone","node","helper"]}',
  SimulatorsPart: '{"type":["string"],"enum":["system","phone","helper"]}',
  UsageGetSummaryResult:
    '{"type":["object"],"additionalProperties":false,"required":["from","to","asOfMs","reconciledThrough","rows","total"],"properties":{"from":{"type":["string"]},"to":{"type":["string"]},"asOfMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"reconciledThrough":{"type":["string","null"]},"unattributedMicros":{"$ref":"CostMicros"},"rows":{"type":["array"],"maxItems":1000,"items":{"$ref":"UsageRow"}},"total":{"$ref":"UsageRow"},"next":{"type":["string"],"minLength":1,"maxLength":512}}}',
  UsageListModelRequestsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"maxItems":500,"items":{"$ref":"ModelUsageRow"}},"next":{"type":["string"],"maxLength":512}},"required":["items"]}',
  UsageRow:
    '{"type":["object"],"additionalProperties":false,"required":["subject","costMicros","requests","turns","sessionsActive","sessionsCreated","issuesCreated","issuesClosed"],"properties":{"subject":{"$ref":"BudgetScopeRef"},"costMicros":{"$ref":"CostMicros"},"requests":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"turns":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sessionsActive":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"sessionsCreated":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"issuesCreated":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"issuesClosed":{"type":["integer"],"minimum":0,"maximum":9007199254740991}}}',
  VaultPassphraseChangeState: '{"type":["string"],"enum":["locked"]}',
  VaultPassphraseChangeStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"VaultPassphraseChangeState"}},"required":["state"]}',
  VaultRecoveryCode:
    '{"type":["object"],"additionalProperties":false,"properties":{"code":{"type":["string"],"minLength":1,"maxLength":256}},"required":["code"]}',
  VaultState: '{"type":["string"],"enum":["unconfigured","locked","unlocked"]}',
  VaultStatus:
    '{"type":["object"],"additionalProperties":false,"properties":{"state":{"$ref":"VaultState"},"shortPassword":{"type":["boolean"]},"retryAfterSeconds":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"recoveryCodeSetAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["state","shortPassword","retryAfterSeconds"]}',
  Worktree:
    '{"type":["object"],"additionalProperties":false,"properties":{"sessionId":{"type":["string"],"pattern":"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"},"project":{"type":["string"],"minLength":1,"maxLength":4096},"branch":{"type":["string"],"minLength":1,"maxLength":1024},"folder":{"type":["string"],"minLength":1,"maxLength":4096},"stands":{"$ref":"WorktreeStands"},"removedAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"goesAtMs":{"type":["integer"],"minimum":0,"maximum":9007199254740991}},"required":["sessionId","project","branch","folder","stands"]}',
  WorktreeContents:
    '{"type":["object"],"additionalProperties":false,"properties":{"freesBytes":{"type":["integer"],"minimum":0,"maximum":9007199254740991},"heldBy":{"$ref":"WorktreeHeldBy"}},"required":[]}',
  WorktreeHeldBy:
    '{"type":["string"],"enum":["other_repository","git_at_work","hidden_changes","not_whole"]}',
  WorktreeRemoval:
    '{"type":["string"],"enum":["done","not_kept","other_repository","git_at_work","hidden_changes","not_whole"]}',
  WorktreeRestoral:
    '{"type":["string"],"enum":["done","not_removed","no_project","folder_taken"]}',
  WorktreeSettings:
    '{"type":["object"],"additionalProperties":false,"properties":{"shareDiskSpace":{"type":["boolean"]},"clearOldWorktrees":{"type":["boolean"]}},"required":["shareDiskSpace","clearOldWorktrees"]}',
  WorktreeSetup:
    '{"type":["object"],"additionalProperties":false,"properties":{"folder":{"type":["string"],"minLength":1,"maxLength":4096},"commands":{"type":["array"],"minItems":1,"maxItems":8,"items":{"type":["string"],"minLength":1,"maxLength":1000,"x-utf8MaxBytes":1000}},"isOn":{"type":["boolean"]}},"required":["folder","commands","isOn"]}',
  WorktreeStands: '{"type":["string"],"enum":["used","kept","removed"]}',
  WorktreesListResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"minItems":0,"maxItems":1000,"items":{"$ref":"Worktree"}},"truncated":{"type":["boolean"]}},"required":["items","truncated"]}',
  WorktreesListSetupsResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"items":{"type":["array"],"minItems":0,"maxItems":1000,"items":{"$ref":"WorktreeSetup"}},"truncated":{"type":["boolean"]}},"required":["items","truncated"]}',
  WorktreesRemoveResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"outcome":{"$ref":"WorktreeRemoval"}},"required":["outcome"]}',
  WorktreesRestoreResult:
    '{"type":["object"],"additionalProperties":false,"properties":{"outcome":{"$ref":"WorktreeRestoral"}},"required":["outcome"]}',
}
export const areaEventPayloads: Readonly<Record<string, readonly string[] | null>> = {
  "pairings.waitingChanged": ["PairingWaiting"],
  "remoteGateways.listChanged": ["RemoteGatewaysChanged"],
  "handovers.listChanged": ["HandoversChanged"],
}
export const areaMethodResults: Readonly<Record<string, readonly string[]>> = {
  "agentAccounts.list": ["AgentAccountsListResult"],
  "agentAccounts.add": ["AgentAccount"],
  "agentAccounts.rename": ["AgentAccount"],
  "agentAccounts.setDefault": ["EmptyResult"],
  "agentAccounts.setKey": ["AgentAccount"],
  "agentAccounts.delete": ["AgentAccount"],
  "agentAccounts.getSignInCommand": ["AgentAccountsGetSignInCommandResult"],
  "awayKeys.list": ["AwayKeys"],
  "awayKeys.set": ["AwayKeys"],
  "awayKeys.delete": ["AwayKeys"],
  "awayKeys.lend": ["EmptyResult"],
  "sessionCopies.get": ["SessionCopy"],
  "sessionCopies.add": ["EmptyResult"],
  "sessionCopies.open": ["EmptyResult"],
  "sessionCopies.close": ["EmptyResult"],
  "sessionCopies.pack": ["SessionCopiesPackResult"],
  "sessionCopies.delete": ["EmptyResult"],
  "folderCalls.take": ["FolderCallsTakeResult"],
  "folderCalls.answer": ["EmptyResult"],
  "sessionPlaces.list": ["SessionPlaceList"],
  "sessionPlaces.move": ["SessionPlacesMoveResult"],
  "handovers.list": ["HandoverList"],
  "handovers.listAsks": ["HandoverAskList"],
  "handovers.start": ["HandoverResult"],
  "handovers.accept": ["HandoverResult"],
  "handovers.decline": ["HandoverResult"],
  "handovers.end": ["HandoverResult"],
  "agents.list": ["AgentsListResult"],
  "agents.listDetails": ["AgentsListDetailsResult"],
  "agents.applyLaunchSources": ["AgentsApplyLaunchSourcesResult"],
  "agents.setLaunchSource": ["AgentsSetLaunchSourceResult"],
  "agents.setNativeHooks": ["AgentsSetNativeHooksResult"],
  "agents.follow": ["EmptyResult"],
  "agents.listRuntimes": ["AgentsListRuntimesResult"],
  "agents.checkRuntimes": ["AgentsCheckRuntimesResult"],
  "agents.updateRuntimes": ["AgentsUpdateRuntimesResult"],
  "agents.setExecutablePath": ["AgentsSetExecutablePathResult"],
  "agents.setEnabled": ["AgentsSetEnabledResult"],
  "phones.getEndpoint": ["PhoneDiscovery"],
  "phones.authorize": ["PhoneAuthorizationStatus"],
  "phones.getAuthorization": ["PhoneAuthorizationStatus"],
  "phoneAlerts.set": ["EmptyResult"],
  "phoneAlerts.remove": ["EmptyResult"],
  "pairings.create": ["PairingsCreateResult"],
  "pairings.list": ["PairingsListResult"],
  "pairings.get": ["PairingOwnerStatus"],
  "pairings.approve": ["PairingsApproveResult"],
  "pairings.deny": ["PairingOwnerStatus"],
  "pairings.cancel": ["PairingOwnerStatus"],
  "pairings.setLinking": ["PairingsSetLinkingResult"],
  "pairings.setTunnel": ["PairingsSetTunnelResult"],
  "pairings.getTunnel": ["PairingsGetTunnelResult"],
  "pairings.getAccountDevices": ["PairingsGetAccountDevicesResult"],
  "pairings.setAccountDevices": ["PairingsSetAccountDevicesResult"],
  "machines.getOverview": ["MachinesGetOverviewResult"],
  "peerGateways.add": ["PeerGateway"],
  "peerGateways.list": ["PeerGatewaysListResult"],
  "peerGateways.remove": ["PeerGateway"],
  "peerGateways.setRelay": ["PeerGateway"],
  "peerGateways.setCopied": ["PeerGatewaysSetCopiedResult"],
  "remoteGateways.list": ["RemoteGatewaysListResult"],
  "remoteGateways.add": ["RemoteGateway"],
  "remoteGateways.remove": ["RemoteGateway"],
  "remoteGateways.getCredential": ["RemoteGatewaysGetCredentialResult"],
  "secrets.list": ["Secrets"],
  "secrets.set": ["Secrets"],
  "secrets.lend": ["Secrets"],
  "secrets.replace": ["Secrets"],
  "secrets.revoke": ["Secrets"],
  "secrets.delete": ["Secrets"],
  "vault.getStatus": ["VaultStatus"],
  "vault.create": ["VaultStatus"],
  "vault.unlock": ["VaultStatus"],
  "vault.setPassphrase": ["VaultPassphraseChangeStatus"],
  "vault.createRecoveryCode": ["VaultRecoveryCode"],
  "vault.confirmRecoveryCode": ["VaultStatus"],
  "vault.unlockWithRecoveryCode": ["VaultStatus"],
  "vault.lock": ["VaultStatus"],
  "boat.getStatus": ["BoatStatus"],
  "boat.connect": ["BoatStatus"],
  "boat.signIn": ["BoatStatus"],
  "boat.cancelSignIn": ["BoatStatus"],
  "boat.disconnect": ["BoatStatus"],
  "agent37.getStatus": ["Agent37Status"],
  "agent37.connect": ["Agent37Status"],
  "agent37.disconnect": ["Agent37Status"],
  "boxes.getProvider": ["CloudChoice"],
  "boxes.setProvider": ["CloudChoice"],
  "worktrees.getSettings": ["WorktreeSettings"],
  "worktrees.setSettings": ["WorktreeSettings"],
  "worktrees.listSetups": ["WorktreesListSetupsResult"],
  "worktrees.setSetup": ["WorktreeSetup"],
  "worktrees.list": ["WorktreesListResult"],
  "worktrees.getContents": ["WorktreeContents"],
  "worktrees.remove": ["WorktreesRemoveResult"],
  "worktrees.restore": ["WorktreesRestoreResult"],
  "machineFolders.listPlaces": ["MachineFoldersListPlacesResult"],
  "machineFolders.list": ["MachineFoldersListResult"],
  "machineFolders.search": ["MachineFoldersSearchResult"],
  "machineFolders.create": ["MachineEntry"],
  "awsSetup.listProfiles": ["AwsSetupListProfilesResult"],
  "awsSetup.begin": ["AwsSetupResult"],
  "awsSetup.get": ["AwsSetupGetResult"],
  "awsSetup.plan": ["AwsSetupResult"],
  "awsSetup.goBack": ["AwsSetupResult"],
  "awsSetup.approve": ["AwsSetupResult"],
  "awsSetup.delete": ["AwsSetupResult"],
  "awsSetup.retry": ["AwsSetupResult"],
  "awsSetup.close": ["EmptyResult"],
  "awsSetup.getGateway": ["AwsSetupGetGatewayResult"],
  "awsSetup.getTemplate": ["AwsSetupGetTemplateResult"],
  "awsSignIn.begin": ["AwsSignInResult"],
  "awsSignIn.renew": ["AwsSignInResult"],
  "awsSignIn.get": ["AwsSignInGetResult"],
  "awsSignIn.answer": ["AwsSignInResult"],
  "awsSignIn.cancel": ["AwsSignInResult"],
  "boxes.list": ["BoxesListResult"],
  "boxes.create": ["CloudBoxCreateResult"],
  "boxes.ensure": ["CloudBoxCreateResult"],
  "boxes.wake": ["BoxesWakeResult"],
  "boxes.sleep": ["CloudBoxResult"],
  "boxes.rename": ["CloudBoxResult"],
  "boxes.delete": ["BoxesDeleteResult"],
  "boxes.remove": ["BoxesRemoveResult"],
  "budgets.list": ["BudgetsListResult"],
  "budgets.set": ["BudgetChangeResult"],
  "budgets.delete": ["BudgetChangeResult"],
  "usage.listModelRequests": ["UsageListModelRequestsResult"],
  "usage.getSummary": ["UsageGetSummaryResult"],
  "modelKeys.list": ["ModelAccountView"],
  "modelKeys.set": ["ModelAccountChangeResult"],
  "modelKeys.delete": ["ModelAccountChangeResult"],
  "computeAccounts.list": ["ComputeAccounts"],
  "computeAccounts.connect": ["ComputeAccounts"],
  "computeAccounts.disconnect": ["ComputeAccounts"],
  "computePrices.list": ["ComputePrices"],
  "computeOffers.list": ["ComputeOffers"],
  "computeGroups.list": ["ComputeGroups"],
  "computeGroups.get": ["ComputeGroup"],
  "computeGroups.start": ["ComputeGroup"],
  "computeGroups.stop": ["ComputeStopResult"],
  "computeGroups.listAddresses": ["ComputeAddresses"],
  "computeGroups.runScript": ["ComputeRunResult"],
  "computeJobs.start": ["EmptyResult"],
  "computeJobs.get": ["ComputeJobRead"],
  "computeJobs.stop": ["EmptyResult"],
  "simulators.list": ["Simulators"],
  "simulators.getScreen": ["SimulatorScreen"],
  "simulators.getPicture": ["SimulatorPicture"],
  "simulators.watch": ["LiveFeed"],
  "simulators.start": ["EmptyResult"],
  "simulators.stop": ["EmptyResult"],
  "simulators.tap": ["SimulatorSpot"],
  "simulators.drag": ["EmptyResult"],
  "simulators.touch": ["EmptyResult"],
  "simulators.fold": ["EmptyResult"],
  "simulators.turn": ["EmptyResult"],
  "simulators.getLook": ["SimulatorLook"],
  "simulators.setLook": ["EmptyResult"],
  "simulators.type": ["EmptyResult"],
  "simulators.press": ["EmptyResult"],
  "simulators.repair": ["EmptyResult"],
  "simulators.install": ["EmptyResult"],
  "simulators.cancelInstall": ["EmptyResult"],
  "messages.getAccess": ["MessagesAccess"],
  "messages.findPeople": ["MessagePeople"],
  "messages.getPerson": ["MessageContact"],
  "messages.listTalks": ["MessageTalks"],
  "messages.list": ["MessageEntries"],
  "messages.send": ["MessageSent"],
}
export const areaMethodChanges = { "agents.follow": "AgentsListResult" } as const
export const areaMethodErrors: Readonly<Record<string, readonly string[]>> = {
  "agentAccounts.list": [],
  "agentAccounts.add": [
    "account_limit_reached",
    "account_not_found",
    "agent_unavailable",
    "label_taken",
  ],
  "agentAccounts.rename": ["account_not_found", "label_taken"],
  "agentAccounts.setDefault": ["account_not_active", "account_not_found"],
  "agentAccounts.setKey": [
    "account_not_active",
    "account_not_found",
    "agent_unavailable",
  ],
  "agentAccounts.delete": ["account_not_found"],
  "agentAccounts.getSignInCommand": [
    "account_not_active",
    "account_not_found",
    "agent_not_installed",
    "agent_signs_in_with_its_provider",
    "agent_unavailable",
  ],
  "awayKeys.list": ["vault_locked"],
  "awayKeys.set": ["audit_unavailable", "away_key_not_taken", "vault_locked"],
  "awayKeys.delete": ["audit_unavailable", "away_key_not_taken", "vault_locked"],
  "awayKeys.lend": ["audit_unavailable", "away_key_not_taken"],
  "sessionCopies.get": [],
  "sessionCopies.add": ["audit_unavailable", "copy_not_now", "copy_unfit"],
  "sessionCopies.open": ["audit_unavailable", "copy_not_now"],
  "sessionCopies.close": ["audit_unavailable", "copy_at_work", "copy_not_now"],
  "sessionCopies.pack": ["copy_not_now", "copy_unfit"],
  "sessionCopies.delete": ["audit_unavailable", "copy_not_now"],
  "folderCalls.take": [],
  "folderCalls.answer": [],
  "sessionPlaces.list": [],
  "sessionPlaces.move": ["audit_unavailable", "session_not_found"],
  "handovers.list": [],
  "handovers.listAsks": [],
  "handovers.start": ["audit_unavailable", "session_not_found"],
  "handovers.accept": ["audit_unavailable"],
  "handovers.decline": ["audit_unavailable"],
  "handovers.end": ["audit_unavailable", "session_not_found"],
  "agents.list": [],
  "agents.listDetails": [],
  "agents.applyLaunchSources": ["agent_runtime_audit_failed", "gateway_cannot_restart"],
  "agents.setLaunchSource": [
    "agent_runtime_audit_failed",
    "agent_runtime_storage_failed",
  ],
  "agents.setNativeHooks": ["agent_runtime_audit_failed", "agent_runtime_storage_failed"],
  "agents.follow": ["follow_limit_reached"],
  "agents.listRuntimes": [],
  "agents.checkRuntimes": ["agent_runtime_managed", "rate_limited"],
  "agents.updateRuntimes": ["agent_runtime_audit_failed", "agent_runtime_managed"],
  "agents.setExecutablePath": [
    "agent_executable_invalid",
    "agent_runtime_audit_failed",
    "agent_runtime_managed",
    "agent_runtime_storage_failed",
  ],
  "agents.setEnabled": [
    "agent_runtime_audit_failed",
    "agent_runtime_storage_failed",
    "launch_changed",
    "not_a_catalog_agent",
  ],
  "phones.getEndpoint": [],
  "phones.authorize": [
    "pairing_not_found",
    "pairing_conflict",
    "pairing_ineligible",
    "pairing_limit_reached",
    "pairing_slot_occupied",
  ],
  "phones.getAuthorization": [
    "pairing_not_found",
    "pairing_conflict",
    "pairing_ineligible",
  ],
  "phoneAlerts.set": ["device_not_paired", "audit_unavailable"],
  "phoneAlerts.remove": ["device_not_paired", "audit_unavailable"],
  "pairings.create": [
    "pairing_not_found",
    "pairing_conflict",
    "pairing_ineligible",
    "pairing_limit_reached",
    "pairing_slot_occupied",
  ],
  "pairings.list": ["pairing_not_found", "pairing_conflict", "pairing_ineligible"],
  "pairings.get": ["pairing_not_found", "pairing_conflict", "pairing_ineligible"],
  "pairings.approve": ["pairing_not_found", "pairing_conflict", "pairing_ineligible"],
  "pairings.deny": ["pairing_not_found", "pairing_conflict", "pairing_ineligible"],
  "pairings.cancel": ["pairing_not_found", "pairing_conflict", "pairing_ineligible"],
  "pairings.setLinking": ["pairing_address_in_use", "audit_unavailable"],
  "pairings.setTunnel": [
    "pairing_address_in_use",
    "audit_unavailable",
    "pairing_linking_off",
    "pairing_tunnel_incomplete",
  ],
  "pairings.getTunnel": [],
  "pairings.getAccountDevices": [],
  "pairings.setAccountDevices": ["pairing_linking_off", "audit_unavailable"],
  "machines.getOverview": [],
  "peerGateways.add": [
    "peer_unreachable",
    "peer_invitation_refused",
    "peer_wrong_invitation",
    "peer_own_gateway",
    "peer_exists",
    "peer_limit_reached",
    "audit_unavailable",
  ],
  "peerGateways.list": [],
  "peerGateways.remove": ["peer_not_found", "audit_unavailable"],
  "peerGateways.setRelay": ["peer_not_found", "audit_unavailable"],
  "peerGateways.setCopied": ["peer_not_found", "audit_unavailable"],
  "remoteGateways.list": ["vault_locked"],
  "remoteGateways.add": [
    "vault_locked",
    "wrong_gateway",
    "remote_exists",
    "remote_limit_reached",
    "remote_no_port",
    "audit_unavailable",
  ],
  "remoteGateways.remove": ["vault_locked", "remote_not_found", "audit_unavailable"],
  "remoteGateways.getCredential": ["vault_locked", "remote_not_found"],
  "secrets.list": [],
  "secrets.set": [
    "audit_unavailable",
    "secret_limit_reached",
    "secret_name_taken",
    "vault_locked",
  ],
  "secrets.lend": ["audit_unavailable", "secret_not_found", "vault_locked"],
  "secrets.replace": [
    "audit_unavailable",
    "secret_limit_reached",
    "secret_not_found",
    "vault_locked",
  ],
  "secrets.revoke": ["audit_unavailable", "secret_not_found", "vault_locked"],
  "secrets.delete": ["audit_unavailable", "secret_not_found", "vault_locked"],
  "vault.getStatus": [],
  "vault.create": [
    "vault_locked",
    "vault_connection_closed",
    "vault_held_elsewhere",
    "audit_unavailable",
    "vault_passphrase_policy",
    "vault_already_configured",
    "vault_limit_reached",
    "vault_device_key_unavailable",
    "vault_recovery_code_needed",
  ],
  "vault.unlock": [
    "vault_locked",
    "vault_connection_closed",
    "vault_held_elsewhere",
    "audit_unavailable",
    "vault_passphrase_policy",
    "vault_wrong_passphrase",
    "vault_cooldown",
    "vault_device_key_missing",
    "vault_device_key_unavailable",
  ],
  "vault.setPassphrase": [
    "vault_locked",
    "vault_connection_closed",
    "vault_held_elsewhere",
    "audit_unavailable",
    "vault_passphrase_policy",
    "vault_device_key_unavailable",
    "vault_recovery_code_needed",
    "vault_unchanged",
    "vault_unchanged_unrecorded",
    "vault_change_unconfirmed",
    "vault_change_unconfirmed_unrecorded",
    "vault_changed_unrecorded",
  ],
  "vault.createRecoveryCode": [
    "vault_locked",
    "vault_connection_closed",
    "vault_held_elsewhere",
    "audit_unavailable",
    "vault_password_change_needed",
  ],
  "vault.confirmRecoveryCode": [
    "vault_locked",
    "vault_connection_closed",
    "vault_held_elsewhere",
    "audit_unavailable",
    "vault_limit_reached",
    "vault_recovery_code_needed",
    "vault_recovery_code_invalid",
    "vault_wrong_recovery_code",
    "vault_recovery_code_not_confirmed",
    "vault_password_change_needed",
  ],
  "vault.unlockWithRecoveryCode": [
    "vault_locked",
    "vault_connection_closed",
    "vault_held_elsewhere",
    "audit_unavailable",
    "vault_recovery_code_invalid",
    "vault_wrong_recovery_code",
  ],
  "vault.lock": ["vault_connection_closed", "vault_held_elsewhere", "audit_unavailable"],
  "boat.getStatus": ["boat_unreachable"],
  "boat.connect": [
    "vault_locked",
    "boat_environment_blocks_credentials",
    "boat_resource_missing",
    "boat_unreachable",
  ],
  "boat.signIn": ["vault_locked", "boat_sign_in_unavailable", "boat_unreachable"],
  "boat.cancelSignIn": ["boat_unreachable"],
  "boat.disconnect": ["vault_locked", "boat_unreachable"],
  "agent37.getStatus": ["agent37_unavailable"],
  "agent37.connect": [
    "vault_locked",
    "agent37_not_connected",
    "agent37_unavailable",
    "agent37_resource_missing",
    "agent37_unreachable",
  ],
  "agent37.disconnect": ["vault_locked", "agent37_not_connected"],
  "boxes.getProvider": [],
  "boxes.setProvider": ["vault_locked", "box_provider_not_connected"],
  "worktrees.getSettings": [],
  "worktrees.setSettings": [],
  "worktrees.listSetups": [],
  "worktrees.setSetup": [],
  "worktrees.list": [],
  "worktrees.getContents": [],
  "worktrees.remove": [],
  "worktrees.restore": [],
  "machineFolders.listPlaces": [],
  "machineFolders.list": ["path_not_found", "not_a_folder", "folder_denied"],
  "machineFolders.search": ["path_not_found", "not_a_folder", "folder_denied"],
  "machineFolders.create": [
    "path_not_found",
    "not_a_folder",
    "folder_denied",
    "folder_exists",
    "folder_name_refused",
  ],
  "awsSetup.listProfiles": [],
  "awsSetup.begin": [
    "aws_profile_unknown",
    "aws_region_needed",
    "aws_signed_out",
    "aws_denied",
    "aws_unavailable",
    "aws_stack_stuck",
    "audit_unavailable",
  ],
  "awsSetup.get": [],
  "awsSetup.plan": ["aws_setup_not_open", "aws_setup_moved_on"],
  "awsSetup.goBack": ["aws_setup_not_open", "aws_setup_moved_on"],
  "awsSetup.approve": ["aws_setup_not_open", "aws_setup_moved_on"],
  "awsSetup.delete": ["aws_setup_not_open", "aws_setup_moved_on"],
  "awsSetup.retry": ["aws_setup_not_open", "aws_setup_moved_on"],
  "awsSetup.close": ["audit_unavailable"],
  "awsSetup.getGateway": [
    "aws_setup_not_open",
    "aws_setup_moved_on",
    "aws_denied",
    "aws_unavailable",
    "aws_stack_stuck",
  ],
  "awsSetup.getTemplate": [],
  "awsSignIn.begin": ["aws_region_unknown", "audit_unavailable"],
  "awsSignIn.renew": [
    "aws_profile_unknown",
    "aws_no_browser_sign_in",
    "audit_unavailable",
  ],
  "awsSignIn.get": [],
  "awsSignIn.answer": [
    "aws_sign_in_not_open",
    "aws_sign_in_moved_on",
    "audit_unavailable",
  ],
  "awsSignIn.cancel": [
    "aws_sign_in_not_open",
    "aws_sign_in_moved_on",
    "audit_unavailable",
  ],
  "boxes.list": [],
  "boxes.create": [
    "vault_locked",
    "box_provider_not_connected",
    "box_on_another_account",
    "box_not_offered",
    "box_held",
    "box_sign_in_refused",
    "box_no_funds",
    "box_account_not_ready",
    "box_several_machines",
    "box_no_clear_answer",
    "box_not_active",
    "box_being_removed",
    "box_stopping",
    "box_not_running",
    "box_machine_gone",
    "box_another_machine",
    "box_lost_its_label",
    "box_still_being_set_up",
    "box_admission_refused",
    "box_bootstrap_failed",
    "box_not_found",
    "box_exists",
    "box_image_missing",
    "box_no_release",
  ],
  "boxes.ensure": [
    "vault_locked",
    "box_provider_not_connected",
    "box_on_another_account",
    "box_not_offered",
    "box_held",
    "box_sign_in_refused",
    "box_no_funds",
    "box_account_not_ready",
    "box_several_machines",
    "box_no_clear_answer",
    "box_not_active",
    "box_being_removed",
    "box_stopping",
    "box_not_running",
    "box_machine_gone",
    "box_another_machine",
    "box_lost_its_label",
    "box_still_being_set_up",
    "box_admission_refused",
    "box_bootstrap_failed",
    "box_image_missing",
    "box_no_release",
  ],
  "boxes.wake": [
    "vault_locked",
    "box_provider_not_connected",
    "box_on_another_account",
    "box_not_offered",
    "box_held",
    "box_sign_in_refused",
    "box_no_funds",
    "box_account_not_ready",
    "box_several_machines",
    "box_no_clear_answer",
    "box_not_active",
    "box_being_removed",
    "box_stopping",
    "box_not_running",
    "box_machine_gone",
    "box_another_machine",
    "box_lost_its_label",
    "box_still_being_set_up",
    "box_admission_refused",
    "box_bootstrap_failed",
    "box_not_found",
  ],
  "boxes.sleep": [
    "vault_locked",
    "box_provider_not_connected",
    "box_on_another_account",
    "box_not_offered",
    "box_held",
    "box_sign_in_refused",
    "box_no_funds",
    "box_account_not_ready",
    "box_several_machines",
    "box_no_clear_answer",
    "box_not_found",
    "box_not_active",
    "box_active_work",
    "box_stopping",
    "box_still_running",
    "box_being_removed",
    "box_not_running",
    "box_machine_gone",
    "box_bootstrap_failed",
  ],
  "boxes.rename": ["box_not_found", "box_being_removed"],
  "boxes.delete": [
    "vault_locked",
    "box_provider_not_connected",
    "box_on_another_account",
    "box_not_offered",
    "box_held",
    "box_sign_in_refused",
    "box_no_funds",
    "box_account_not_ready",
    "box_several_machines",
    "box_no_clear_answer",
    "box_not_found",
    "box_not_active",
    "box_in_use",
    "box_being_removed",
    "box_machine_gone",
  ],
  "boxes.remove": [
    "vault_locked",
    "box_not_found",
    "box_not_active",
    "box_in_use",
    "box_on_this_account",
    "box_not_offered",
    "box_held",
    "box_sign_in_refused",
    "box_no_funds",
    "box_account_not_ready",
    "box_no_clear_answer",
  ],
  "budgets.list": [],
  "budgets.set": ["budget_subject_not_found", "budget_limit_reached"],
  "budgets.delete": [],
  "usage.listModelRequests": ["budget_subject_not_found"],
  "usage.getSummary": ["usage_window_too_long", "budget_subject_not_found"],
  "modelKeys.list": ["group_not_found"],
  "modelKeys.set": ["group_not_found", "model_key_rejected", "model_provider_unanswered"],
  "modelKeys.delete": [],
  "computeAccounts.list": ["compute_storage_unavailable", "vault_locked"],
  "computeAccounts.connect": [
    "compute_account_refused",
    "compute_already_connected",
    "compute_in_use",
    "compute_key_refused",
    "compute_no_room",
    "compute_not_configured",
    "compute_not_found",
    "compute_quota",
    "compute_rejected",
    "compute_storage_unavailable",
    "compute_unavailable",
    "compute_uncertain",
    "compute_unrecorded",
    "vault_locked",
  ],
  "computeAccounts.disconnect": [
    "compute_account_refused",
    "compute_in_use",
    "compute_key_refused",
    "compute_no_room",
    "compute_not_configured",
    "compute_not_found",
    "compute_quota",
    "compute_rejected",
    "compute_storage_unavailable",
    "compute_unavailable",
    "compute_uncertain",
    "compute_unrecorded",
    "vault_locked",
  ],
  "computePrices.list": ["compute_not_configured"],
  "computeOffers.list": [
    "compute_account_refused",
    "compute_key_refused",
    "compute_no_room",
    "compute_not_configured",
    "compute_not_connected",
    "compute_not_found",
    "compute_quota",
    "compute_rejected",
    "compute_storage_unavailable",
    "compute_unavailable",
    "compute_uncertain",
    "vault_locked",
  ],
  "computeGroups.list": [
    "compute_account_refused",
    "compute_key_refused",
    "compute_no_room",
    "compute_not_configured",
    "compute_not_connected",
    "compute_not_found",
    "compute_quota",
    "compute_rejected",
    "compute_storage_unavailable",
    "compute_unavailable",
    "compute_uncertain",
    "vault_locked",
  ],
  "computeGroups.get": [
    "compute_account_refused",
    "compute_key_refused",
    "compute_no_room",
    "compute_not_configured",
    "compute_not_connected",
    "compute_not_found",
    "compute_quota",
    "compute_rejected",
    "compute_storage_unavailable",
    "compute_unavailable",
    "compute_uncertain",
    "vault_locked",
  ],
  "computeGroups.start": [
    "compute_account_refused",
    "compute_group_differs",
    "compute_key_refused",
    "compute_left_running",
    "compute_no_room",
    "compute_not_configured",
    "compute_not_connected",
    "compute_not_found",
    "compute_out_of_bounds",
    "compute_quota",
    "compute_rejected",
    "compute_shape_not_offered",
    "compute_storage_unavailable",
    "compute_unavailable",
    "compute_uncertain",
    "compute_unrecorded",
    "vault_locked",
  ],
  "computeGroups.stop": [
    "compute_account_refused",
    "compute_key_refused",
    "compute_no_room",
    "compute_not_configured",
    "compute_not_connected",
    "compute_not_found",
    "compute_quota",
    "compute_rejected",
    "compute_storage_unavailable",
    "compute_unavailable",
    "compute_uncertain",
    "compute_unrecorded",
    "vault_locked",
  ],
  "computeGroups.listAddresses": [
    "compute_account_refused",
    "compute_key_refused",
    "compute_no_room",
    "compute_not_configured",
    "compute_not_connected",
    "compute_not_found",
    "compute_quota",
    "compute_rejected",
    "compute_storage_unavailable",
    "compute_unavailable",
    "compute_uncertain",
    "vault_locked",
  ],
  "computeGroups.runScript": [
    "compute_account_refused",
    "compute_key_refused",
    "compute_no_room",
    "compute_not_configured",
    "compute_not_connected",
    "compute_not_found",
    "compute_out_of_bounds",
    "compute_quota",
    "compute_rejected",
    "compute_storage_unavailable",
    "compute_unavailable",
    "compute_uncertain",
    "compute_unrecorded",
    "vault_locked",
  ],
  "computeJobs.start": [
    "compute_account_refused",
    "compute_job_differs",
    "compute_key_refused",
    "compute_no_room",
    "compute_not_configured",
    "compute_not_connected",
    "compute_not_found",
    "compute_out_of_bounds",
    "compute_quota",
    "compute_rejected",
    "compute_storage_unavailable",
    "compute_unavailable",
    "compute_uncertain",
    "compute_unrecorded",
    "vault_locked",
  ],
  "computeJobs.get": [
    "compute_account_refused",
    "compute_key_refused",
    "compute_no_room",
    "compute_not_configured",
    "compute_not_connected",
    "compute_not_found",
    "compute_out_of_bounds",
    "compute_quota",
    "compute_rejected",
    "compute_storage_unavailable",
    "compute_unavailable",
    "compute_uncertain",
    "vault_locked",
  ],
  "computeJobs.stop": [
    "compute_account_refused",
    "compute_key_refused",
    "compute_no_room",
    "compute_not_configured",
    "compute_not_connected",
    "compute_not_found",
    "compute_out_of_bounds",
    "compute_quota",
    "compute_rejected",
    "compute_storage_unavailable",
    "compute_unavailable",
    "compute_uncertain",
    "compute_unrecorded",
    "vault_locked",
  ],
  "simulators.list": ["simulator_failed"],
  "simulators.getScreen": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulators_not_ready",
  ],
  "simulators.getPicture": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulators_not_ready",
  ],
  "simulators.watch": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulators_not_ready",
  ],
  "simulators.start": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_stopped",
    "simulators_not_ready",
  ],
  "simulators.stop": ["simulator_failed", "simulator_not_found", "simulators_not_ready"],
  "simulators.tap": [
    "simulator_element_gone",
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulator_touch_off",
    "simulators_not_ready",
  ],
  "simulators.drag": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulator_touch_off",
    "simulators_not_ready",
  ],
  "simulators.touch": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulator_touch_off",
    "simulators_not_ready",
  ],
  "simulators.fold": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulators_not_ready",
  ],
  "simulators.turn": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulators_not_ready",
  ],
  "simulators.getLook": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulators_not_ready",
  ],
  "simulators.setLook": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulators_not_ready",
  ],
  "simulators.type": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulator_touch_off",
    "simulators_not_ready",
  ],
  "simulators.press": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulator_touch_off",
    "simulators_not_ready",
  ],
  "simulators.repair": [
    "simulator_failed",
    "simulator_not_found",
    "simulator_off",
    "simulator_stopped",
    "simulators_not_ready",
  ],
  "simulators.install": ["simulator_failed", "simulators_not_ready"],
  "simulators.cancelInstall": ["simulator_failed"],
  "messages.getAccess": [],
  "messages.findPeople": ["messages_failed", "messages_not_ready"],
  "messages.getPerson": ["messages_failed", "messages_not_ready"],
  "messages.listTalks": ["messages_failed", "messages_not_ready"],
  "messages.list": ["messages_failed", "messages_nobody_found", "messages_not_ready"],
  "messages.send": ["messages_not_sent"],
}
