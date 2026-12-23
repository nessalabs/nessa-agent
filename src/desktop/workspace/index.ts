/**
 * The desktop window's workspace: index, sessions and chat panes, as
 * a Redux projection of one port. See ADR 238.
 *
 * ```text
 *   WorkspaceSource (application/ports.ts)
 *        │  implemented by adapters/gateway/ (the gateway's conversations)
 *        │  and adapters/in-memory/ (the sample, for fixtures and previews)
 *        ▼
 *   commands (adapters/store/commands.ts) ── the one list
 *        │  index-commands, pane-commands, session-commands, plus sharing,
 *        │  access, and model; thunks and plain actions
 *        │  apply use cases (application/usecases/), whose rules are model/
 *        ▼
 *   slice (adapters/store/slice.ts) ──▶ selectors, one per pane and row
 *        │
 *        ▼
 *   ui/ components, each once ──▶ ui/layouts/ that only arrange them
 *
 *   store (state.workspace.panes) ──▶ adapters/store/split-panes-source.ts
 *                                            │ SplitPanesSource
 *   adapters/dom/split-panes-drag.ts         ▼
 *   (a session's card, the side columns) ──▶ ../split-panes: <SplitPanes> in
 *                                            ui/panes/pane-grid.tsx, and
 *                                            useSplitPanesDrag and FlipScope
 *                                            in ui/layouts/use-workspace-window.ts,
 *                                            rendered by workspace-layout.tsx
 *                                            │ a drop, a resize, an equalize, a fit
 *                                            ▼
 *   commands (commitDrop, resizePanes, equalizePanes, fitPanes) ──▶ slice
 * ```
 *
 * An arrow points the way data flows. The panes are split panes, a module of
 * the window's the workspace wraps (`../split-panes`, ADR 253), each showing
 * an opaque item the workspace writes and reads through one codec
 * (`model/pane-item.ts`: a session, or a widget, ADR 326): the window
 * builds one source over the store, which the grid and the drag share, and
 * the drag's options from `split-panes-drag.ts`; the module reads the layout
 * through the source and changes it only through the commands here.
 * `adapters/dom/` holds what belongs to the page rather than the product —
 * what the workspace adds to a drag (`split-panes-drag.ts`), focus, the
 * panes' room and keys — as hooks and adapters beside the
 * tree, never as state; `adapters/storage/` keeps the overview's filter
 * between launches. Widgets (ADR 326) are drawn by `../widgets`' hosts —
 * a card in a message, a tab in the chat's right panel (`ui/chrome/panel-content.tsx`), the
 * window over the panes (`ui/panes/widget-window.tsx`) — in the workspace's
 * chrome, their callbacks carried out by its commands
 * (`adapters/store/widget-hosts.ts`), and Escape for the one in front by
 * `adapters/dom/widget-escape.ts`; the workspace imports widgets and no
 * plugin. Sharing a session with a linked device (`model/sharing.ts`) reads
 * and writes through its own port, `SharingSource`, implemented over the
 * gateway (`adapters/gateway/sharing-gateway.ts`) and in memory for the
 * sample (`adapters/in-memory/in-memory-sharing.ts`); its dialog is
 * `ui/share/`. The Agents overview is part of the workspace: its rules
 * in `model/overview/`, its state in the slice, its views in `ui/overview/`,
 * answering and reading through the same commands and effects as a pane.
 *
 * User inputs retain image and linked-file references through gateway-views
 * into transcript attachment parts. Message reuses conversation MessageImages
 * as metadata placeholders without requesting bytes; agent-published files
 * keep their separate PublishedFiles read/save behavior.
 *
 * `store.dispatch` is the agent entry point: every command here works
 * without a renderer.
 */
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
export { sharingGateway, type SharingClient } from "./adapters/gateway/sharing-gateway"
export { channelGateway } from "./adapters/gateway/channel-gateway"
export { terminalGateway, type TerminalClient } from "./adapters/gateway/terminal-gateway"
export { terminalsById } from "./model/terminal"
export {
  asDecisionsClient,
  decisionsGateway,
  type DecisionsClient,
} from "./adapters/gateway/decisions-gateway"
export {
  asDecisionInsightsClient,
  decisionInsightsGateway,
  type DecisionInsightsClient,
} from "./adapters/gateway/decision-insights-gateway"
export {
  asChangesClient,
  changesGateway,
  type ChangesClient,
} from "./adapters/gateway/changes-gateway"
export { ChangesProvider } from "./ui/chrome/changes-source"
export {
  DecisionsProvider,
  useDecisionRecords,
  useDecisions,
} from "./ui/chrome/decisions-source"
export { DecisionPortsProvider } from "./ui/decisions/decision-ports"
export type {
  ChangesSource,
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
export { heldFilesGateway } from "./adapters/gateway/held-files-gateway"
export { asOutputsClient, outputsGateway } from "./adapters/gateway/outputs-gateway"
export { artifactsGateway, asArtifactsClient } from "./adapters/gateway/artifacts-gateway"
export {
  artifactChangeHub,
  type ArtifactChangeHub,
} from "./adapters/gateway/artifact-changes"
export { createArtifactDrafts } from "./application/artifact-drafts"
export { draftStoreHere } from "./adapters/storage/artifact-draft-store"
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
  gatewaySectionId,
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
  cloudBoxNote,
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
  selectHasMultipleGateways,
} from "./adapters/store/selectors"
export {
  belongsToActiveWorkspace,
  gatewaysReadIn,
  initialActiveWorkspaceState,
  isWorkspaceGateway,
  reconcileActiveWorkspace,
  resolveInitialActiveWorkspace,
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
export {
  WorkspaceFirstLaunch,
  type WorkspaceFirstLaunchProps,
} from "./ui/workspace-first-launch"
export {
  JOIN_ORGANIZATION_EVENT,
  WorkspaceSwitcher,
  type WorkspaceSwitcherProps,
} from "./ui/workspace-switcher"
export { workspaceActions } from "./adapters/store/slice"
export type { Transcript } from "./model/transcript"
export {
  SharePeopleProvider,
  sharedHere,
  hereId,
  useSharePeople,
  type ShareableWork,
} from "./ui/share-people"
export { CommandTerminal } from "./ui/terminals/command-terminal"
