import type { TurnPlace } from "../../model/chat-address"
import type { LinkPreview } from "../../browser/model/link-preview"
import type { AgentRuntimeStatus } from "@nessa/client/internal"
import type { HeldRuntimes } from "../model/agent-runtimes"
import type { PlaceSwitch } from "../model/project-place"
import { agentForProvider, type ComposerModel } from "../../model/composer-options"
import { catalogModels, type ModelCatalog } from "../../model/model-catalog"
import {
  DEFAULT_CHANNEL_ID,
  LOCAL_GATEWAY_ID,
  parseQualifiedId,
  qualifyEntityId,
} from "../model/gateway-id"
import type { ModelChoice, ModelSelection } from "../model/model-choice"
import type { ChatProfilePick, ChatProfilesRead } from "../model/team-chat-profile"
/**
 * The workspace as the window holds it: the source's index and the
 * transcripts it has loaded, the new sessions not yet started, where each
 * conversation sits, and the window's own arrangement — which columns are
 * open, what the session list shows, which parts of the sidebar are folded.
 *
 * The source owns sessions; this is a projection of them plus what only the
 * window decides. Use cases in `usecases/` are pure functions over it, and
 * the store in `adapters/store/` applies them.
 */
import type { StageMismatch, WorkspaceFailureReason } from "../model/failure"
import { knownToSource } from "../model/revision"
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
import type { QuotedSelection } from "../model/quoted-selections"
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

/** An answer given to one approval: on its way, or refused with the reason. */
export interface Answer {
  readonly approvalId: string
  /** This answer's own, so only its refusal — not an earlier one's — sets it aside. */
  readonly token: string
  readonly failure?: WorkspaceFailureReason
}

/**
 * The side columns, each shown or hidden by the person's choice and folded
 * for room by the window (`SideColumn`), so a fold lifts on its own once
 * there is room again (`usecases/navigation.ts`).
 */
export interface Chrome {
  readonly sidebar: SideColumn
  readonly sessionList: SideColumn
  /** A width the person dragged the sidebar to; each layout has its own until then. */
  readonly sidebarWidth: number | null
  readonly sessionListWidth: number
}

/** Which side columns are drawn: open by the person's choice, and not folded for room. */
export function drawnColumns(chrome: Chrome): { sidebar: boolean; sessionList: boolean } {
  return { sidebar: drawn(chrome.sidebar), sessionList: drawn(chrome.sessionList) }
}

/** What is folded in the sidebar, and in Chat context. */
export interface Tree {
  readonly collapsedSections: readonly string[]
  /**
   * Chat context's sections folded from their headers, by section id. One
   * set for every chat, so a section folded in one stays folded in the next.
   */
  readonly chatContextFolded: readonly string[]
  /** Channels disclosing their sessions, in the sidebar that shows them inline. */
  readonly expandedChannels: readonly string[]
  /** Channels showing every session rather than the newest few. */
  readonly showAllChannels: readonly string[]
}

export type LoadStatus = "loading" | "ready" | "failed"

/**
 * Whether the workspace lists a conversation: unread until the index is
 * read (`status === "ready"`; a failed index stays unread), then listed or
 * absent. The subagents panel's answer reads this (`selectSessionListing`).
 */
export type SessionListing = "unread" | "listed" | "absent"

/** A read of the index on its way, and the sessions the stream brought since it was asked. */
export interface IndexRead {
  readonly read: string
  readonly heard: readonly string[]
  /**
   * A read asked after this one has answered and been applied: this one's
   * answer, whenever it comes, is older than what the window holds, and is
   * let go unread.
   */
  readonly outrun: boolean
}

