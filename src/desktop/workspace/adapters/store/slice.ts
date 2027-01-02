import { DRAFT_IMAGE_LIMITS } from "./draft-image-limits"
import type { TurnPlace } from "../../../model/chat-address"
import type { ProjectBranches } from "../../model/chat-base"
import type { ArtifactAsk } from "../../model/artifacts"
import type { AppViewRef } from "../../model/pane-item"
import type { AgentRuntimeStatus } from "@nessa/client/internal"
import type { HeldRuntimes } from "../../model/agent-runtimes"
import { stepPreview, type LinkPreviewEvent } from "../../../browser/model/link-preview"
import type { ChatPlace } from "../../model/chat-place"
import type { Handover, HandoverAsks } from "../../model/handover"
import * as handovers from "../../application/usecases/handovers"
import type { PlaceSwitch } from "../../model/project-place"
import type { TerminalEntry } from "../../model/terminal"
import {
  readByChannel,
  pickAfterRead,
  type ChatProfilePick,
  type ChatProfilesRead,
} from "../../model/team-chat-profile"
import { createSlice, type PayloadAction } from "@reduxjs/toolkit"
import type {
  Channel,
  ModelRef,
  SessionSummary,
  WorkspaceIndex,
} from "../../model/workspace-index"
import type { ModelCatalog } from "../../../model/model-catalog"
import type {
  ChannelDraft,
  ChannelFailure,
  OwnerOption,
  ResourceKind,
} from "../../model/channel-draft"
import * as channelCreation from "../../application/usecases/channel-creation"
import type {
  Direction,
  PaneKey,
  Side,
  Zone,
} from "../../../split-panes/model/pane-layout"
import type { EdgeMove } from "../../../split-panes"
import type { PaneRoom } from "../../../split-panes/model/pane-sizing"
import type { FilePart, Transcript, TurnMessage } from "../../model/transcript"
import { keptPins, pinOutput, unpinOutput } from "../../model/output-pins"
import type { DraftImage } from "../../model/draft-images"
import type { KeptDraft } from "../../model/kept-draft"
import type { ChatFate } from "../../model/session-lifecycle"
import type { QuotedSelection } from "../../../../conversation"
import type {
  DraftsRehomed,
  Initiator,
  WorkspaceDependencies,
  WorkspaceUpdate,
} from "../../application/ports"
import type { StageMismatch, WorkspaceFailureReason } from "../../model/failure"
import type { WidgetRef } from "../../../widgets/model/widget-ref"
import {
  type HandoverAnswer,
  type HandoverDialog,
  entry,
  initialWorkspace,
  keepShownFailures,
  sessionOf,
  without,
  type ComposerSelection,
  type ContentView,
  type WorkspaceState,
  outputsAt,
  letGoOfDrafts,
} from "../../application/workspace-state"
import * as navigation from "../../application/usecases/navigation"
import * as overview from "../../application/usecases/overview"
import type { AgentsFilter } from "../../model/overview/filter"
import type { AgentsGroup } from "../../model/overview/agents-glance"
import * as panes from "../../application/usecases/panes"
import * as chatPanel from "../../application/usecases/chat-panel"
import * as chatDetails from "../../application/usecases/chat-details"
import type {
  ArtifactChoices,
  ChangesMode,
  ChatViewRequest,
  FileTabs,
  HiddenCompanion,
} from "../../model/chat-details"
import * as sessions from "../../application/usecases/sessions"
import * as speech from "../../application/usecases/composer-speech"
import type { SpokenMark } from "../../../../dictation/model/spoken-words"
import * as keptDrafts from "../../application/usecases/kept-drafts"
import * as access from "../../application/usecases/access"
import * as base from "../../application/usecases/chat-base"
import type { AccessMode } from "../../model/access"
import * as updates from "../../application/usecases/updates"
import * as sharing from "../../application/usecases/sharing"
import * as rowEditing from "../../application/usecases/row-editing"
import * as window from "../../application/usecases/window"
import type { WindowArrangement } from "../../model/shown-window"
import type { ShareDraft, ShareGrant, SharingChoices } from "../../model/sharing"
import type { ShareChange, TurnAsked } from "../../application/workspace-state"

type Payload<T> = PayloadAction<T>

interface OpenedApp {
  readonly app: AppViewRef
  readonly room: PaneRoom | undefined
  readonly draftId: string
}

