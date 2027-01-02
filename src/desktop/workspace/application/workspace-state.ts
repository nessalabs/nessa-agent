import type { BaseChoice, BranchesRead } from "../model/chat-base"
import type { TurnPlace } from "../../model/chat-address"
import type { LinkPreview } from "../../browser/model/link-preview"
import type { AgentRuntimeStatus } from "@nessa/client/internal"
import type { HeldRuntimes } from "../model/agent-runtimes"
import { channelOnGateway } from "../model/project-join"
import type { PlaceSwitch } from "../model/project-place"
import { agentForProvider, type ComposerModel } from "../../model/composer-options"
import { catalogModels, type ModelCatalog } from "../../model/model-catalog"
import {
  DEFAULT_CHANNEL_ID,
  LOCAL_GATEWAY_ID,
  parseQualifiedId,
  qualifyEntityId,
} from "../model/gateway-id"
import type { ModelSelection } from "../../../chat-core"
import type { ModelChoice } from "../model/model-choice"
import type { ChatProfilePick, ChatProfilesRead } from "../model/team-chat-profile"
import type { StageMismatch, WorkspaceFailureReason } from "../model/failure"
import { knownToSource } from "../model/revision"
import type { ComposerSpeech } from "../../../dictation/model/spoken-words"
import {
  defaultModel,
  type Channel,
  type ModelRef,
  type Section,
  type SessionSummary,
} from "../model/workspace-index"
import type {
  ChannelDraft,
  ChannelFailure,
  OwnerOption,
  ResourceKind,
} from "../model/channel-draft"
import {
  focusedPane,
  panesOf,
  paneShowing,
  removePane,
  replaceItem,
  type Pane,
  type PaneLayout,
} from "../../split-panes/model/pane-layout"
import { paneItemKey, paneItemOf, sessionItem, type PaneItem } from "../model/pane-item"
import type { TerminalEntry } from "../model/terminal"
import { sameWidget, type WidgetRef } from "../../widgets/model/widget-ref"
import { keptConversations, retention, type Removal } from "../model/retention"
import type { OutputPin } from "../model/output-pins"
import { defaultFilter, listsWaiting, type AgentsFilter } from "../model/overview/filter"
import { inGroup, type AgentsGroup } from "../model/overview/agents-glance"
import { drawn, type SideColumn } from "../../model/side-column"
import type { WindowArrangement } from "../model/shown-window"
import type { SessionView } from "../model/session-groups"
import {
  askedStatus,
  isMoving,
  knownAs,
  placeOfChat,
  type ChatPlace,
} from "../model/chat-place"
import {
  handoverOf,
  signedOut,
  takesMessages,
  type Handover,
  type HandoverAsks,
} from "../model/handover"
import { keepShownDrafts, type Draft } from "../model/session-lifecycle"
import type { ChatPanel } from "../model/chat-panel"
import { noChatDetails, type ChatDetails } from "../model/chat-details"
import { unconfirmed, type Transcript, type TurnMessage } from "../model/transcript"
import type { DraftImage } from "../model/draft-images"
import type { JoinedDraft } from "../model/kept-draft"
import type { QuotedSelection } from "../../../conversation"
import {
  defaultAccess,
  settledBy,
  type AccessChoice,
  type AccessMode,
} from "../model/access"
import type {
  ShareDraft,
  ShareGrant,
  ShareRequest,
  SharingChoices,
  SharingFailure,
} from "../model/sharing"

export interface Answer {
  readonly approvalId: string
  readonly token: string
  readonly failure?: WorkspaceFailureReason
}

export interface Chrome {
  readonly sidebar: SideColumn
  readonly sessionList: SideColumn
  readonly sidebarWidth: number | null
  readonly sessionListWidth: number
}

export function drawnColumns(chrome: Chrome): { sidebar: boolean; sessionList: boolean } {
  return { sidebar: drawn(chrome.sidebar), sessionList: drawn(chrome.sessionList) }
}

export interface Tree {
  readonly collapsedSections: readonly string[]
  readonly chatContextFolded: readonly string[]
  readonly expandedChannels: readonly string[]
  readonly showAllChannels: readonly string[]
}

export type LoadStatus = "loading" | "ready" | "failed"

export type SessionListing = "unread" | "listed" | "absent"

export interface IndexRead {
  readonly read: string
  readonly heard: readonly string[]
  readonly outrun: boolean
}

export type ComposerDraft = Readonly<{ text: string; revision: number }>
export type ComposerSelection = Readonly<{
  draft: ComposerDraft | undefined
  imageIds?: readonly string[]
  quoteIds?: readonly string[]
}>

export type ReturnedDraft = Readonly<{ sideOf?: string; isHere: boolean }>
export type ComposerContents = Readonly<{
  text: ComposerDraft | undefined
  images: readonly DraftImage[] | undefined
  quotes: readonly QuotedSelection[] | undefined
}>
export type ComposerMessage = Readonly<{
  id: string
  returned?: ComposerContents
  joined?: JoinedDraft
}>

export function composerContents(
  state: Pick<WorkspaceState, "composerText" | "composerImages" | "composerQuotes">,
  sessionId: string,
): ComposerContents | undefined {
  const text = entry(state.composerText, sessionId)
  const images = entry(state.composerImages, sessionId)
  const quotes = entry(state.composerQuotes, sessionId)
  return text || images || quotes ? { text, images, quotes } : undefined
}

export function sameContents(
  a: ComposerContents,
  b: ComposerContents | undefined,
): boolean {
  return a.text === b?.text && a.images === b?.images && a.quotes === b?.quotes
}