export type ComposerDraft = Readonly<{ text: string; revision: number }>
export type ComposerSelection = Readonly<{
  draft: ComposerDraft | undefined
  imageIds?: readonly string[]
  quoteIds?: readonly string[]
}>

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
  /** Why the index could not be read, when it could not. */
  readonly failure: WorkspaceFailureReason | null
  /**
   * Both stages when `failure` is `wrong-stage`. Absent for every other
   * reason, including after a later read clears the failure.
   */
  readonly failureStages: StageMismatch | null
  /**
   * The reads of the index on their way, each by the name it was asked
   * under, with the sessions the stream brought since that read was asked —
   * which the read may predate. A session a read does not list is taken out
   * unless the stream brought it since that same read was asked: what came
   * before it, the read is the newer word on. Empty when none is on its way.
   */
  readonly reading: readonly IndexRead[]
  readonly sections: readonly Section[]
  readonly channels: readonly Channel[]
  readonly sessions: Readonly<Record<string, SessionSummary>>
  /**
   * Chats someone shared with the person, by id: opened in the same pane as
   * the person's own, never listed with them (each carries its `access`).
   */
  readonly guests: Readonly<Record<string, SessionSummary>>
  readonly drafts: Readonly<Record<string, Draft>>
  /** The person's terminals, by id, as the gateway last listed them (`model/terminal.ts`). */
  readonly terminals: Readonly<Record<string, TerminalEntry>>
  readonly catalogs: Readonly<Record<string, ModelCatalog>>
  readonly runtimes: Readonly<Record<string, HeldRuntimes<AgentRuntimeStatus>>>
  readonly describedRevision: number
  /**
   * The conversations as the source last gave them, by session: every one a
   * pane shows, and a few others (`model/retention.ts`).
   */
  readonly transcripts: Readonly<Record<string, Transcript>>
  /**
   * The session something is using while no pane need show it — a voice
   * call talking to it — or null. Its conversation is read and kept as a
   * shown one is, so what uses it sees every change.
   */
  readonly heldSession: string | null
  /**
   * The newest conversation revision held, by listed session — kept when its
   * content is let go (`model/retention.ts`), so a read answered after that
   * with an older conversation cannot bring the old one back. Let go with the
   * session.
   */
  readonly conversationRevisions: Readonly<Record<string, number>>
  /**
   * Messages the person sent that the source's conversation does not hold yet,
   * by session: sending, sent, or refused. Shown after the conversation until
   * it includes them; kept apart so no replacement from the source can lose one.
   */
  readonly outbox: Readonly<Record<string, readonly TurnMessage[]>>
  /** Why a conversation a pane shows could not be read, by session. */
  readonly transcriptFailures: Readonly<Record<string, WorkspaceFailureReason>>
  readonly recentlyShown: readonly string[]
  /**
   * Sessions the source removed, newest last, with the summary revision it
   * removed them at, so an older summary — an index read before the
   * removal, say — cannot bring one back. Bounded (`model/retention.ts`).
   */
  readonly removed: readonly Removal[]
  /** Published files pinned to the sidebar, oldest first (`model/output-pins.ts`). */
  readonly outputPins: readonly OutputPin[]
  /** Whether published files can be deleted from this window: composition gave it a way. */
  readonly outputsDeletable: boolean
  /**
   * The person's answers to a session's approvals, by session, one for each
   * approval answered: on its way, or refused with a reason. Each concerns
   * only the approval it names; once the source's conversation no longer
   * asks that approval, it goes, and the others stay.
   */
  readonly answers: Readonly<Record<string, readonly Answer[]>>
  /** The model the person chose for a session's next message, by session. */
  readonly modelChoices: Readonly<Record<string, ModelChoice>>
  readonly chatProfiles: Readonly<Record<string, ChatProfilesRead>>
  readonly chatProfileReads: Readonly<Record<string, string>>
  readonly profilePicks: Readonly<Record<string, ChatProfilePick>>
  readonly chosenModels: Readonly<Record<string, ModelRef>>
  /**
   * The model the person picked in an established session's composer, by
   * session: only a choice until the next message is sent, which asks the
   * source for it first (`model-commands.ts`), or asks nothing when the
   * session settled on it. Only that send settles it, so a summary passing
   * through the same model, from this window or another client, does not.
   */
  readonly stagedModels: Readonly<Record<string, ModelRef>>
  readonly confirmedAsk: Readonly<Record<string, true>>
  /**
   * The access the person chose for a session, by session or new session,
   * until the source's conversation says it (`model/access.ts`). The
   * source's own word is the transcript's `access`.
   */
  readonly accessChoices: Readonly<Record<string, AccessChoice>>
  /**
   * The least access a new session starts at when nobody chose one: the
   * window's own, set from outside (`startingAccessSet`) — Auto approval
   * while the composer is simplified, which shows no shield. A channel that
   * starts above it keeps its own (`usecases/access.ts`).
   */
  readonly startingAccess: AccessMode
  /**
   * What the person has typed in a session's composer and not sent, by
   * session or new session: the window's own, kept here so it survives a
   * change of layout or a pane showing another session, and so an agent can
   * write it (`setComposerText`). Only Send with the selected revision
   * consumes it; messages composed elsewhere leave it alone. The window
   * allocates revisions across sessions, including when a session id comes back.
   */
  readonly composerText: Readonly<Record<string, ComposerDraft>>
  readonly composerRevision: number
  /**
   * The images put on a session's next message and not sent, by session or
   * new session, in the order they were added (`model/draft-images.ts`). Kept
   * and let go as `composerText` is; the person's send takes them onto the
   * message.
   */
  readonly composerImages: Readonly<Record<string, readonly DraftImage[]>>
  readonly composerQuotes: Readonly<Record<string, readonly QuotedSelection[]>>
  /** Where conversations sit; none until the index arrives. */
  readonly panes: PaneLayout | null
  /**
   * Each chat's right panel: the widgets open in it as tabs, and the one in
   * front (`model/chat-panel.ts`). The panel beside the panes shows the
   * focused chat's; a chat let go takes its panel with it.
   */
  readonly panels: Readonly<Record<string, ChatPanel>>
  /**
   * The MCP App widgets opened into a panel while the window runs, by
   * `widgetKey`: each lives there, so its card in a message stays the row that
   * leads back, even after its tab is closed. Without it a closed tab's card
   * would run the app again, and an app that asks for the panel as it starts
   * would open its tab again at once.
   */
  readonly panelled: readonly string[]
  readonly turnAsked: TurnAsked | null
  /**
   * How many times something asked the window to show the right panel — a
   * widget opened into it. The window shows the panel when this changes;
   * whether it is open stays the window's own (`use-workspace-window.ts`).
   */
  readonly panelAsked: number
  /**
   * The last time something set the right panel open or closed on purpose,
   * as an agent's `arrange_window` does: the window sets it when `count`
   * changes. Unlike `panelAsked` it moves no caret. Whether the panel is
   * drawn stays the window's (`panelOpen`).
   */
  readonly panelSet: { readonly count: number; readonly open: boolean }
  readonly chatDetails: ChatDetails
  readonly view: SessionView
  /**
   * What fills the content region: the panes, the Agents overview over
   * them — the overview's open state — or a widget over them (the window
   * place, ADR 326). Going anywhere else, or changing the panes, is going
   * back to the panes (`usecases/navigation.ts`, `navigated`).
   */
  readonly content: ContentView
  /** What the Agents overview shows while open: its filter, the group shown alone, and the session chosen. */
  readonly overview: OverviewState
  readonly chrome: Chrome
  /**
   * The layout drawing the panes now, as the layout itself says when it is
   * on screen (`arrangementShown`); `null` while none is, as before the
   * first one mounts. What the window tells the person's agents it shows
   * (`usecases/window.ts`) is said only while one is.
   */
  readonly arrangement: WindowArrangement | null
  /**
   * Whether the right panel is drawn, as the layout last said
   * (`panelShown`). False until a layout has said.
   */
  readonly panelOpen: boolean
  readonly tree: Tree
  /**
   * Whether a session can be shared from this window: composition gave it a
   * sharing source. Read once, into the first state, as the overview's
   * filter is.
   */
  readonly shareable: boolean
  readonly chatsMove: boolean
  /** The share dialog, while it is open (`usecases/sharing.ts`). */
  readonly share: ShareDialog | null
  /**
   * Whether channels can be made from this window, and whether it has the
   * system's pickers for their paths: composition gave it a channel source,
   * and a path picker. Read once, into the first state, as `shareable` is.
   * `home` is the person's home folder once a picker has said it, so paths
   * under it are written from `~`.
   */
  readonly channelMaking: {
    readonly creatable: boolean
    readonly pickable: boolean
    /** The channel source takes where a new channel's issues come from. */
    readonly sources: boolean
    readonly home: string | null
  }
  /** The "New channel" flow, while it is open (`usecases/channel-creation.ts`). */
  readonly channelCreation: ChannelCreation | null
  /**
   * Each project's switch of where it runs, while one is under way or has
   * failed (`model/project-place.ts`); a project with none is settled.
   */
  readonly places: Readonly<Record<string, PlaceSwitch>>
  readonly foldersLink: boolean
  readonly chatPlaces: Readonly<Record<string, ChatPlace>>
  readonly chatMoves: Readonly<Record<string, PlaceSwitch>>
  readonly handover: HandoverDesk
  /**
   * The title being renamed where it stands, and what is typed so far
   * (`usecases/row-editing.ts`). The window's, not the row's: a row is drawn
   * afresh when its session moves group, and the edit outlives that.
   */
  readonly renaming: { readonly sessionId: string; readonly draft: string } | null
  /** The session whose deletion is being asked, while the question is open. */
  readonly deleteAsked: string | null
  /**
   * The one share or revoke on its way to the gateway, and the session it
   * changes. It belongs to the window, not to a dialog: closing the dialog
   * does not stop it, and no other change begins, from any dialog, until it
   * settles (D6, D7).
   */
  readonly shareChange: {
    readonly sessionId: string
    readonly change: ShareChange
  } | null
  /** Registered gateways keyed by `gatewayId`, updated live by `GatewayRegistryPort`. */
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
  /**
   * The id the next Create sends: kept while the draft stays as it was sent,
   * so asking again after no answer makes one channel; any change to the
   * draft lets it go, and the next Create takes a fresh one.
   */
  readonly requestId: string | null
  /** A Create on its way: the draft is held until it settles. */
  readonly creating: boolean
  /** Why the last Create made nothing, until the draft changes or Create is asked again. */
  readonly failure: ChannelFailure | null
  /** How many picked files and folders did not fit, from the last pick. */
  readonly leftOut: number
  /** Whether each resource is a file or a folder, as its picker said, by path. */
  readonly kinds: Readonly<Record<string, ResourceKind>>
  /**
   * Drops that landed on the files question and whose paths the host is
   * still looking at, by the name it gave each. Create waits for them: a
   * Create sent now would leave out files the person already dropped.
   */
  readonly landing: readonly string[]
  readonly owners: readonly OwnerOption[]
}