const workspaceSlice = createSlice({
  name: "workspace",
  initialState: initialWorkspace as WorkspaceState,
  reducers: {
    panelTabShown: (
      state,
      { payload }: Payload<{ sessionId: string; widget: WidgetRef }>,
    ) => chatPanel.showPanelTab(state, payload),
    panelTabClosed: (
      state,
      { payload }: Payload<{ sessionId: string; widget: WidgetRef }>,
    ) => chatPanel.closePanelTab(state, payload),
    panelSet: (state, { payload }: Payload<{ open: boolean }>) =>
      chatPanel.setPanel(state, payload),
    toggleChatDetails: (
      state,
      { payload }: Payload<{ pane?: PaneKey; instant?: boolean } | undefined>,
    ) => chatDetails.toggleChatDetails(state, payload ?? {}),
    closeChatDetails: (state) => chatDetails.closeChatDetails(state),
    openView: (state, { payload }: Payload<ChatViewRequest>) =>
      chatDetails.openView(state, payload),
    closeView: (state) => chatDetails.closeView(state),
    companionHidden: (state, { payload }: Payload<HiddenCompanion>) =>
      chatDetails.hideCompanion(state, payload),
    viewSideChatSet: (state, { payload }: Payload<{ shown: boolean }>) =>
      chatDetails.setViewSideChat(state, payload),
    viewSidebarSet: (state, { payload }: Payload<{ hidden: boolean }>) =>
      chatDetails.setViewSidebarHidden(state, payload),
    outputPinned: (
      state,
      { payload }: Payload<{ sessionId: string; file: FilePart }>,
    ) => ({
      ...state,
      outputPins: pinOutput(
        state.outputPins,
        payload.sessionId,
        outputsAt(state, payload.sessionId),
        payload.file,
      ),
    }),
    outputUnpinned: (
      state,
      { payload }: Payload<{ sessionId: string; file: Pick<FilePart, "artifactId"> }>,
    ) => ({
      ...state,
      outputPins: unpinOutput(state.outputPins, payload.sessionId, payload.file),
    }),
    outputPinsKept: (state) => {
      const outputPins = keptPins(
        state.outputPins,
        (sessionId) => state.removed.some((removal) => removal.sessionId === sessionId),
        (sessionId) => {
          const listing = entry(state.transcripts, sessionId)
          return listing && { ...listing, gatewayId: outputsAt(state, sessionId) }
        },
      )
      return outputPins === state.outputPins ? state : { ...state, outputPins }
    },
    outputsRefreshed: (state, _action: Payload<{ sessionId: string }>) => state,
    artifactChoicesSet: (state, { payload }: Payload<Partial<ArtifactChoices>>) =>
      chatDetails.setArtifactChoices(state, payload),
    viewFileTabsSet: (state, { payload }: Payload<FileTabs>) =>
      chatDetails.setViewFileTabs(state, payload),
    changesModeSet: (state, { payload }: Payload<{ mode: ChangesMode }>) =>
      chatDetails.setChangesMode(state, payload),
    changesTurnSet: (state, { payload }: Payload<{ turnId: string | null }>) =>
      chatDetails.setChangesTurn(state, payload),
    focusPane: (state, { payload }: Payload<{ pane: PaneKey }>) =>
      panes.focusPane(state, payload.pane),
    openSession: (
      state,
      { payload }: Payload<{ sessionId: string; pane?: PaneKey; turn?: TurnPlace }>,
    ) => panes.openSession(state, payload),
    turnShown: (state, { payload }: Payload<{ asked: TurnAsked }>) =>
      panes.turnShown(state, payload.asked),
    openTerminal: (state, { payload }: Payload<{ terminalId: string; pane?: PaneKey }>) =>
      panes.openTerminal(state, payload),
    openApp: (state, { payload }: Payload<OpenedApp>) => panes.openApp(state, payload),
    terminalsListed: (
      state,
      { payload }: Payload<{ terminals: Readonly<Record<string, TerminalEntry>> }>,
    ) => panes.terminalsListed(state, payload.terminals),
    chatPlacesHeard: (
      state,
      {
        payload,
      }: Payload<{
        places: readonly ChatPlace[]
      }>,
    ) => updates.chatPlacesHeard(state, payload),
    chatMoveChanged: (
      state,
      { payload }: Payload<{ sessionId: string; move: PlaceSwitch }>,
    ) => ({
      ...state,
      chatMoves: { ...state.chatMoves, [payload.sessionId]: payload.move },
    }),
    handoversHeard: (state, { payload }: Payload<{ handovers: readonly Handover[] }>) =>
      handovers.handoversHeard(state, payload.handovers),
    handoverAsksHeard: (state, { payload }: Payload<{ asks: HandoverAsks }>) =>
      handovers.asksHeard(state, payload.asks),
    handoverSaid: (
      state,
      { payload }: Payload<{ sessionId: string; said: string | null }>,
    ) => handovers.handoverSaid(state, payload),
    handoverAnswered: (
      state,
      { payload }: Payload<{ invitationId: string; answer: HandoverAnswer | null }>,
    ) => handovers.handoverAnswered(state, payload),
    handoverAsked: (state, { payload }: Payload<HandoverDialog>) =>
      handovers.dialogShown(state, payload),
    handoverDialogClosed: (state) => handovers.dialogShown(state, null),
    placeChanged: (
      state,
      { payload }: Payload<{ channelId: string; place: PlaceSwitch }>,
    ) => ({ ...state, places: { ...state.places, [payload.channelId]: payload.place } }),
    gatewaysUpdated: (
      state,
      {
        payload,
      }: Payload<{
        gateways: readonly import("../../model/gateway-id").GatewaySnapshot[]
      }>,
    ) => ({
      ...state,
      gateways: Object.fromEntries(
        payload.gateways.map((gateway) => [gateway.gatewayId, gateway]),
      ),
    }),
    activeWorkspaceChanged: (
      state,
      {
        payload,
      }: Payload<{
        gatewayId: string
        organizationGatewayIds?: readonly string[]
      }>,
    ) => {
      const organizationUpdate =
        payload.organizationGatewayIds !== undefined
          ? { organizationGatewayIds: payload.organizationGatewayIds }
          : {}
      if (payload.gatewayId === state.activeGatewayId) {
        return {
          ...state,
          ...organizationUpdate,
        }
      }
      const panesByWorkspace = {
        ...state.panesByWorkspace,
        [state.activeGatewayId]: {
          panes: state.panes,
          view: state.view,
        },
      }
      const restored = entry(panesByWorkspace, payload.gatewayId)
      return keepShownFailures({
        ...state,
        ...organizationUpdate,
        activeGatewayId: payload.gatewayId,
        panesByWorkspace,
        panes: restored ? restored.panes : initialWorkspace.panes,
        view: restored ? restored.view : initialWorkspace.view,
      })
    },
    openedBeside: (
      state,
      {
        payload,
      }: Payload<{
        sessionId: string
        target?: PaneKey
        side?: Side
        room: PaneRoom | undefined
        replace?: boolean
        turn?: TurnPlace
      }>,
    ) => panes.openBeside(state, payload),
    openedTerminalBeside: (
      state,
      {
        payload,
      }: Payload<{
        terminalId: string
        target?: PaneKey
        side?: Side
        room: PaneRoom | undefined
        replace?: boolean
      }>,
    ) => panes.openTerminalBeside(state, payload),
    openedAppBeside: (state, { payload }: Payload<OpenedApp>) =>
      panes.openAppBeside(state, payload),
    openPage: (state, { payload }: Payload<{ pageId: string; pane?: PaneKey }>) =>
      panes.openPage(state, payload),
    openedPageBeside: (
      state,
      { payload }: Payload<{ pageId: string; room: PaneRoom | undefined }>,
    ) => panes.openPageBeside(state, payload),
    pageDropped: (
      state,
      {
        payload,
      }: Payload<{
        pageId: string
        target: PaneKey
        zone: Zone
        room: PaneRoom | undefined
      }>,
    ) => panes.dropPage(state, payload),
    sessionDropped: (
      state,
      {
        payload,
      }: Payload<{
        sessionId: string
        target: PaneKey
        zone: Zone
        room: PaneRoom | undefined
      }>,
    ) => panes.dropSession(state, payload),
    paneMoved: (
      state,
      {
        payload,
      }: Payload<{
        pane: PaneKey
        target: PaneKey
        zone: Zone
        room: PaneRoom | undefined
      }>,
    ) => panes.movePane(state, payload),
    paneNudged: (
      state,
      {
        payload,
      }: Payload<{
        pane: PaneKey
        direction: Direction
        room: PaneRoom | undefined
      }>,
    ) => panes.nudgePane(state, payload),
    panesFitted: (
      state,
      { payload }: Payload<{ room: { width: number; height: number } }>,
    ) => panes.fitPanes(state, payload),
    resizePanes: (state, { payload }: Payload<EdgeMove>) =>
      panes.resizePanes(state, payload),
    equalizePanes: (state) => panes.equalizePanes(state),
    paneClosed: (state, { payload }: Payload<{ pane: PaneKey; draftId?: string }>) =>
      panes.closePane(state, payload),
    closeInFront: (state, { payload }: Payload<{ draftId?: string }>) =>
      navigation.closeInFront(state, payload),
    widgetOpened: (state, { payload }: Payload<{ widget: WidgetRef; origin?: string }>) =>
      chatPanel.openWidgetInPanel(state, payload),
    pageOpenedInPanel: (
      state,
      {
        payload,
      }: Payload<{ id: string; url: string; private: boolean; origin?: string }>,
    ) => chatPanel.openPageInPanel(state, payload),
    panelPagePrivacy: (
      state,
      { payload }: Payload<{ id: string; private: boolean }>,
    ) => ({
      ...state,
      pageStarts: payload.private
        ? { ...state.pageStarts, [payload.id]: { url: "", private: true } }
        : without(state.pageStarts, payload.id),
    }),
    linkPreviewStepped: (state, { payload }: Payload<LinkPreviewEvent>) => {
      const linkPreview = stepPreview(state.linkPreview, payload)
      return linkPreview === state.linkPreview ? state : { ...state, linkPreview }
    },
    draftCreated: (
      state,
      {
        payload,
      }: Payload<{
        draftId: string
        channelId?: string
        model?: ModelRef
        beside?: Side
        target?: PaneKey
        room?: PaneRoom
        restore?: boolean
        about?: ArtifactAsk
      }>,
    ) => panes.createDraft(state, payload),
    draftOutOfSight: (
      state,
      { payload }: Payload<{ draftId: string; channelId: string }>,
    ) => panes.draftOutOfSight(state, payload),
    draftLetGo: (state, { payload }: Payload<{ draftId: string }>) =>
      letGoOfDrafts(state, [payload.draftId]),

    showContent: (state, { payload }: Payload<{ content: ContentView }>) =>
      navigation.showContent(state, payload),
    selectInOverview: (state, { payload }: Payload<{ sessionId: string }>) =>
      overview.selectInOverview(state, payload),
    overviewChoiceKept: (state, { payload }: Payload<{ now: number }>) =>
      overview.keepOverviewChoice(state, payload),
    filterOverview: (state, { payload }: Payload<{ filter: AgentsFilter }>) =>
      overview.filterOverview(state, payload),
    showOverviewGroup: (state, { payload }: Payload<{ group: AgentsGroup | null }>) =>
      overview.showOverviewGroup(state, payload),
    selectChannel: (state, { payload }: Payload<{ channelId: string }>) =>
      navigation.selectChannel(state, payload),
    channelOpened: (
      state,
      {
        payload,
      }: Payload<{
        channelId: string
        beside?: boolean
        draftId?: string
        room?: PaneRoom
      }>,
    ) => navigation.openChannel(state, payload),
    revealSession: (state, { payload }: Payload<{ sessionId: string }>) =>
      navigation.revealSession(state, payload),
    toggleSection: (state, { payload }: Payload<{ sectionId: string }>) =>
      navigation.toggleSection(state, payload),
    toggleChatContextSection: (state, { payload }: Payload<{ sectionId: string }>) =>
      navigation.toggleChatContextSection(state, payload),
    toggleChannel: (state, { payload }: Payload<{ channelId: string; open?: boolean }>) =>
      navigation.toggleChannel(state, payload),
    toggleShowAll: (state, { payload }: Payload<{ channelId: string }>) =>
      navigation.toggleShowAll(state, payload),
    arrangementShown: (
      state,
      { payload }: Payload<{ arrangement: WindowArrangement | null }>,
    ) => window.arrangementShown(state, payload),
    panelShown: (state, { payload }: Payload<{ open: boolean }>) =>
      window.panelShown(state, payload),
    toggleSidebar: (state, { payload }: Payload<{ open?: boolean } | undefined>) =>
      navigation.toggleSidebar(state, payload ?? {}),
    toggleSessionList: (state, { payload }: Payload<{ open?: boolean } | undefined>) =>
      navigation.toggleSessionList(state, payload ?? {}),
    searchList: (state, { payload }: Payload<{ query: string }>) =>
      navigation.searchList(state, payload),
    resizeSidebar: (state, { payload }: Payload<{ width: number }>) =>
      navigation.resizeSidebar(state, payload),
    resizeSessionList: (state, { payload }: Payload<{ width: number }>) =>
      navigation.resizeSessionList(state, payload),
    fitToWindow: (
      state,
      {
        payload,
      }: Payload<{
        windowWidth: number
        sidebarWidth: number
        sessionListWidth: number
        page?: boolean
      }>,
    ) => navigation.fitToWindow(state, payload),

    indexLoaded: (
      state,
      { payload }: Payload<{ index: WorkspaceIndex; draftId: string; read: string }>,
    ) => updates.indexLoaded(state, payload),
    indexRequested: (state, { payload }: Payload<{ read: string }>) =>
      updates.indexRequested(state, payload),
    indexFailed: (
      state,
      {
        payload,
      }: Payload<{
        reason: WorkspaceFailureReason
        stages?: StageMismatch | null
        read: string
      }>,
    ) => updates.indexFailed(state, payload),
    updateReceived: (
      state,
      {
        payload,
      }: Payload<{
        update: Extract<WorkspaceUpdate, { kind: "session" | "transcript" }>
      }>,
    ) => updates.updateReceived(state, payload),
    updatesReceived: (
      state,
      { payload }: Payload<{ sessions: readonly SessionSummary[] }>,
    ) => updates.updatesReceived(state, payload),
    agentsDescribed: (state) => updates.agentsDescribed(state),
    catalogListed: (
      state,
      { payload }: Payload<{ gatewayId: string; catalog: ModelCatalog }>,
    ) => updates.catalogListed(state, payload),
    runtimesListed: (
      state,
      {
        payload,
      }: Payload<{ gatewayId: string; runtimes: HeldRuntimes<AgentRuntimeStatus> }>,
    ) => updates.runtimesListed(state, payload),
    sessionRemoved: (
      state,
      { payload }: Payload<{ sessionId: string; revision: number; draftId: string }>,
    ) => updates.sessionRemoved(state, payload),
    transcriptLoaded: (state, { payload }: Payload<{ transcript: Transcript }>) =>
      updates.transcriptLoaded(state, payload),
    transcriptFailed: (
      state,
      { payload }: Payload<{ sessionId: string; reason: WorkspaceFailureReason }>,
    ) => updates.transcriptFailed(state, payload),
    transcriptRetried: (state, { payload }: Payload<{ sessionId: string }>) =>
      updates.transcriptRetried(state, payload),
    sessionHeld: (state, { payload }: Payload<{ sessionId: string | null }>) =>
      updates.sessionHeld(state, payload),
    messageSent: (
      state,
      {
        payload,
      }: Payload<{
        sessionId: string
        message: TurnMessage
        initiator: Initiator
        selection?: ComposerSelection
      }>,
    ) => sessions.messageSent(state, payload),
    messageDelivered: (
      state,
      { payload }: Payload<{ sessionId: string; messageId: string }>,
    ) => sessions.messageDelivered(state, payload),
    sendFailed: (
      state,
      { payload }: Payload<Parameters<typeof sessions.sendFailed>[1]>,
    ) => sessions.sendFailed(state, payload),
    messageWaiting: (
      state,
      { payload }: Payload<Parameters<typeof sessions.messageWaiting>[1]>,
    ) => sessions.messageWaiting(state, payload),
    modelChoiceAsked: (
      state,
      {
        payload,
      }: Payload<{
        sessionId: string
        choice: Parameters<typeof sessions.modelChoiceAsked>[2]
      }>,
    ) => sessions.modelChoiceAsked(state, payload.sessionId, payload.choice),
    modelChoiceSettled: (
      state,
      {
        payload,
      }: Payload<{
        sessionId: string
        choice: Parameters<typeof sessions.modelChoiceSettled>[2]
      }>,
    ) => sessions.modelChoiceSettled(state, payload.sessionId, payload.choice),
    modelRefreshChanged: (
      state,
      {
        payload,
      }: Payload<{ sessionId: string; state: "refreshing" | "refresh-required" }>,
    ) => {
      const choice = entry(state.modelChoices, payload.sessionId)
      if (choice?.state === "refresh-required" || choice?.state === "refreshing")
        state.modelChoices[payload.sessionId] = { ...choice, state: payload.state }
    },
    modelChoiceCleared: (
      state,
      {
        payload,
      }: PayloadAction<{ sessionId: string; requestId: string; messageId: string }>,
    ) => {
      const { sessionId, requestId, messageId } = payload
      const choice = Object.hasOwn(state.modelChoices, sessionId)
        ? state.modelChoices[sessionId]
        : undefined
      if (
        choice &&
        choice.state !== "superseded" &&
        choice.messageId === messageId &&
        choice.attempt.requestId === requestId
      )
        delete state.modelChoices[sessionId]
    },
    chatProfilesAsked: (
      state,
      { payload }: PayloadAction<{ sessionId: string; token: string }>,
    ) => {
      state.chatProfileReads[payload.sessionId] = payload.token
    },
    chatProfilesAnswered: (
      state,
      {
        payload,
      }: PayloadAction<{
        sessionId: string
        token: string
        read: ChatProfilesRead
        byChannel?: boolean
      }>,
    ) => {
      const { sessionId, token, byChannel } = payload
      if (state.chatProfileReads[sessionId] !== token) return
      delete state.chatProfileReads[sessionId]
      const prior = state.chatProfiles[sessionId]
      if (payload.read.kind === "failed" && prior?.kind === "read") return
      const read: ChatProfilesRead =
        byChannel && payload.read.kind === "read"
          ? {
              kind: "read",
              value: readByChannel(
                prior?.kind === "read" ? prior.value : undefined,
                payload.read.value,
              ),
            }
          : payload.read
      state.chatProfiles[sessionId] = prior?.bindingAcknowledged
        ? { ...read, bindingAcknowledged: true }
        : read
      if (read.kind !== "read") return
      const kept = pickAfterRead(state.profilePicks[sessionId]?.profileId, read.value)
      if (kept === undefined) delete state.profilePicks[sessionId]
    },
    profileBindingAnswered: (
      state,
      { payload }: PayloadAction<{ sessionId: string; requestId: string }>,
    ) => {
      const { sessionId, requestId } = payload
      state.chatProfiles[sessionId] = { kind: "failed", bindingAcknowledged: true }
      if (state.profilePicks[sessionId]?.requestId === requestId)
        delete state.profilePicks[sessionId]
    },
    profilePicked: (
      state,
      { payload }: PayloadAction<{ sessionId: string; pick: ChatProfilePick }>,
    ) => {
      state.profilePicks[payload.sessionId] = payload.pick
    },
    chooseModel: (state, { payload }: Payload<{ sessionId: string; model: ModelRef }>) =>
      sessions.chooseModel(state, payload),
    stagedModelSettled: (
      state,
      { payload }: Payload<{ sessionId: string; model: ModelRef }>,
    ) => sessions.stagedModelSettled(state, payload),
    askConfirmed: (state, { payload }: Payload<{ sessionId: string }>) => {
      if (sessionOf(state, payload.sessionId))
        state.confirmedAsk[payload.sessionId] = true
    },
    accessChosen: (
      state,
      { payload }: Payload<{ sessionId: string; mode: AccessMode }>,
    ) => access.accessChosen(state, payload),
    startingAccessSet: (state, { payload }: Payload<{ mode: AccessMode }>) =>
      access.startingAccessSet(state, payload),
    startsByItselfSet: (state, { payload }: Payload<{ byItself: boolean }>) =>
      base.startsByItselfSet(state, payload),
    startsInOwnWorktreeSet: (state, { payload }: Payload<{ own: boolean }>) =>
      base.startsInOwnWorktreeSet(state, payload),
    projectBranchesAsked: (state, { payload }: Payload<{ projectId: string }>) =>
      base.projectBranchesAsked(state, payload),
    projectBranchesAnswered: (
      state,
      {
        payload,
      }: Payload<{ projectId: string; ask: number; branches: ProjectBranches | null }>,
    ) => base.projectBranchesAnswered(state, payload),
    projectBranchesMissed: (
      state,
      { payload }: Payload<{ projectId: string; ask: number }>,
    ) => base.projectBranchesMissed(state, payload),
    accessChoiceDropped: (state, { payload }: Payload<{ sessionId: string }>) =>
      access.accessChoiceDropped(state, payload),
    accessCaptured: (
      state,
      { payload }: Payload<{ sessionId: string; mode: AccessMode }>,
    ) => access.accessCaptured(state, payload),
    baseChosen: (state, { payload }: Payload<{ sessionId: string; from?: string }>) =>
      base.baseChosen(state, payload),
    baseAsked: (state, { payload }: Payload<{ sessionId: string }>) =>
      base.baseAsked(state, payload),
    baseRefused: (
      state,
      { payload }: Payload<{ sessionId: string; messageId: string }>,
    ) => base.baseRefused(state, payload),
    baseUnsure: (state, { payload }: Payload<{ sessionId: string }>) =>
      base.baseUnsure(state, payload),
    accessChanging: (
      state,
      { payload }: Payload<{ sessionId: string; mode: AccessMode }>,
    ) => access.accessChanging(state, payload),
    accessQueued: (
      state,
      { payload }: Payload<{ sessionId: string; mode: AccessMode }>,
    ) => access.accessQueued(state, payload),
    accessTaken: (state, { payload }: Payload<{ sessionId: string; mode: AccessMode }>) =>
      access.accessTaken(state, payload),
    accessRefused: (
      state,
      {
        payload,
      }: Payload<{
        sessionId: string
        mode: AccessMode
        reason: WorkspaceFailureReason
        code?: string
        requeue?: boolean
      }>,
    ) => access.accessRefused(state, payload),
    approvalAnswering: (
      state,
      { payload }: Payload<{ sessionId: string; approvalId: string; token: string }>,
    ) => sessions.approvalAnswering(state, payload),
    approvalFailed: (
      state,
      {
        payload,
      }: Payload<{
        sessionId: string
        approvalId: string
        token: string
        reason: WorkspaceFailureReason
      }>,
    ) => sessions.approvalFailed(state, payload),
    messageResent: (
      state,
      { payload }: Payload<{ sessionId: string; messageId: string }>,
    ) => sessions.messageResent(state, payload),
    unsentDiscarded: (
      state,
      { payload }: Payload<{ sessionId: string; messageId: string }>,
    ) => sessions.unsentDiscarded(state, payload, DRAFT_IMAGE_LIMITS),
    sessionRead: (state, { payload }: Payload<{ sessionId: string }>) =>
      sessions.sessionRead(state, payload),
    setComposerText: (state, { payload }: Payload<{ sessionId: string; text: string }>) =>
      sessions.composerTextChanged(state, payload),
    speechBegan: (state, { payload }: Payload<{ sessionId: string; mark: SpokenMark }>) =>
      speech.speechBegan(state, payload),
    speechEnded: (state, { payload }: Payload<{ sessionId: string; words: string }>) =>
      speech.speechEnded(state, payload),
    speechCancelled: (
      state,
      { payload }: Payload<{ sessionId: string; words: string }>,
    ) => speech.speechCancelled(state, payload),
    speechRestored: (state, { payload }: Payload<{ sessionId: string }>) =>
      speech.speechRestored(state, payload),
    composerDraftKept: (
      state,
      { payload }: Payload<{ sessionId: string; revision: number }>,
    ) => sessions.composerDraftKept(state, payload),
    composerImagesAdded: (
      state,
      { payload }: Payload<{ sessionId: string; images: readonly DraftImage[] }>,
    ) => sessions.composerImagesAdded(state, payload),
    composerImageRemoved: (
      state,
      { payload }: Payload<{ sessionId: string; imageId: string }>,
    ) => sessions.composerImageRemoved(state, payload),
    composerQuoteAdded: (
      state,
      { payload }: Payload<{ sessionId: string; quote: QuotedSelection }>,
    ) => sessions.composerQuoteAdded(state, payload),
    composerQuoteEdited: (
      state,
      { payload }: Payload<{ sessionId: string; quoteId: string; comment: string }>,
    ) => sessions.composerQuoteEdited(state, payload),
    composerQuoteRemoved: (
      state,
      { payload }: Payload<{ sessionId: string; quoteId: string }>,
    ) => sessions.composerQuoteRemoved(state, payload),
    draftsNamed: (
      state,
      { payload }: Payload<{ ids: Readonly<Record<string, string>> }>,
    ) => keptDrafts.draftsNamed(state, payload),
    keptDraftsReturned: (state, { payload }: Payload<{ drafts: readonly KeptDraft[] }>) =>
      keptDrafts.keptDraftsReturned(state, payload),
    draftsRehomed: (state, { payload }: Payload<DraftsRehomed>) =>
      keptDrafts.draftsRehomed(state, payload),
    draftFateLearned: (
      state,
      { payload }: Payload<{ sessionId: string; fate: ChatFate }>,
    ) => keptDrafts.draftFateLearned(state, payload),

    renameStarted: (state, { payload }: Payload<{ sessionId: string }>) =>
      rowEditing.renameStarted(state, payload),
    renameDrafted: (state, { payload }: Payload<{ sessionId: string; draft: string }>) =>
      rowEditing.renameDrafted(state, payload),
    renameEnded: (state, { payload }: Payload<{ sessionId: string }>) =>
      rowEditing.renameEnded(state, payload),
    deleteAsked: (state, { payload }: Payload<{ sessionId: string }>) =>
      rowEditing.deleteAsked(state, payload),
    deleteClosed: (state) => rowEditing.deleteClosed(state),

    shareOpened: (
      state,
      { payload }: Payload<{ sessionId: string; opening: string; read: string }>,
    ) => sharing.shareOpened(state, payload),
    closeShare: (state) => sharing.shareClosed(state),
    sharesReading: (state, { payload }: Payload<{ opening: string; read: string }>) =>
      sharing.sharesReading(state, payload),
    sharesRead: (
      state,
      {
        payload,
      }: Payload<{
        opening: string
        read: string
        grants: sharing.ReadAnswer<readonly ShareGrant[]>
        choices: sharing.ReadAnswer<SharingChoices>
      }>,
    ) => sharing.sharesRead(state, payload),
    shareChanging: (
      state,
      { payload }: Payload<{ opening: string; change: ShareChange }>,
    ) => sharing.shareChanging(state, payload),
    shareChanged: (
      state,
      { payload }: Payload<{ settled: sharing.ChangeSettled; read: string }>,
    ) => sharing.shareChanged(state, payload),
    shareDrafted: (state, { payload }: Payload<{ opening: string; draft: ShareDraft }>) =>
      sharing.shareDrafted(state, payload),
    shareRestarted: (state, { payload }: Payload<{ opening: string }>) =>
      sharing.shareRestarted(state, payload),
    shareConfirming: (
      state,
      { payload }: Payload<{ opening: string; credentialId: string }>,
    ) => sharing.shareConfirming(state, payload),
    shareConfirmCancelled: (state, { payload }: Payload<{ opening: string }>) =>
      sharing.shareConfirmCancelled(state, payload),

    channelCreationOpened: (
      state,
      { payload }: Payload<{ opening: string; model: ModelRef; gatewayId?: string }>,
    ) => channelCreation.channelCreationOpened(state, payload),
    channelCreationClosed: (state, { payload }: Payload<{ opening: string }>) =>
      channelCreation.channelCreationClosed(state, payload),
    channelOwnersRead: (
      state,
      { payload }: Payload<{ opening: string; owners: readonly OwnerOption[] }>,
    ) => channelCreation.channelOwnersRead(state, payload),
    channelDrafted: (
      state,
      {
        payload,
      }: Payload<{ opening: string; change: Partial<Omit<ChannelDraft, "resources">> }>,
    ) => channelCreation.channelDrafted(state, payload),
    channelResourcesAdded: (
      state,
      {
        payload,
      }: Payload<{
        opening: string
        added: readonly { readonly path: string; readonly kind: ResourceKind }[]
      }>,
    ) => channelCreation.channelResourcesAdded(state, payload),
    channelResourceRemoved: (
      state,
      { payload }: Payload<{ opening: string; path: string }>,
    ) => channelCreation.channelResourceRemoved(state, payload),
    channelDropLanded: (state, { payload }: Payload<{ opening: string; drop: string }>) =>
      channelCreation.channelDropLanded(state, payload),
    channelDropSettled: (
      state,
      {
        payload,
      }: Payload<{
        drop: string
        added: readonly { readonly path: string; readonly kind: ResourceKind }[]
        unread: number
      }>,
    ) => channelCreation.channelDropSettled(state, payload),
    channelCreating: (
      state,
      { payload }: Payload<{ opening: string; requestId: string }>,
    ) => channelCreation.channelCreating(state, payload),
    channelCreationFailed: (
      state,
      { payload }: Payload<{ opening: string; failure: ChannelFailure }>,
    ) => channelCreation.channelCreationFailed(state, payload),
    channelHomeKnown: (state, { payload }: Payload<{ home: string }>) => ({
      ...state,
      channelMaking: { ...state.channelMaking, home: payload.home },
    }),
    channelMade: (
      state,
      { payload }: Payload<{ opening: string; channel: Channel; draftId: string }>,
    ) => channelCreation.channelMade(state, payload),
    channelPlaced: (state, { payload }: Payload<{ channel: Channel }>) => ({
      ...state,
      channels: state.channels.map((each) => {
        if (each.id !== payload.channel.id) return each
        const { coordinatorConversationId: _held, ...rest } = each
        const main = payload.channel.coordinatorConversationId ?? _held
        return {
          ...rest,
          ...(payload.channel.coordinatorOn === undefined
            ? {}
            : { coordinatorOn: payload.channel.coordinatorOn }),
          ...(payload.channel.ownBranches === undefined
            ? {}
            : { ownBranches: payload.channel.ownBranches }),
          ...(main ? { coordinatorConversationId: main } : {}),
          ...(payload.channel.defaults ? { defaults: payload.channel.defaults } : {}),
        }
      }),
    }),
  },
})