export function isSpeaking(
  state: Pick<WorkspaceState, "composerSpeech">,
  sessionId: string,
): boolean {
  return entry(state.composerSpeech, sessionId)?.phase === "speaking"
}

export function speakingSession(
  state: Pick<WorkspaceState, "composerSpeech">,
): string | null {
  return (
    Object.keys(state.composerSpeech).find((sessionId) => isSpeaking(state, sessionId)) ??
    null
  )
}

export function holdsOutboxEntry(
  state: WorkspaceState,
  sessionId: string,
  message: TurnMessage,
): boolean {
  return entry(state.outbox, sessionId)?.includes(message) === true
}

export function isChatMoving(
  state: Pick<WorkspaceState, "chatPlaces" | "chatMoves">,
  sessionId: string,
): boolean {
  const place = placeOfChat(state.chatPlaces, sessionId)
  const move = entry(state.chatMoves, sessionId)
  return move?.phase === "committing" || (place !== undefined && isMoving(place))
}

export function isChatHeld(
  state: Pick<WorkspaceState, "chatPlaces" | "chatMoves" | "handover">,
  sessionId: string,
): boolean {
  return (
    isChatMoving(state, sessionId) ||
    !takesMessages(handoverOf(state.handover.chats, sessionId))
  )
}

export interface HandoverDesk {
  readonly chats: Readonly<Record<string, Handover>>
  readonly said: Readonly<Record<string, string>>
  readonly asks: HandoverAsks
  readonly answers: Readonly<Record<string, HandoverAnswer>>
  readonly dialog: HandoverDialog | null
}

export interface HandoverAnswer {
  readonly isWaiting: boolean
  readonly said: string | null
}

export interface HandoverDialog {
  readonly sessionId: string
  readonly asks: "hand-off" | "take-back"
}

export interface WorkspaceState {
  readonly status: LoadStatus
  readonly failure: WorkspaceFailureReason | null
  readonly failureStages: StageMismatch | null
  readonly reading: readonly IndexRead[]
  readonly sections: readonly Section[]
  readonly channels: readonly Channel[]
  readonly sessions: Readonly<Record<string, SessionSummary>>
  readonly guests: Readonly<Record<string, SessionSummary>>
  readonly sideChats: Readonly<Record<string, SessionSummary>>
  readonly drafts: Readonly<Record<string, Draft>>
  readonly terminals: Readonly<Record<string, TerminalEntry>>
  readonly catalogs: Readonly<Record<string, ModelCatalog>>
  readonly runtimes: Readonly<Record<string, HeldRuntimes<AgentRuntimeStatus>>>
  readonly describedRevision: number
  readonly transcripts: Readonly<Record<string, Transcript>>
  readonly heldSession: string | null
  readonly conversationRevisions: Readonly<Record<string, number>>
  readonly outbox: Readonly<Record<string, readonly TurnMessage[]>>
  readonly transcriptFailures: Readonly<Record<string, WorkspaceFailureReason>>
  readonly recentlyShown: readonly string[]
  readonly removed: readonly Removal[]
  readonly outputPins: readonly OutputPin[]
  readonly outputsDeletable: boolean
  readonly answers: Readonly<Record<string, readonly Answer[]>>
  readonly modelChoices: Readonly<Record<string, ModelChoice>>
  readonly chatProfiles: Readonly<Record<string, ChatProfilesRead>>
  readonly chatProfileReads: Readonly<Record<string, string>>
  readonly profilePicks: Readonly<Record<string, ChatProfilePick>>
  readonly chosenModels: Readonly<Record<string, ModelRef>>
  readonly stagedModels: Readonly<Record<string, ModelRef>>
  readonly confirmedAsk: Readonly<Record<string, true>>
  readonly accessChoices: Readonly<Record<string, AccessChoice>>
  readonly baseChoices: Readonly<Record<string, BaseChoice>>
  readonly startingAccess: AccessMode
  readonly startsByItself: boolean
  readonly startsInOwnWorktree: boolean
  readonly branchReads: Readonly<Record<string, BranchesRead>>
  readonly composerText: Readonly<Record<string, ComposerDraft>>
  readonly composerRevision: number
  readonly composerImages: Readonly<Record<string, readonly DraftImage[]>>
  readonly composerQuotes: Readonly<Record<string, readonly QuotedSelection[]>>
  readonly composerMessages: Readonly<Record<string, ComposerMessage>>
  readonly composerSpeech: Readonly<Record<string, ComposerSpeech>>
  readonly returnedDrafts: Readonly<Record<string, ReturnedDraft>>
  readonly panes: PaneLayout | null
  readonly panels: Readonly<Record<string, ChatPanel>>
  readonly panelled: readonly string[]
  readonly turnAsked: TurnAsked | null
  readonly panelAsked: number
  readonly panelSet: { readonly count: number; readonly open: boolean }
  readonly chatDetails: ChatDetails
  readonly view: SessionView
  readonly content: ContentView
  readonly overview: OverviewState
  readonly chrome: Chrome
  readonly arrangement: WindowArrangement | null
  readonly panelOpen: boolean
  readonly tree: Tree
  readonly shareable: boolean
  readonly pinnable: boolean
  readonly chatsMove: boolean
  readonly share: ShareDialog | null
  readonly channelMaking: {
    readonly creatable: boolean
    readonly pickable: boolean
    readonly sources: boolean
    readonly home: string | null
  }
  readonly channelCreation: ChannelCreation | null
  readonly places: Readonly<Record<string, PlaceSwitch>>
  readonly foldersLink: boolean
  readonly chatPlaces: Readonly<Record<string, ChatPlace>>
  readonly chatMoves: Readonly<Record<string, PlaceSwitch>>
  readonly handover: HandoverDesk
  readonly renaming: { readonly sessionId: string; readonly draft: string } | null
  readonly deleteAsked: string | null
  readonly shareChange: {
    readonly sessionId: string
    readonly change: ShareChange
  } | null
  readonly gateways: Readonly<
    Record<string, import("../model/gateway-id").GatewaySnapshot>
  >
  readonly activeGatewayId: string
  readonly organizationGatewayIds: readonly string[]
  readonly panesByWorkspace: Readonly<
    Record<string, { readonly panes: PaneLayout | null; readonly view: SessionView }>
  >
  readonly tabLayouts: Readonly<Record<string, PaneLayout | null>>
  readonly linkPreview: LinkPreview | null
  readonly pageStarts: Readonly<Record<string, PageStart>>
}