/**
 * The share dialog of one session (nessa_ui#128, #129), named by the
 * opening that made it: a read for any other opening is let go.
 */
export interface ShareDialog {
  readonly sessionId: string
  readonly opening: string
  /** The grants the gateway last listed; `null` until a read of them answers. */
  readonly grants: readonly ShareGrant[] | null
  /** What the form offers, as last read; `null` until a read of it answers. */
  readonly choices: SharingChoices | null
  /**
   * The read on its way, by name; only the newest is applied. While one is
   * on its way the form, Share and Revoke are held (D10).
   */
  readonly reading: string | null
  /** Which part of the newest read failed, and why, until another answers. */
  readonly readFailure: ShareReadFailure | null
  /** How the last change to this session settled, until the next begins. */
  readonly settled: ShareSettled | null
  /**
   * The Revoke the person is being asked to confirm: the device, and the
   * revision its grant was listed at when they were asked, which is what the
   * revoke names. Any change beginning ends it, and so does a read listing
   * that device at another revision, or not at all (D11).
   */
  readonly confirming: ShareConfirming | null
  /** The grant the person is making or changing. */
  readonly draft: ShareDraft
}

/**
 * A part of a read that failed: the grants, or what the form offers. The
 * grants' failure is said when both failed.
 */
export interface ShareReadFailure {
  readonly part: "grants" | "choices"
  readonly reason: SharingFailure
}