export const workspaceActions = workspaceSlice.actions

export function initialWorkspaceFrom({
  overviewFilter,
  outputPins,
  outputs,
  sharing,
  chatPlaces,
  linkedFolders,
  channels,
  paths,
  activeWorkspace,
  workspace,
}: Pick<
  WorkspaceDependencies,
  | "workspace"
  | "overviewFilter"
  | "outputPins"
  | "outputs"
  | "sharing"
  | "chatPlaces"
  | "linkedFolders"
  | "channels"
  | "paths"
  | "activeWorkspace"
>): WorkspaceState {
  const active = activeWorkspace?.snapshot()
  return {
    ...initialWorkspace,
    outputPins: outputPins?.read() ?? [],
    outputsDeletable: outputs !== undefined,
    overview: { ...initialWorkspace.overview, filter: overviewFilter.read() },
    shareable: sharing !== undefined,
    pinnable: workspace.setPinned !== undefined,
    chatsMove: chatPlaces !== undefined,
    foldersLink: linkedFolders !== undefined,
    channelMaking: {
      creatable: channels !== undefined,
      pickable: paths !== undefined,
      sources: channels?.issueSources === true,
      home: null,
    },
    ...(active
      ? {
          activeGatewayId: active.activeWorkspaceId,
          organizationGatewayIds: active.workspaces
            .filter((gateway) => !gateway.isLocal)
            .map((gateway) => gateway.gatewayId),
        }
      : {}),
  }
}