export interface TurnAsked {
  readonly sessionId: string
  readonly place: TurnPlace
}

export interface PageStart {
  readonly url: string
  readonly private: boolean
}

export interface ChannelCreation {
  readonly opening: string
  readonly draft: ChannelDraft
  readonly requestId: string | null
  readonly creating: boolean
  readonly failure: ChannelFailure | null
  readonly leftOut: number
  readonly kinds: Readonly<Record<string, ResourceKind>>
  readonly landing: readonly string[]
  readonly owners: readonly OwnerOption[]
}

export interface ShareDialog {
  readonly sessionId: string
  readonly opening: string
  readonly grants: readonly ShareGrant[] | null
  readonly choices: SharingChoices | null
  readonly reading: string | null
  readonly readFailure: ShareReadFailure | null
  readonly settled: ShareSettled | null
  readonly confirming: ShareConfirming | null
  readonly draft: ShareDraft
}

export interface ShareReadFailure {
  readonly part: "grants" | "choices"
  readonly reason: SharingFailure
}

export interface ShareConfirming {
  readonly credentialId: string
  readonly policyRevision: number
}

export interface ShareSettled {
  readonly change: ShareChange
  readonly outcome: "done" | SharingFailure
  readonly listed: boolean
}

export type ShareChange =
  | { readonly kind: "share"; readonly request: ShareRequest }
  | {
      readonly kind: "revoke"
      readonly credentialId: string
      readonly expectedPolicyRevision: number
    }

export type ContentView = "panes" | "agents" | { readonly widget: WidgetRef }

export type ContentKind = "panes" | "agents" | "widget"

export function contentKind(content: ContentView): ContentKind {
  return typeof content === "object" ? "widget" : content
}

export function windowWidget(content: ContentView): WidgetRef | null {
  return typeof content === "object" ? content.widget : null
}

export function sameContent(a: ContentView, b: ContentView): boolean {
  if (typeof a === "string" || typeof b === "string") return a === b
  return sameWidget(a.widget, b.widget)
}

export interface OverviewState {
  readonly selected: string | null
  readonly filter: AgentsFilter
  readonly group: AgentsGroup | null
}

export const initialWorkspace: WorkspaceState = {
  status: "loading",
  failure: null,
  failureStages: null,
  reading: [],
  sections: [],
  channels: [],
  sessions: {},
  guests: {},
  sideChats: {},
  drafts: {},
  terminals: {},
  catalogs: {},
  runtimes: {},
  describedRevision: 0,
  transcripts: {},
  heldSession: null,
  conversationRevisions: {},
  outbox: {},
  transcriptFailures: {},
  recentlyShown: [],
  removed: [],
  outputPins: [],
  outputsDeletable: false,
  answers: {},
  chosenModels: {},
  stagedModels: {},
  confirmedAsk: {},
  modelChoices: {},
  chatProfiles: {},
  chatProfileReads: {},
  profilePicks: {},
  accessChoices: {},
  baseChoices: {},
  startingAccess: defaultAccess,
  startsByItself: false,
  startsInOwnWorktree: false,
  branchReads: {},
  composerText: {},
  composerRevision: 0,
  composerImages: {},
  composerQuotes: {},
  composerMessages: {},
  composerSpeech: {},
  returnedDrafts: {},
  panes: null,
  panels: {},
  panelled: [],
  turnAsked: null,
  panelAsked: 0,
  panelSet: { count: 0, open: false },
  view: { channelId: "" },
  content: "panes",
  overview: { selected: null, filter: defaultFilter, group: null },
  chrome: {
    sidebar: { open: true, folded: false },
    sessionList: { open: true, folded: false },
    sidebarWidth: null,
    sessionListWidth: 312,
  },
  arrangement: null,
  panelOpen: false,
  chatDetails: noChatDetails,
  tree: {
    collapsedSections: [],
    chatContextFolded: [],
    expandedChannels: [],
    showAllChannels: [],
  },
  shareable: false,
  pinnable: false,
  chatsMove: false,
  share: null,
  channelMaking: { creatable: false, pickable: false, sources: false, home: null },
  channelCreation: null,
  places: {},
  foldersLink: false,
  chatPlaces: {},
  chatMoves: {},
  handover: { chats: {}, said: {}, asks: signedOut, answers: {}, dialog: null },
  renaming: null,
  deleteAsked: null,
  shareChange: null,
  gateways: {},
  activeGatewayId: LOCAL_GATEWAY_ID,
  organizationGatewayIds: [],
  panesByWorkspace: {},
  tabLayouts: {},
  linkPreview: null,
  pageStarts: {},
}