/** A Revoke being confirmed: the device, and its grant's revision when asked. */
export interface ShareConfirming {
  readonly credentialId: string
  readonly policyRevision: number
}

/** A change, and how it settled. */
export interface ShareSettled {
  readonly change: ShareChange
  readonly outcome: "done" | SharingFailure
  /**
   * Whether a read of the grants has answered since it settled. Until one
   * has, the grants listed predate the change, so a draft built on its
   * answer is not compared with them (D10).
   */
  readonly listed: boolean
}

/** A change to who a session is shared with: a grant to make, or one to take away. */
export type ShareChange =
  | { readonly kind: "share"; readonly request: ShareRequest }
  | {
      readonly kind: "revoke"
      readonly credentialId: string
      /** The revision of the grant as listed when Revoke was chosen. */
      readonly expectedPolicyRevision: number
    }

/**
 * The content region's view: the chat panes; every agent at a glance, over
 * the session list and the panes; or one widget over the panes alone, the
 * session list in reach beside it. The panes stay as they were beneath
 * either, so a widget can be in a pane and over the panes at once.
 */
export type ContentView = "panes" | "agents" | { readonly widget: WidgetRef }

/** What fills the content region, by kind: the panes, the overview, or a widget in the window. */
export type ContentKind = "panes" | "agents" | "widget"