const goesSomewhere: ReadonlySet<string> = new Set(
  [
    workspaceActions.focusPane,
    workspaceActions.openSession,
    workspaceActions.openTerminal,
    workspaceActions.openApp,
    workspaceActions.openedBeside,
    workspaceActions.openedTerminalBeside,
    workspaceActions.openedAppBeside,
    workspaceActions.sessionDropped,
    workspaceActions.openPage,
    workspaceActions.openedPageBeside,
    workspaceActions.pageDropped,
    workspaceActions.draftCreated,
    workspaceActions.widgetOpened,
    workspaceActions.pageOpenedInPanel,
    workspaceActions.selectChannel,
    workspaceActions.channelOpened,
  ].map((action) => action.type),
)

const changesPanes: ReadonlySet<string> = new Set(
  [
    workspaceActions.paneMoved,
    workspaceActions.paneNudged,
    workspaceActions.paneClosed,
    workspaceActions.closeInFront,
    workspaceActions.equalizePanes,
    workspaceActions.resizePanes,
  ].map((action) => action.type),
)

export const workspaceReducer: typeof workspaceSlice.reducer = (state, action) => {
  const next = chatDetails.keepChatDetails(state, workspaceSlice.reducer(state, action))
  if (goesSomewhere.has(action.type)) return navigation.navigated(next)
  if (changesPanes.has(action.type) && next.panes !== state?.panes)
    return navigation.navigated(next)
  return next
}