export function entry<T>(
  record: Readonly<Record<string, T>>,
  key: string,
): T | undefined {
  return Object.hasOwn(record, key) ? record[key] : undefined
}

export function sessionOf(
  state: Pick<WorkspaceState, "sessions" | "guests" | "sideChats">,
  sessionId: string,
): SessionSummary | undefined {
  return (
    entry(state.sessions, sessionId) ??
    entry(state.guests, sessionId) ??
    entry(state.sideChats, sessionId)
  )
}

export function sideChatOf(
  state: Pick<WorkspaceState, "sideChats">,
  sessionId: string,
): SessionSummary | undefined {
  return Object.values(state.sideChats).find((side) => side.sideOf === sessionId)
}

export function chatHolding(
  state: Pick<WorkspaceState, "sideChats">,
  sessionId: string,
): string {
  return entry(state.sideChats, sessionId)?.sideOf ?? sessionId
}

export function draftOf(state: WorkspaceState, sessionId: string): Draft | undefined {
  return entry(state.drafts, sessionId)
}

export function channelOf(state: WorkspaceState, channelId: string): Channel | undefined {
  return state.channels.find((channel) => channel.id === channelId)
}

export function gatewayRuntimes(
  state: WorkspaceState,
  gatewayId: string,
): HeldRuntimes<AgentRuntimeStatus> | undefined {
  return entry(state.runtimes, gatewayId)
}

export function gatewayModels(
  state: WorkspaceState,
  gatewayId: string,
): readonly ComposerModel[] {
  return catalogModels(entry(state.catalogs, gatewayId))
}

export function modelsWhere(state: WorkspaceState, id: string): readonly ComposerModel[] {
  return gatewayModels(state, chatGateway(state, id))
}

export function sessionModels(
  state: WorkspaceState,
  sessionId: string,
): readonly ComposerModel[] {
  const channelId =
    entry(state.drafts, sessionId)?.channelId ?? sessionOf(state, sessionId)?.channelId
  return modelsWhere(state, channelId ?? sessionId)
}

export function channelStartsOn(
  state: WorkspaceState,
  channelId: string,
): ModelRef | undefined {
  const channel = channelOf(state, channelId)
  if (!channel?.agents)
    return channel?.defaults?.model ?? defaultModel(modelsWhere(state, channelId))
  const model = channel.defaults?.model
  return model && channelRuns(state, channelId, model) ? model : undefined
}

export function channelRuns(
  state: WorkspaceState,
  channelId: string,
  model: ModelRef,
): boolean {
  const agents = channelOf(state, channelId)?.agents
  const agent = agentForProvider(model.provider)
  return !agents || agents.some((run) => run.agent === agent)
}

export function gatewayStartsOn(
  state: WorkspaceState,
  gatewayId: string,
): ModelRef | undefined {
  const held = state.channels.filter(
    (channel) => parseQualifiedId(channel.id).gatewayId === gatewayId,
  )
  const home = qualifyEntityId(gatewayId, DEFAULT_CHANNEL_ID)
  if (held.some((channel) => channel.id === home)) return channelStartsOn(state, home)
  return held.length > 0 && !held.some((channel) => channel.agents)
    ? defaultModel(gatewayModels(state, gatewayId))
    : undefined
}

export { isDefaultChannel } from "../model/gateway-id"

export function defaultChannelOf(state: WorkspaceState): string {
  return qualifyEntityId(state.activeGatewayId, DEFAULT_CHANNEL_ID)
}

export function draftModel(state: WorkspaceState, draft: Draft): ModelRef | undefined {
  return draft.model ?? channelStartsOn(state, draft.channelId)
}

export function listedSessions(state: WorkspaceState): SessionSummary[] {
  return Object.values(state.sessions)
}

export function setOwn<T>(record: Record<string, T>, key: string, value: T): void {
  Object.defineProperty(record, key, {
    value,
    enumerable: true,
    writable: true,
    configurable: true,
  })
}

type HeldIn = "sessions" | "guests" | "sideChats"

function heldIn(session: SessionSummary): HeldIn {
  if (session.sideOf !== undefined) return "sideChats"
  return session.access === undefined ? "sessions" : "guests"
}

export function withSession(
  state: WorkspaceState,
  given: SessionSummary,
): WorkspaceState {
  return withSessions(state, [given])
}

export function withSessions(
  state: WorkspaceState,
  givenList: readonly SessionSummary[],
): WorkspaceState {
  const changed: Partial<Record<HeldIn, Record<string, SessionSummary>>> = {}
  for (const given of givenList) {
    const session = askedStatus(given, placeOfChat(state.chatPlaces, given.id))
    const place = heldIn(session)
    if (entry(changed[place] ?? state[place], session.id) === session) continue
    const held = (changed[place] ??= { ...state[place] })
    setOwn(held, session.id, session)
  }
  return Object.keys(changed).length === 0 ? state : { ...state, ...changed }
}

export function itemIn(pane: Pane): PaneItem | null {
  return paneItemOf(pane.item)
}

export function sessionIn(pane: Pane): string | undefined {
  const item = itemIn(pane)
  return item?.kind === "session" ? item.sessionId : undefined
}

export function paneShowingItem(panes: PaneLayout, item: PaneItem): Pane | undefined {
  return paneShowing(panes, paneItemKey(item))
}