/** The content view's kind: the one reading of its shape, with `windowWidget`. */
export function contentKind(content: ContentView): ContentKind {
  return typeof content === "object" ? "widget" : content
}

/** The widget the window shows over the panes, if the content view is one. */
export function windowWidget(content: ContentView): WidgetRef | null {
  return typeof content === "object" ? content.widget : null
}

/** Whether two content views are the same place: a widget compared by value (`sameWidget`). */
export function sameContent(a: ContentView, b: ContentView): boolean {
  if (typeof a === "string" || typeof b === "string") return a === b
  return sameWidget(a.widget, b.widget)
}

/** The Agents overview's own state: kept while it is closed, for when it opens again. */
export interface OverviewState {
  /** The session the peek shows, chosen in the list; kept even when a filter hides it. */
  readonly selected: string | null
  /** What it lists (`model/overview/filter.ts`), remembered between launches. */
  readonly filter: AgentsFilter
  /**
   * The one group it shows alone, chosen by its count in the header; `null`
   * shows every group. Kept while the window lives, as the chosen session
   * is, and never between launches: a window opens on every group, so a
   * request waiting on the person is never hidden behind yesterday's choice.
   */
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
  startingAccess: defaultAccess,
  composerText: {},
  composerRevision: 0,
  composerImages: {},
  composerQuotes: {},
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

/**
 * Reads a record keyed by an id from outside this module — a session id from
 * the source, a drop, an agent — for what it holds and nothing it inherits.
 */
export function entry<T>(
  record: Readonly<Record<string, T>>,
  key: string,
): T | undefined {
  return Object.hasOwn(record, key) ? record[key] : undefined
}

export function sessionOf(
  state: WorkspaceState,
  sessionId: string,
): SessionSummary | undefined {
  return entry(state.sessions, sessionId) ?? entry(state.guests, sessionId)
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

/**
 * The model a new session in `channelId` starts on when nobody picked one:
 * the channel's own default, which for a gateway's default channel is the
 * gateway's default agent. The window's own default only for a channel whose
 * source says nothing of the agents it runs; none for a channel a gateway
 * describes without a default the catalogue lists, or whose default's agent
 * its gateway does not run (`channelRuns`).
 */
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

/**
 * Whether a new session in `channelId` may run on `model`: any model where
 * the channel's source says nothing of the agents it runs, else only one of
 * an agent its gateway runs.
 */
export function channelRuns(
  state: WorkspaceState,
  channelId: string,
  model: ModelRef,
): boolean {
  const agents = channelOf(state, channelId)?.agents
  const agent = agentForProvider(model.provider)
  return !agents || agents.some((run) => run.agent === agent)
}

/**
 * The model a new channel on `gatewayId` starts on: its default channel's
 * (`channelStartsOn`). None while the window holds none of that gateway's
 * channels, as for a gateway whose index has not been read, or holds its
 * described channels but not its default one.
 */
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

/** The model a draft starts on: the one picked for it, else its channel's as it is now. */
export function draftModel(state: WorkspaceState, draft: Draft): ModelRef | undefined {
  return draft.model ?? channelStartsOn(state, draft.channelId)
}

/** Every session the source listed, drafts never among them. */
export function listedSessions(state: WorkspaceState): SessionSummary[] {
  return Object.values(state.sessions)
}

export function withSession(
  state: WorkspaceState,
  given: SessionSummary,
): WorkspaceState {
  const session = askedStatus(given, placeOfChat(state.chatPlaces, given.id))
  const list = session.access === undefined ? "sessions" : "guests"
  if (entry(state[list], session.id) === session) return state
  return { ...state, [list]: { ...state[list], [session.id]: session } }
}

/** What a pane shows, read through the one codec (`model/pane-item.ts`). */
export function itemIn(pane: Pane): PaneItem | null {
  return paneItemOf(pane.item)
}

/** The session a pane shows, draft or not; none when it shows a widget. */
export function sessionIn(pane: Pane): string | undefined {
  const item = itemIn(pane)
  return item?.kind === "session" ? item.sessionId : undefined
}

/** The pane showing `item`, if one does. */
export function paneShowingItem(panes: PaneLayout, item: PaneItem): Pane | undefined {
  return paneShowing(panes, paneItemKey(item))
}

/** The pane showing a session, draft or not, if one does. */
export function paneShowingSession(
  panes: PaneLayout,
  sessionId: string,
): Pane | undefined {
  return paneShowingItem(panes, sessionItem(sessionId))
}

/** The sessions the panes show, in reading order, drafts among them. */
export function paneIds(panes: PaneLayout | null): string[] {
  return panes ? panesOf(panes).flatMap((pane) => sessionIn(pane) ?? []) : []
}

/**
 * Whether the open overview shows a session: the one chosen in it, or one
 * its filter lists waiting on the person (`listsWaiting`) while its waiting
 * are shown — every group, or Needs you alone (`inGroup`). The one rule for
 * what the overview puts on screen — what it answers (`onScreen`), and what
 * the window reads and keeps for it (`shownIds`).
 */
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

/**
 * On screen: in a pane, or in the open overview. Only an approval on screen
 * is answered (`approve`, `deny`), so an agent answers what it has opened.
 */
export function onScreen(state: WorkspaceState, sessionId: string): boolean {
  return (
    (state.panes !== null && paneShowingSession(state.panes, sessionId) !== undefined) ||
    overviewShows(state, sessionId)
  )
}

/**
 * The sessions the open overview shows whose conversations the window
 * reads and keeps: the one chosen, then the waiting ones, most recently
 * active first, at most `retention.overviewConversations`. Past the bound, a
 * waiting session's conversation is read once its row is chosen.
 */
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

/**
 * The sessions whose conversations the window keeps whatever their age:
 * those on screen — the panes' (drafts among them) and the overview's, each
 * bounded — and the one held (`heldSession`).
 */
export function shownIds(state: WorkspaceState): Set<string> {
  const held = state.heldSession === null ? [] : [state.heldSession]
  const viewed = state.chatDetails.view ? [state.chatDetails.view.sessionId] : []
  return new Set([
    ...paneIds(state.panes),
    ...overviewShownIds(state),
    ...held,
    ...viewed,
  ])
}

/**
 * Keeps a failed read only while its session is on screen: shown again, a
 * session is read afresh. The same state when nothing is let go.
 */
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

/**
 * Holds the source's conversation for a session, retiring from the outbox
 * every message it now includes, and any answer to an approval it no longer
 * asks. Past what is kept of sessions no pane shows, the least recently
 * active of those is let go (`model/retention.ts`).
 */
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
    // Held now, so a read that failed before no longer matters.
    transcriptFailures: without(state.transcriptFailures, id),
    outbox:
      waiting === sent
        ? state.outbox
        : waiting.length > 0
          ? { ...state.outbox, [id]: waiting }
          : without(state.outbox, id),
    // An answer to an approval the conversation no longer asks has settled.
    answers: settledAnswers(state.answers, id, answer, transcript),
    // A choice of access the conversation now says has settled.
    accessChoices:
      access === choice
        ? state.accessChoices
        : access
          ? { ...state.accessChoices, [id]: access }
          : without(state.accessChoices, id),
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

/** A record without `key`; the same record when it has no such key. */
export function without<T>(
  record: Readonly<Record<string, T>>,
  key: string,
): Readonly<Record<string, T>> {
  if (!Object.hasOwn(record, key)) return record
  const rest = { ...record }
  delete rest[key]
  return rest
}

/**
 * Applies a change of panes, letting go of any draft no pane shows any more,
 * with its access and its panel — unless something is typed in it, which
 * nothing else would bring back: that one is kept for New Session to show
 * again (`keptDraftIn`). Closing a draft's pane lets it go on purpose
 * (`letGoOfDrafts`). The one place panes change, so no blank draft outlives
 * its pane.
 */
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
  ])
  const drafts = keepShownDrafts(state.drafts, kept)
  const dropped =
    drafts === state.drafts
      ? []
      : Object.keys(state.drafts).filter((id) => !Object.hasOwn(drafts, id))
  // A failed read belongs to what showed it: shown again, a session is read afresh.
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

