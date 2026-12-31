export { SessionsInSidebar } from "./ui/layouts/sessions-in-sidebar"
export {
  DecisionsHost,
  openDecisions,
  useDecisionsOpening,
  type DecisionTarget,
  type IssueLink,
} from "./ui/decisions/decisions-opening"
export {
  DecisionAnswersProvider,
  failureWords,
  useDecisionAnswers,
  type DecisionAnswers,
} from "./ui/decisions/decision-answers"
export { entryOf, fitsInline, type ViewerDraft } from "./model/decisions-viewer"
export { answerText, suggested, type WaitingDecision } from "./model/waiting-decisions"
export { selectWaitingDecisions } from "./adapters/store/selectors"
export type { Decision } from "./model/decisions"
export { ThreeColumns } from "./ui/layouts/three-columns"
export { WorkspaceShell, type SidebarRegion } from "./ui/layouts/workspace-shell"
export {
  PlaceAttentionProvider,
  PlaceContentProvider,
  useSidebarView,
} from "./ui/chrome/sidebar-view"
export { pageNames } from "./model/sidebar-view"
export { SidebarRow } from "./ui/source-list/sidebar-row"
export { SidebarFrame } from "./ui/source-list/sidebar-frame"
export { IdentityFooter } from "./ui/chrome/identity-footer"
export { shortcutNames, workspaceShortcuts } from "./ui/layouts/shortcuts"
export { focusInFront, performanceFocusClock } from "./adapters/dom/focus"
export { measureWorkspace, paintedRoom } from "./adapters/dom/measure"
export {
  defaultGatewayTiming,
  gatewaySource,
  type GatewayClient,
  type GatewaySource,
  type GuestChat,
  type ImageBytes,
} from "./adapters/gateway/gateway-source"
export { sharingGateway } from "./adapters/gateway/sharing-gateway"
export { channelGateway } from "./adapters/gateway/channel-gateway"
export { terminalGateway, type TerminalClient } from "./adapters/gateway/terminal-gateway"
export { terminalsById } from "./model/terminal"
export { decisionsGateway } from "./adapters/gateway/decisions-gateway"
export {
  decisionInsightsGateway,
  type DecisionInsightsClient,
} from "./adapters/gateway/decision-insights-gateway"
export { changesGateway } from "./adapters/gateway/changes-gateway"
export { ChangesProvider } from "./ui/chrome/changes-source"
export { WorkProvider } from "./ui/chrome/work-source"
export {
  DecisionsProvider,
  useDecisionRecords,
  useDecisions,
} from "./ui/chrome/decisions-source"
export { DecisionPortsProvider } from "./ui/decisions/decision-ports"
export type {
  ChangesSource,
  WorkSource,
  SetupSource,
  DecisionInsightsSource,
  DecisionSource,
  DecisionsCallSource,
  TerminalSource,
} from "./application/ports"
export {
  windowPublisher,
  type WindowPublishClient,
} from "./adapters/gateway/window-publisher"
export {
  windowCommandInbox,
  clientsSeen,
  type WindowCommandClient,
} from "./adapters/gateway/window-commands"
export { carryOutWindowChange } from "./adapters/store/window-commands"
export { workspaceEffects } from "./adapters/store/effects"
export { initialWorkspaceFrom, workspaceReducer } from "./adapters/store/slice"
export { rememberedFilter } from "./adapters/storage/remembered-filter"
export { rememberedPins } from "./adapters/storage/remembered-pins"
export { heldFilesGateway, pageReader } from "./adapters/gateway/held-files-gateway"
export { outputsGateway } from "./adapters/gateway/outputs-gateway"
export {
  artifactsGateway,
  type ArtifactsClient,
} from "./adapters/gateway/artifacts-gateway"
export {
  artifactChangeHub,
  type ArtifactFollowClient,
} from "./adapters/gateway/artifact-changes"
export { createArtifactDrafts } from "./application/artifact-drafts"
export { draftStoreHere } from "./adapters/storage/artifact-draft-store"
export { createDraftKeeper } from "./application/draft-keeper"
export { keptDraftStoreHere } from "./adapters/storage/kept-draft-store"
export * from "./adapters/store/commands"
export { useWorkspaceDispatch, useWorkspaceSelector } from "./adapters/store/hooks"
export { selectSessionListChosen, selectSessionListing } from "./adapters/store/selectors"
export { WorkspaceSourceError } from "./application/ports"
export {
  createQuestionFlights,
  differentFlight,
  type QuestionFlights,
} from "./application/question-flights"
export type {
  OutgoingMessage,
  PathPicker,
  RememberedFilter,
  WorkspaceDependencies,
  WorkspaceSource,
  WorkspaceUpdate,
} from "./application/ports"
export type { WorkspaceFailureReason } from "./model/failure"
export { elapsed, sessionTime } from "./model/time-labels"
export { ReadOnlyTranscript } from "./ui/transcript/read-only-transcript"
export {
  LOCAL_GATEWAY_ID,
  canReconnect,
  gatewayStatusLabel,
  normalizeGatewayUrl,
  parseQualifiedId,
  qualifyEntityId,
  type GatewayConnectionState,
  type GatewaySnapshot,
  type PersistedRemoteGateway,
  type SshHostMetadata,
} from "./model/gateway-id"
export {
  GatewayRegistryError,
  type AddGatewayInput,
  type GatewayRegistryFailure,
  type GatewayRegistryPort,
  type SshGatewayInput,
} from "./application/gateway-registry"
export {
  createSshHosts,
  type SshHostsController,
  type SshHostsPorts,
  type SshHostsView,
} from "./application/ssh-hosts"
export { failureKey, failureNote } from "./model/ssh-hosts"
export type {
  SshForwardView,
  SshHostButton,
  SshHostFailure,
  SshHostRow,
  SshHostState,
  SshRegistration,
} from "./model/ssh-hosts"
export {
  cloudBoxActions,
  cloudBoxNotes,
  mayCost,
  connectedBoxDetail,
  cloudBoxRefusalWords,
  hasNoCloudBoxes,
  recordedStateOf,
  type CloudBox,
  type CloudBoxAction,
  type CloudBoxListing,
  type CloudMachine,
} from "./model/cloud-box"
export type { CloudBoxesPort } from "./application/gateway-registry"
export {
  createGatewayRegistry,
  type DesktopGatewayRegistry,
  type FoundCloudBox,
  type RemoteClient,
  type RemoteClientConnector,
} from "./adapters/gateway/gateway-registry-adapter"
export {
  multiGatewaySource,
  routesOf,
  type ManagedWorkspaceGateway,
  type MultiGatewayWorkspaceBacking,
} from "./adapters/gateway/multi-gateway-source"
export { multiTerminalGateway } from "./adapters/gateway/multi-terminal-gateway"
export { multiChannelGateway } from "./adapters/gateway/multi-channel-gateway"
export {
  inMemoryGatewayCredentialStore,
  remoteGatewayStore,
  type GatewayStorage,
  type RemoteGatewayCredentialStore,
  type RemoteGatewayStore,
} from "./adapters/storage/gateway-store"
export {
  selectActiveGatewayId,
  selectGateway,
  selectGatewayRuntimes,
  selectGateways,
} from "./adapters/store/selectors"
export { WorkspaceMark, WorkspaceMenu } from "./ui/workspace-menu"
export {
  PERSONAL_SPACE,
  spaceName,
  belongsToActiveWorkspace,
  gatewaysReadIn,
  initialActiveWorkspaceState,
  isWorkspaceGateway,
  reconcileActiveWorkspace,
  stepActiveWorkspace,
  workspaceConnectionLabel,
  workspaceGateways,
  type ActiveWorkspaceEvent,
  type ActiveWorkspaceState,
  type WorkspaceConnectionLabel,
} from "./model/active-workspace"
export {
  createActiveWorkspaceController,
  type ActiveWorkspaceControllerOptions,
  type ActiveWorkspacePort,
  type ActiveWorkspaceRegistry,
  type ActiveWorkspaceSnapshot,
  type ActiveWorkspaceStore,
} from "./application/active-workspace"
export {
  ACTIVE_WORKSPACE_STORAGE_KEY,
  localStorageActiveWorkspaceStore,
  memoryActiveWorkspaceStore,
  type ActiveWorkspaceStorage,
} from "./adapters/storage/active-workspace-store"
export {
  ActiveWorkspaceContext,
  ActiveWorkspaceProvider,
  useActiveWorkspace,
  useActiveWorkspaceController,
} from "./ui/active-workspace-context"
export { JoinOrganizationHost, openJoinOrganization } from "./ui/join-organization-host"
export { WorkspaceSwitcher } from "./ui/workspace-switcher"
export { workspaceActions } from "./adapters/store/slice"
export type { Transcript } from "./model/transcript"
export {
  SharePeopleProvider,
  sharedHere,
  hereId,
  useSharePeople,
  type ShareableWork,
} from "./ui/share-people"
export { sessionOf } from "./application/workspace-state"