export function paneShowingSession(
  panes: PaneLayout,
  sessionId: string,
): Pane | undefined {
  return paneShowingItem(panes, sessionItem(sessionId))
}

export function paneIds(panes: PaneLayout | null): string[] {
  return panes ? panesOf(panes).flatMap((pane) => sessionIn(pane) ?? []) : []
}

export function overviewShows(state: WorkspaceState, sessionId: string): boolean {
  if (state.content !== "agents") return false
  if (state.overview.selected === sessionId) return true
  const session = sessionOf(state, sessionId)
  return (
    session !== undefined &&
    listsWaiting(session, state.overview.filter) &&
    inGroup(session, state.overview.group)
  )
}

export function onScreen(state: WorkspaceState, sessionId: string): boolean {
  return (
    (state.panes !== null &&
      paneShowingSession(state.panes, chatHolding(state, sessionId)) !== undefined) ||
    overviewShows(state, sessionId)
  )
}

export function overviewShownIds(state: WorkspaceState): string[] {
  if (state.content !== "agents") return []
  const { selected } = state.overview
  const waiting = listedSessions(state)
    .filter((session) => session.id !== selected && overviewShows(state, session.id))
    .sort((a, b) => b.updatedAt - a.updatedAt || (a.id < b.id ? -1 : 1))
    .map((session) => session.id)
  const chosen = selected !== null && sessionOf(state, selected) ? [selected] : []
  return [...chosen, ...waiting].slice(0, retention.overviewConversations)
}

export function shownIds(state: WorkspaceState): Set<string> {
  const held = state.heldSession === null ? [] : [state.heldSession]
  const viewed = state.chatDetails.view ? [state.chatDetails.view.sessionId] : []
  const inPanes = paneIds(state.panes)
  return new Set([
    ...inPanes,
    ...inPanes.flatMap((sessionId) => sideChatOf(state, sessionId)?.id ?? []),
    ...overviewShownIds(state),
    ...held,
    ...viewed,
  ])
}

export function keepShownFailures(state: WorkspaceState): WorkspaceState {
  const failed = Object.keys(state.transcriptFailures)
  if (failed.length === 0) return state
  const shown = shownIds(state)
  if (failed.every((id) => shown.has(id))) return state
  return {
    ...state,
    transcriptFailures: Object.fromEntries(
      Object.entries(state.transcriptFailures).filter(([id]) => shown.has(id)),
    ),
  }
}

export function withTranscript(
  state: WorkspaceState,
  incoming: Transcript,
): WorkspaceState {
  const id = incoming.sessionId
  const previous = entry(state.transcripts, id)
  if (previous === incoming) return state
  const transcript = preserveTranscriptMetadata(previous, incoming)
  const sent = entry(state.outbox, id) ?? []
  const waiting = unconfirmed(sent, transcript)
  const answer = entry(state.answers, id)
  const choice = entry(state.accessChoices, id)
  const access = settledBy(choice, transcript)
  const shown = shownIds(state)
  const recentlyShown = shownRecently(state.recentlyShown, shown)
  const transcripts = keptConversations(
    { ...state.transcripts, [id]: transcript },
    shown,
    (sessionId) => {
      const at = recentlyShown.indexOf(sessionId)
      return at >= 0
        ? Number.MAX_SAFE_INTEGER - at
        : (sessionOf(state, sessionId)?.updatedAt ?? 0)
    },
  )
  return {
    ...state,
    transcripts,
    recentlyShown,
    conversationRevisions: { ...state.conversationRevisions, [id]: transcript.revision },
    transcriptFailures: without(state.transcriptFailures, id),
    ...composerSettled(state, transcript),
    outbox:
      waiting === sent
        ? state.outbox
        : waiting.length > 0
          ? { ...state.outbox, [id]: waiting }
          : without(state.outbox, id),
    answers: settledAnswers(state.answers, id, answer, transcript),
    accessChoices:
      access === choice
        ? state.accessChoices
        : access
          ? { ...state.accessChoices, [id]: access }
          : without(state.accessChoices, id),
  }
}

function composerSettled(
  state: WorkspaceState,
  { sessionId, messages }: Transcript,
): Partial<WorkspaceState> {
  const named = entry(state.composerMessages, sessionId)
  if (!named?.returned && !named?.joined) return {}
  const hasArrived = (id: string) => messages.some((message) => message.id === id)
  if (hasArrived(named.id))
    return {
      composerText: without(state.composerText, sessionId),
      composerImages: without(state.composerImages, sessionId),
      composerQuotes: without(state.composerQuotes, sessionId),
      composerMessages: without(state.composerMessages, sessionId),
    }
  const { joined, ...rest } = named
  if (!joined || !hasArrived(joined.id)) return {}
  const held = entry(state.composerText, sessionId)
  const typed =
    joined.text !== "" && held?.text.startsWith(`${joined.text}\n`)
      ? held.text.slice(joined.text.length + 1)
      : held?.text
  const revision = state.composerRevision + 1
  const images = entry(state.composerImages, sessionId)?.filter(
    (image) => !joined.imageIds.includes(image.id),
  )
  const quotes = entry(state.composerQuotes, sessionId)?.filter(
    (quote) => !joined.quoteIds.includes(quote.id),
  )
  return {
    composerRevision: revision,
    composerText: typed
      ? { ...state.composerText, [sessionId]: { text: typed, revision } }
      : without(state.composerText, sessionId),
    composerImages: images?.length
      ? { ...state.composerImages, [sessionId]: images }
      : without(state.composerImages, sessionId),
    composerQuotes: quotes?.length
      ? { ...state.composerQuotes, [sessionId]: quotes }
      : without(state.composerQuotes, sessionId),
    composerMessages: { ...state.composerMessages, [sessionId]: rest },
  }
}