/** `ids`' drafts let go, with their typing, their access and their panels. */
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
    accessChoices: gone.reduce(without, state.accessChoices),
    ...withoutPanels(state, gone),
  }
}

/**
 * The draft with something typed in it that no pane shows, in `channelId`:
 * the latest started, if any. What New Session shows again rather than a blank one.
 */
export function keptDraftIn(
  state: WorkspaceState,
  channelId: string,
): string | undefined {
  const shown = new Set(state.panes ? paneIds(state.panes) : [])
  return Object.values(state.drafts)
    .filter(
      (draft) =>
        draft.channelId === channelId &&
        !shown.has(draft.id) &&
        (Object.hasOwn(state.composerText, draft.id) ||
          Object.hasOwn(state.composerImages, draft.id) ||
          Object.hasOwn(state.composerQuotes, draft.id)),
    )
    .at(-1)?.id
}

/** Adds `id` to a list of ids, or takes it out; the same list when nothing changes. */
export function toggled(
  ids: readonly string[],
  id: string,
  include: boolean,
): readonly string[] {
  const has = ids.includes(id)
  if (has === include) return ids
  return include ? [...ids, id] : ids.filter((other) => other !== id)
}

/** The channel of the chat or terminal in the focused pane, draft or not; none when it shows a widget. */
export function focusedChannel(state: WorkspaceState): string | undefined {
  if (!state.panes) return undefined
  // A terminal belongs to a channel as a chat does: what starts from its pane
  // starts there.
  const item = itemIn(focusedPane(state.panes))
  if (item?.kind === "terminal") return state.terminals[item.terminalId]?.channelId
  const sessionId = sessionIn(focusedPane(state.panes))
  if (sessionId === undefined) return undefined
  return sessionOf(state, sessionId)?.channelId ?? draftOf(state, sessionId)?.channelId
}