function preserveTranscriptMetadata(
  previous: Transcript | undefined,
  next: Transcript,
): Transcript {
  if (!previous) return next
  const model =
    previous.model &&
    next.model &&
    previous.model.provider === next.model.provider &&
    previous.model.modelId === next.model.modelId
      ? previous.model
      : next.model
  const modelControl =
    previous.modelControl &&
    next.modelControl &&
    sameModelControl(previous.modelControl, next.modelControl)
      ? previous.modelControl
      : next.modelControl
  const runtime =
    previous.runtime &&
    next.runtime &&
    previous.runtime.workspace === next.runtime.workspace &&
    previous.runtime.modelName === next.runtime.modelName &&
    previous.runtime.contextWindowTokens === next.runtime.contextWindowTokens
      ? previous.runtime
      : next.runtime
  const access =
    previous.access &&
    next.access &&
    previous.access.mode === next.access.mode &&
    previous.access.changing === next.access.changing &&
    previous.access.modes.length === next.access.modes.length &&
    previous.access.modes.every((mode, index) => mode === next.access?.modes[index])
      ? previous.access
      : next.access
  const lease =
    previous.lease &&
    next.lease &&
    previous.lease.state === next.lease.state &&
    previous.lease.environment === next.lease.environment &&
    previous.lease.host === next.lease.host &&
    previous.lease.cause === next.lease.cause &&
    previous.lease.refusal === next.lease.refusal
      ? previous.lease
      : next.lease
  if (
    model === next.model &&
    modelControl === next.modelControl &&
    runtime === next.runtime &&
    access === next.access &&
    lease === next.lease
  ) {
    return next
  }
  return {
    ...next,
    ...(model !== undefined ? { model } : {}),
    ...(modelControl !== undefined ? { modelControl } : {}),
    ...(runtime !== undefined ? { runtime } : {}),
    ...(access !== undefined ? { access } : {}),
    ...(lease !== undefined ? { lease } : {}),
  }
}

function sameModelControl(
  a: NonNullable<Transcript["modelControl"]>,
  b: NonNullable<Transcript["modelControl"]>,
): boolean {
  if (a === b) return true
  if (a.effect !== b.effect) return false
  if (a.pending === b.pending) return true
  if (!a.pending || !b.pending) return false
  return (
    a.pending.requestId === b.pending.requestId &&
    a.pending.requestedModel === b.pending.requestedModel &&
    a.pending.status === b.pending.status
  )
}

function shownRecently(
  before: readonly string[],
  shown: ReadonlySet<string>,
): readonly string[] {
  const next = [...shown, ...before.filter((id) => !shown.has(id))].slice(
    0,
    retention.recentlyShown,
  )
  return next.length === before.length && next.every((id, at) => id === before[at])
    ? before
    : next
}

export function without<T>(
  record: Readonly<Record<string, T>>,
  key: string,
): Readonly<Record<string, T>> {
  if (!Object.hasOwn(record, key)) return record
  const rest = { ...record }
  delete rest[key]
  return rest
}

export function withPanes(
  state: WorkspaceState,
  panes: PaneLayout | null,
): WorkspaceState {
  if (panes === state.panes) return state
  const kept = new Set([
    ...paneIds(panes),
    ...Object.values(state.panesByWorkspace).flatMap((saved) => paneIds(saved.panes)),
    ...Object.values(state.tabLayouts).flatMap((saved) => paneIds(saved)),
    ...Object.keys(state.composerText),
    ...Object.keys(state.composerImages),
    ...Object.keys(state.composerQuotes),
    ...Object.keys(state.composerSpeech).filter((id) => isSpeaking(state, id)),
  ])
  const drafts = keepShownDrafts(state.drafts, kept)
  const dropped =
    drafts === state.drafts
      ? []
      : Object.keys(state.drafts).filter((id) => !Object.hasOwn(drafts, id))
  return keepShownFailures({ ...letGoOfDrafts(state, dropped), panes })
}

export function withoutPanels(
  state: WorkspaceState,
  ids: readonly string[],
): Pick<WorkspaceState, "panels" | "pageStarts"> {
  const pages = ids.flatMap((id) =>
    (Object.hasOwn(state.panels, id) ? (state.panels[id]?.tabs ?? []) : []).map(
      (tab) => tab.id,
    ),
  )
  return {
    panels: ids.reduce(without, state.panels),
    pageStarts: pages.reduce(without, state.pageStarts),
  }
}

export function letGoOfDrafts(
  state: WorkspaceState,
  ids: readonly string[],
): WorkspaceState {
  const gone = ids.filter((id) => Object.hasOwn(state.drafts, id))
  if (gone.length === 0) return state
  return {
    ...state,
    drafts: gone.reduce(without, state.drafts),
    composerText: gone.reduce(without, state.composerText),
    composerImages: gone.reduce(without, state.composerImages),
    composerQuotes: gone.reduce(without, state.composerQuotes),
    composerMessages: gone.reduce(without, state.composerMessages),
    composerSpeech: gone.reduce(without, state.composerSpeech),
    accessChoices: gone.reduce(without, state.accessChoices),
    baseChoices: gone.reduce(without, state.baseChoices),
    ...withoutPanels(state, gone),
  }
}

export function keptDraftIn(
  state: WorkspaceState,
  channelId: string,
): string | undefined {
  const shown = new Set(state.panes ? paneIds(state.panes) : [])
  const { gatewayId } = parseQualifiedId(channelId)
  const takesHomeless = channelId === qualifyEntityId(gatewayId, DEFAULT_CHANNEL_ID)
  const isHomeless = (draft: Draft) =>
    parseQualifiedId(draft.channelId).gatewayId === gatewayId &&
    channelOf(state, draft.channelId) === undefined
  return Object.values(state.drafts)
    .filter(
      (draft) =>
        (draft.channelId === channelId || (takesHomeless && isHomeless(draft))) &&
        !shown.has(draft.id) &&
        (Object.hasOwn(state.composerText, draft.id) ||
          Object.hasOwn(state.composerImages, draft.id) ||
          Object.hasOwn(state.composerQuotes, draft.id) ||
          isSpeaking(state, draft.id)),
    )
    .at(-1)?.id
}

export function toggled(
  ids: readonly string[],
  id: string,
  include: boolean,
): readonly string[] {
  const has = ids.includes(id)
  if (has === include) return ids
  return include ? [...ids, id] : ids.filter((other) => other !== id)
}

export function focusedChannel(state: WorkspaceState): string | undefined {
  if (!state.panes) return undefined
  const item = itemIn(focusedPane(state.panes))
  if (item?.kind === "terminal") return state.terminals[item.terminalId]?.channelId
  const sessionId = sessionIn(focusedPane(state.panes))
  if (sessionId === undefined) return undefined
  return sessionOf(state, sessionId)?.channelId ?? draftOf(state, sessionId)?.channelId
}

export function canChooseModel(state: WorkspaceState, sessionId: string): boolean {
  const session = sessionOf(state, sessionId)
  return !!draftOf(state, sessionId) || (!!session && knownToSource(session))
}

export function viewSelection(
  state: WorkspaceState,
  sessionId: string,
): ModelSelection | undefined {
  const transcript = entry(state.transcripts, sessionId)
  if (transcript?.agent && transcript.model)
    return { agent: transcript.agent, modelId: transcript.model.modelId }
  const model = sessionOf(state, sessionId)?.model
  const agent = model && agentForProvider(model.provider)
  return agent && model ? { agent, modelId: model.modelId } : undefined
}

export function modelForNextTurn(
  state: WorkspaceState,
  sessionId: string,
): ModelRef | undefined {
  const session = sessionOf(state, sessionId)
  if (session && knownToSource(session)) {
    return (
      entry(state.stagedModels, sessionId) ??
      entry(state.transcripts, sessionId)?.model ??
      session.model
    )
  }
  const draft = draftOf(state, sessionId)
  return (
    (draft && draftModel(state, draft)) ??
    entry(state.chosenModels, sessionId) ??
    sessionOf(state, sessionId)?.model
  )
}

export function forgetSession(state: WorkspaceState, sessionId: string): WorkspaceState {
  return {
    ...state,
    ...withoutPanels(state, [sessionId]),
    sessions: without(state.sessions, sessionId),
    guests: without(state.guests, sessionId),
    sideChats: without(state.sideChats, sessionId),
    transcripts: without(state.transcripts, sessionId),
    conversationRevisions: without(state.conversationRevisions, sessionId),
    transcriptFailures: without(state.transcriptFailures, sessionId),
    outbox: without(state.outbox, sessionId),
    handover: {
      ...state.handover,
      said: without(state.handover.said, sessionId),
      dialog:
        state.handover.dialog?.sessionId === sessionId ? null : state.handover.dialog,
    },
    answers: without(state.answers, sessionId),
    chosenModels: without(state.chosenModels, sessionId),
    stagedModels: without(state.stagedModels, sessionId),
    confirmedAsk: without(state.confirmedAsk, sessionId),
    accessChoices: without(state.accessChoices, sessionId),
    baseChoices: without(state.baseChoices, sessionId),
    modelChoices: without(state.modelChoices, sessionId),
    chatProfiles: without(state.chatProfiles, sessionId),
    chatProfileReads: without(state.chatProfileReads, sessionId),
    profilePicks: without(state.profilePicks, sessionId),
    composerText: without(state.composerText, sessionId),
    composerImages: without(state.composerImages, sessionId),
    composerQuotes: without(state.composerQuotes, sessionId),
    composerMessages: without(state.composerMessages, sessionId),
    composerSpeech: without(state.composerSpeech, sessionId),
    returnedDrafts: without(state.returnedDrafts, sessionId),
    overview:
      state.overview.selected === sessionId
        ? { ...state.overview, selected: null }
        : state.overview,
    renaming: state.renaming?.sessionId === sessionId ? null : state.renaming,
    deleteAsked: state.deleteAsked === sessionId ? null : state.deleteAsked,
  }
}

export function forgetSessionKeepingInput(
  state: WorkspaceState,
  sessionId: string,
): WorkspaceState {
  const { composerText, composerImages, composerQuotes, composerSpeech } = state
  return {
    ...forgetSession(state, sessionId),
    composerText,
    composerImages,
    composerQuotes,
    composerSpeech,
  }
}

export function rehomeDraft(
  state: WorkspaceState,
  from: string,
  to: string,
): WorkspaceState {
  const draft = draftOf(state, from)
  if (!draft || from === to || sessionOf(state, to) || draftOf(state, to)) return state
  return {
    ...renamed(state, from, to),
    drafts: { ...without(state.drafts, from), [to]: { ...draft, id: to } },
  }
}