/** Drafts choose locally; established source sessions stage a pick their next send applies. */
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

/**
 * The model a session's next message is sent with. Draft choices do not
 * override the source-owned model of an established session; only a pick
 * staged in its composer does, and sending asks the source for it first.
 */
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

/**
 * Everything the window holds of a session, forgotten: its summary, its
 * conversation, a failed read, what waits beside it. Panes are the caller's.
 */
export function forgetSession(state: WorkspaceState, sessionId: string): WorkspaceState {
  return {
    ...state,
    ...withoutPanels(state, [sessionId]),
    sessions: without(state.sessions, sessionId),
    guests: without(state.guests, sessionId),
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
    modelChoices: without(state.modelChoices, sessionId),
    chatProfiles: without(state.chatProfiles, sessionId),
    chatProfileReads: without(state.chatProfileReads, sessionId),
    profilePicks: without(state.profilePicks, sessionId),
    composerText: without(state.composerText, sessionId),
    composerImages: without(state.composerImages, sessionId),
    composerQuotes: without(state.composerQuotes, sessionId),
    overview:
      state.overview.selected === sessionId
        ? { ...state.overview, selected: null }
        : state.overview,
    // An edit or a question about a session gone ends with it, and does not
    // come back if the session does.
    renaming: state.renaming?.sessionId === sessionId ? null : state.renaming,
    deleteAsked: state.deleteAsked === sessionId ? null : state.deleteAsked,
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
  state: Pick<WorkspaceState, "sessions" | "transcripts" | "chatPlaces" | "gateways">,
  writtenIn: string,
  id: string,
): SessionSummary | undefined {
  const at = (gatewayId: string) =>
    entry(state.sessions, chatNamed(state, qualifyEntityId(gatewayId, id)))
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
  const { view } = state.chatDetails
  return {
    ...state,
    chatDetails:
      view?.sessionId === from
        ? { ...state.chatDetails, view: { ...view, sessionId: to } }
        : state.chatDetails,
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
    modelChoices: moved(state.modelChoices),
    chatProfiles: moved(state.chatProfiles),
    chatProfileReads: moved(state.chatProfileReads),
    profilePicks: moved(state.profilePicks),
    composerText: moved(state.composerText),
    composerImages: moved(state.composerImages),
    composerQuotes: moved(state.composerQuotes),
    overview:
      state.overview.selected === from
        ? { ...state.overview, selected: to }
        : state.overview,
  }
}

/**
 * A session's answers without those to approvals its conversation no longer
 * asks; the same record when none settled.
 */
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

/** The person's answer to one approval of a session, if they gave one. */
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

/** Whether an answer to this approval is on its way: given, and not refused. */
export function answering(answer: Answer | undefined, approvalId: string): boolean {
  return answer?.approvalId === approvalId && answer.failure === undefined
}