export function startsIn(
  state: WorkspaceState,
  project: string,
  sessionId: string,
): string {
  const channel = channelOf(state, project)
  if (!channel) return project
  return channelOnGateway(channel, chatGateway(state, sessionId)) ?? project
}

export function chatGateway(
  state: Pick<WorkspaceState, "sessions">,
  sessionId: string,
): string {
  return (
    entry(state.sessions, sessionId)?.gatewayId ?? parseQualifiedId(sessionId).gatewayId
  )
}

export function outputsAt(
  state: Pick<WorkspaceState, "sessions" | "transcripts">,
  sessionId: string,
): string {
  return entry(state.transcripts, sessionId)?.gatewayId ?? chatGateway(state, sessionId)
}

export function chatNamed(
  state: Pick<WorkspaceState, "chatPlaces" | "gateways">,
  id: string,
): string {
  const { gatewayId, rawId } = parseQualifiedId(id)
  return knownAs(
    {
      boxes: { has: (at) => Boolean(entry(state.gateways, at)?.cloudBox) },
      placed: { has: (at) => placeOfChat(state.chatPlaces, at) !== undefined },
    },
    gatewayId,
    rawId,
  )
}

export function chatSpokenOf(
  state: Pick<
    WorkspaceState,
    "sessions" | "sideChats" | "transcripts" | "chatPlaces" | "gateways"
  >,
  writtenIn: string,
  id: string,
): SessionSummary | undefined {
  const at = (gatewayId: string) => {
    const named = chatNamed(state, qualifyEntityId(gatewayId, id))
    return entry(state.sessions, named) ?? entry(state.sideChats, named)
  }
  return at(outputsAt(state, writtenIn)) ?? at(parseQualifiedId(writtenIn).gatewayId)
}

export function isReadWhereItRuns(state: WorkspaceState, sessionId: string): boolean {
  return (
    Object.hasOwn(state.transcripts, sessionId) &&
    outputsAt(state, sessionId) === chatGateway(state, sessionId)
  )
}

export function isReadable(state: WorkspaceState, sessionId: string): boolean {
  const session = sessionOf(state, sessionId)
  return session !== undefined && knownToSource(session)
}

function rekeyed<T>(
  record: Readonly<Record<string, T>>,
  from: string,
  to: string,
): Readonly<Record<string, T>> {
  if (!Object.hasOwn(record, from)) return record
  const { [from]: value, ...rest } = record
  return { ...rest, [to]: value as T }
}

function renamed(state: WorkspaceState, from: string, to: string): WorkspaceState {
  const moved = <T>(record: Readonly<Record<string, T>>) => rekeyed(record, from, to)
  const item = (id: string) => paneItemKey(sessionItem(id))
  const layout = (panes: PaneLayout | null) => {
    const twice = panes && paneShowing(panes, item(to)) && paneShowing(panes, item(from))
    return twice
      ? removePane(panes, twice.key)
      : panes && replaceItem(panes, item(from), item(to))
  }
  const { view, hidden } = state.chatDetails
  return {
    ...state,
    chatDetails: {
      ...state.chatDetails,
      view: view?.sessionId === from ? { ...view, sessionId: to } : view,
      hidden: hidden.map((each) =>
        each.sessionId === from ? { ...each, sessionId: to } : each,
      ),
    },
    panes: layout(state.panes),
    panesByWorkspace: Object.fromEntries(
      Object.entries(state.panesByWorkspace).map(([id, saved]) => [
        id,
        { ...saved, panes: layout(saved.panes) },
      ]),
    ),
    tabLayouts: Object.fromEntries(
      Object.entries(state.tabLayouts).map(([id, panes]) => [id, layout(panes)]),
    ),
    panels: moved(state.panels),
    transcripts: moved(state.transcripts),
    chosenModels: moved(state.chosenModels),
    stagedModels: moved(state.stagedModels),
    confirmedAsk: moved(state.confirmedAsk),
    accessChoices: moved(state.accessChoices),
    baseChoices: moved(state.baseChoices),
    modelChoices: moved(state.modelChoices),
    chatProfiles: moved(state.chatProfiles),
    chatProfileReads: moved(state.chatProfileReads),
    profilePicks: moved(state.profilePicks),
    composerText: moved(state.composerText),
    composerImages: moved(state.composerImages),
    composerQuotes: moved(state.composerQuotes),
    composerMessages: moved(state.composerMessages),
    composerSpeech: moved(state.composerSpeech),
    overview:
      state.overview.selected === from
        ? { ...state.overview, selected: to }
        : state.overview,
  }
}

function settledAnswers(
  answers: WorkspaceState["answers"],
  id: string,
  given: readonly Answer[] | undefined,
  transcript: Transcript,
): WorkspaceState["answers"] {
  if (!given) return answers
  const asked = new Set(transcript.approvals.map((approval) => approval.id))
  const open = given.filter((answer) => asked.has(answer.approvalId))
  if (open.length === given.length) return answers
  return open.length > 0 ? { ...answers, [id]: open } : without(answers, id)
}

export function answerOf(
  state: WorkspaceState,
  sessionId: string,
  approvalId: string,
): Answer | undefined {
  return entry(state.answers, sessionId)?.find(
    (answer) => answer.approvalId === approvalId,
  )
}

export function answeredElsewhere(
  answer: Answer | undefined,
  approvalId: string,
): boolean {
  return answer?.approvalId === approvalId && answer.failure === "not-waiting"
}

export function answering(answer: Answer | undefined, approvalId: string): boolean {
  return answer?.approvalId === approvalId && answer.failure === undefined
}
