/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
import type { ArtifactId, FollowId, FollowPlace, ReferenceKind } from "../shared/types.js"
/** Why nothing is opened. not_found: no such chat, or not one the app may read. */
export const ReferenceErrorCode = { NotFound: "not_found" } as const
export type ReferenceErrorCode =
  (typeof ReferenceErrorCode)[keyof typeof ReferenceErrorCode]
/** A thing the app asks the person's window to show. From an installed app's own connection only, admitted by the app_call.right policy while the person leaves window.change on; a person's connection is refused not_allowed. A chat the app may not read and one that does not exist are both path_not_found. */
export interface WindowShowParams {
  /** What kind of thing it names. */
  kind: ReferenceKind
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** The thing the app may have opened. The window that asked opens it; the gateway opens nothing. */
export interface WindowShowResult {
  /** What kind of thing it names. */
  kind: ReferenceKind
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
}
/** Turn this gateway's usage-limit continuation preference on or off. The preference is shared by every session on this gateway. Turning it on schedules a continuation for each currently blocked eligible turn. Turning it off cancels open schedules. */
export interface GatewaySetAutoContinueParams {
  /** Stable action identifier retained for retries of one logical command. */
  requestId: string
  /** True schedules continuations when a usage limit names a future reset. False cancels open schedules. The default, before any command, is false. */
  enabled: boolean
}
/** The preference now in effect for this gateway. */
export interface GatewaySetAutoContinueResult {
  /** Original action identifier. */
  requestId: string
  /** Whether continuations will be scheduled. */
  enabled: boolean
}
/** Stop one follow of this connection. One that is not open is stopped already. */
export interface FollowsStopParams {
  followId: FollowId
}
/** One change of what a follow tells. */
export interface FollowsChanged {
  followId: FollowId
  place?: FollowPlace
  /** What was held no longer counts; this begins it anew. */
  whole?: true
  /** There was more to tell when this was read. Without it, the follower has everything. */
  more?: true
  /** What changed, in the shape the follow method names. Absent when only the place is told. */
  change?: unknown
}
/** Why a follow ended, spelled as a refused call spells it. */
export interface FollowRefusal {
  code: string
  details?: unknown
}
/** The last thing a follow says. */
export interface FollowsEnded {
  followId: FollowId
  /** Whether to follow again after the last place taken. False: the caller may not go on. */
  again: boolean
  refusal?: FollowRefusal
}
/** Result of gateway.getActivity: what runs on this gateway now, whoever started it. Every other list is scoped to the caller's own sessions and terminals; this one counts all of them, so a cloud box is never put to sleep under work another credential started. */
export interface GatewayGetActivityResult {
  /** True while any count below is above zero. */
  busy: boolean
  /** Sessions opening, or open with a turn running, queued, or waiting on a review. */
  runningSessions: number
  /** Background commands an agent started that have not ended. */
  backgroundCommands: number
  /** MCP App tool calls under way, whatever their agent is doing. */
  appCalls: number
  /** Terminals open, or still starting, whose program has not ended. */
  openTerminals: number
}
/** Result of gateway.drain: whether this gateway stopped admitting work because nothing ran. A Cloud Box is stopped only after a drained answer, and reopened (gateway.reopen) when the stop does not happen. Drained, it refuses or holds every new command and terminal until gateway.reopen or until it stops. */
export interface GatewayDrainResult {
  /** True when nothing ran and admission is now closed; false when something ran, and nothing changed. */
  drained: boolean
  activity: GatewayGetActivityResult
}
/** Result of gateway.getHealth: whether this gateway is ready to work, and since when. */
export interface ServerHealthResult {
  /** Whether the health probe succeeded. */
  ok: boolean
  /** Current runtime availability reported by the gateway. */
  runtimeStatus: GatewayRuntimeStatus
  /** Time since server startup in milliseconds. */
  uptimeMs: number
  /** Read-only namespace webhook status when configured. No recipient, credential or session identifiers are disclosed. */
  webhook?: WebhookStatus
}
/** Server-reported runtime availability states. */
export const GatewayRuntimeStatus = {
  Ready: "ready",
  Starting: "starting",
  Unavailable: "unavailable",
  Error: "error",
} as const
export type GatewayRuntimeStatus =
  (typeof GatewayRuntimeStatus)[keyof typeof GatewayRuntimeStatus]
/** What a gateway's one configured webhook is doing. */
export interface WebhookStatus {
  pendingOutcome: WebhookPendingOutcome
  nativeMutations: WebhookNativeMutations
  /** Most recent non-attempt refusal in this process; it can remain after progress and is not current authority or a delivery outcome. */
  lastRefusal?: WebhookRefusal
}
/** Retained local settlement work; response does not itself confirm durable publication. */
export const WebhookPendingOutcome = {
  None: "none",
  Unposted: "unposted",
  Response: "response",
} as const
export type WebhookPendingOutcome =
  (typeof WebhookPendingOutcome)[keyof typeof WebhookPendingOutcome]
/** Native webhook mutation admission. A retained attempt excludes native mutations through consumed settlement acknowledgement; canonical revoke and unshare are independent. */
export const WebhookNativeMutations = {
  Available: "available",
  TemporarilyUnavailable: "temporarily-unavailable",
  Stopped: "stopped",
} as const
export type WebhookNativeMutations =
  (typeof WebhookNativeMutations)[keyof typeof WebhookNativeMutations]
/** A refusal before a transport attempt; it neither consumes an attempt nor means revocation. */
export const WebhookRefusal = {
  PreparationBusy: "preparation-busy",
  PreparationUnavailable: "preparation-unavailable",
  PreparationTimedOut: "preparation-timed-out",
  DestinationRefused: "destination-refused",
  AdmissionUnavailable: "admission-unavailable",
  SourceUnavailable: "source-unavailable",
} as const
export type WebhookRefusal = (typeof WebhookRefusal)[keyof typeof WebhookRefusal]
/** Result of previews.open: the ticket a preview connection opens with. It is taken once and soon ends. */
export interface PreviewOpenResult {
  /** The ticket, sent in the address of the preview connection. */
  ticket: string
}
/** Result of gateway.getReach: the addresses this gateway can be reached at beyond the local network, for a paired device to keep. */
export interface GatewayGetReachResult {
  /** The web tunnel's public address, https://host[:port], when a tunnel is ready; null otherwise. Open wss://<host>/native and speak the native connection inside its binary messages. */
  tunnel: string | null
  /** The relay this gateway serves through in this run: a relay's `host:port`, the host a name or an address (an IPv6 one in brackets), at most 255 UTF-8 bytes (`x-utf8MaxBytes`; `maxLength` counts code points and is only a coarse bound). A paired device keeps it and asks it for the gateway by key when the local network does not answer. It carries no trust: the gateway must still present its pinned key through it. Absent: this run serves through no relay, so the device asks none. */
  relay?: string
}
/** How the window lays out its workspace, as chosen in Settings: three columns (sidebar, session list, panes), or sessions listed in the sidebar beside the panes. */
export const WorkspaceArrangement = { Columns: "columns", Sidebar: "sidebar" } as const
export type WorkspaceArrangement =
  (typeof WorkspaceArrangement)[keyof typeof WorkspaceArrangement]
/** What fills the window's content region: the panes, the Agents overview drawn over them, or a widget drawn over them. */
export const WorkspaceShowing = {
  Panes: "panes",
  Agents: "agents",
  Widget: "widget",
} as const
export type WorkspaceShowing = (typeof WorkspaceShowing)[keyof typeof WorkspaceShowing]
/** A widget the panel, a pane, or the window shows, by the plugin that draws it and its id within that plugin. */
export interface WorkspaceWidget {
  /** The plugin that draws the widget. */
  plugin: string
  /** The widget's id within its plugin. */
  id: string
}
/** What a pane shows: a session, a draft (a new session the person has not started yet), a widget, an installed app's view, or one of the person's terminals (named by nothing: agents never read a terminal). Other kinds, such as an open file, are added here. */
export const WorkspacePaneKind = {
  Session: "session",
  Draft: "draft",
  Widget: "widget",
  Terminal: "terminal",
  Plugin: "plugin",
} as const
export type WorkspacePaneKind = (typeof WorkspacePaneKind)[keyof typeof WorkspacePaneKind]
/** An installed app's view in a pane, by the app and the view's name there. What the page draws is not here. */
export interface WorkspacePluginView {
  /** The app's identity. */
  pluginId: string
  /** The view's name within its app. */
  view: string
}
/** What one pane shows. A session names its sessionId, a widget its widget, an app its app, and a draft or a terminal nothing. */
export interface WorkspacePaneItem {
  /** What kind of thing the pane shows. */
  kind: WorkspacePaneKind
  /** Canonical lowercase hyphenated UUID of the session, when kind is session. */
  sessionId?: string
  /** The widget, when kind is widget. */
  widget?: WorkspaceWidget
  /** The app's view, when kind is plugin. */
  plugin?: WorkspacePluginView
}
/** One pane of a column, top to bottom. */
export interface WorkspacePane {
  /** The pane's share of its column's height, in whole percent. */
  heightPercent: number
  /** Whether this is the window's focused pane. At most one pane is. */
  focused: boolean
  /** What the pane shows. */
  item: WorkspacePaneItem
}
/** One column of panes, left to right. */
export interface WorkspaceColumn {
  /** The column's share of the panes' width, in whole percent. */
  widthPercent: number
  /** The column's panes, top to bottom. */
  panes: WorkspacePane[]
}
/** The focused chat's right panel. Other chats' panels are not here; focusing that chat is what publishes them. open is whether this panel is drawn. tabs are that chat's, in the order they were opened, and front is the one in front: present exactly when tabs is not empty, and one of them. */
export interface WorkspacePanel {
  /** Whether the panel is drawn beside the panes. Closed, its tabs are not on screen; they are still this chat's. */
  open: boolean
  /** The focused chat's panel tabs, in the order they were opened. Empty when that chat has none. At most 16, the domain's MAX_PANEL_TABS. */
  tabs: WorkspaceWidget[]
  /** The tab in front. Present exactly when tabs is not empty, and one of them. */
  front?: WorkspaceWidget
}
/** What one desktop window shows now: its arrangement, which side columns are drawn, what fills its content region, the focused chat's right panel, and its panes left to right, each column top to bottom. It names sessions by id only; their titles and agents are the gateway's to say. */
export interface WorkspaceWindow {
  /** The window's layout. */
  arrangement: WorkspaceArrangement
  /** Whether the sidebar is drawn: open by the person's choice and not folded for room. */
  sidebar: boolean
  /** Whether the session list column is drawn. The sidebar arrangement has none and always says false. */
  sessionList: boolean
  /** What fills the content region now. */
  showing: WorkspaceShowing
  /** The widget drawn over the panes, when showing is widget. */
  widget?: WorkspaceWidget
  /** The focused chat's right panel: whether it is drawn, its tabs, and the tab in front. */
  panel: WorkspacePanel
  /** The panes' columns, left to right. */
  columns: WorkspaceColumn[]
}
/** Tell the gateway what this connection's desktop window shows now (window.publish), so the person's agents can read it with the read_window tool. Each publication replaces this connection's previous one; one with a lower revision than the one held is not applied. A publication with no window withdraws it. The gateway keeps a window only while its connection is open: a closed connection withdraws it, and a window that connects again publishes again, under the same windowId, which replaces whatever an older connection of that window still holds. */
export interface WindowPublishParams {
  /** The window's own id, made once when it opens and kept across its connections, so a connection it left behind never reads as a second window. */
  windowId: string
  /** The window's publication number, increasing with each change and kept across its connections. */
  revision: number
  /** What the window shows. Absent withdraws the window: it shows no workspace now. */
  window?: WorkspaceWindow
}
/** The answer to window.publish: the revision the gateway holds for this connection now, and whether this publication was applied. */
export interface WindowPublishResult {
  /** The revision held now: this one when applied, a later one when this one arrived after it. */
  revision: number
  /** False when a later revision was already held, so this one changed nothing. */
  applied: boolean
}
/** A change to a window: open or close the sidebar, the session list or the focused chat's right panel; bring a panel tab to the front; show the panes or the Agents overview; open a session; focus or close the pane showing one. */
export const WorkspaceActionKind = {
  Sidebar: "sidebar",
  SessionList: "session_list",
  Panel: "panel",
  PanelTab: "panel_tab",
  Show: "show",
  OpenSession: "open_session",
  FocusPane: "focus_pane",
  ClosePane: "close_pane",
} as const
export type WorkspaceActionKind =
  (typeof WorkspaceActionKind)[keyof typeof WorkspaceActionKind]
/** The changes window.arrange makes: every WorkspaceActionKind but close_pane, which takes something off the screen and is window.closePane. */
export const WorkspaceArrangeKind = {
  Sidebar: "sidebar",
  SessionList: "session_list",
  Panel: "panel",
  PanelTab: "panel_tab",
  Show: "show",
  OpenSession: "open_session",
  FocusPane: "focus_pane",
} as const
export type WorkspaceArrangeKind =
  (typeof WorkspaceArrangeKind)[keyof typeof WorkspaceArrangeKind]
/** What fills the window's content region: the panes, or the Agents overview over them. */
export const WorkspaceView = { Panes: "panes", Agents: "agents" } as const
export type WorkspaceView = (typeof WorkspaceView)[keyof typeof WorkspaceView]
/** Where a session opens: beside the focused pane (to the right if the room allows, else below, else in its place), only to its right, only below it, or in its place. */
export const WorkspaceOpenPlace = {
  Beside: "beside",
  Right: "right",
  Below: "below",
  Here: "here",
} as const
export type WorkspaceOpenPlace =
  (typeof WorkspaceOpenPlace)[keyof typeof WorkspaceOpenPlace]
/** One change the gateway asks a window to make. Each kind names exactly the fields it takes: open for sidebar, session_list and panel; widget for panel_tab; view for show; sessionId (and place, for open_conversation) for open_conversation, focus_pane and close_pane. */
export interface WorkspaceAction {
  /** The change. */
  kind: WorkspaceActionKind
  /** Whether the side column or panel is to be open, for sidebar, session_list and panel. */
  open?: boolean
  /** What fills the content region, for show. */
  view?: WorkspaceView
  /** The focused chat's panel tab to bring to the front, for panel_tab. */
  widget?: WorkspaceWidget
  /** The session to open, focus or close the pane of, for open_conversation, focus_pane and close_pane. */
  sessionId?: string
  /** Where to open it, for open_conversation. Absent is beside. */
  place?: WorkspaceOpenPlace
}
/** The change window.arrange asks for, named as a WorkspaceAction is. */
export interface WorkspaceArrangeAction {
  /** The change. */
  kind: WorkspaceArrangeKind
  /** Whether the side column or panel is to be open, for sidebar, session_list and panel. */
  open?: boolean
  /** What fills the content region, for show. */
  view?: WorkspaceView
  /** The focused chat's panel tab to bring to the front, for panel_tab. */
  widget?: WorkspaceWidget
  /** The session to open, focus or close the pane of, for open_conversation, focus_pane and close_pane. */
  sessionId?: string
  /** Where to open it, for open_conversation. Absent is beside. */
  place?: WorkspaceOpenPlace
}
/** A change the gateway asks this connection's window to make, for one of the person's agents or their own CLI. The window carries it out by its own rules, publishes what it shows after, and answers with window.answer naming the commandId. */
export interface WindowAsk {
  /** The window it is for: the windowId this connection published. */
  windowId: string
  /** The gateway's id for this command, for the answer to name. */
  commandId: number
  /** The change. */
  action: WorkspaceAction
}
/** What the window did: made the change, found it made already, or could not make it. */
export const WorkspaceAnswerOutcome = {
  Applied: "applied",
  Unchanged: "unchanged",
  Refused: "refused",
} as const
export type WorkspaceAnswerOutcome =
  (typeof WorkspaceAnswerOutcome)[keyof typeof WorkspaceAnswerOutcome]
/** Why a window could not make a change: the session is not one it lists; no pane shows it; the focused chat's panel has no such tab; this arrangement has no session list; no chat is focused to have a panel; the panes have no room on the side asked; something the person opened over it (a side rail place over the panel) keeps it from being drawn. */
export const WorkspaceCommandRefusal = {
  SessionNotListed: "session_not_listed",
  NotOnScreen: "not_on_screen",
  TabNotFound: "tab_not_found",
  NoSessionList: "no_session_list",
  NoSessionFocused: "no_session_focused",
  NoRoom: "no_room",
  Covered: "covered",
} as const
export type WorkspaceCommandRefusal =
  (typeof WorkspaceCommandRefusal)[keyof typeof WorkspaceCommandRefusal]
/** A window's answer to a window.asked (window.answer). An applied or unchanged answer names the revision that shows it, published before or after the answer; a refused one names its code. */
export interface WindowAnswerParams {
  /** The window that was asked. */
  windowId: string
  /** The command answered. */
  commandId: number
  /** What the window did. */
  outcome: WorkspaceAnswerOutcome
  /** The publication that shows the change, for applied and unchanged. */
  revision?: number
  /** Why, for refused. */
  code?: WorkspaceCommandRefusal
}
/** The answer to window.answer: whether a caller was still waiting for it. */
export interface WindowAnswerResult {
  /** False when the command was not this connection's to answer, was answered already, or nobody waits for it now. */
  settled: boolean
}
/** Read the field, type in it, show a card, click something, or take a picture of the screen. */
export const ScreenActionKind = {
  Read: "read",
  Type: "type",
  Show: "show",
  Click: "click",
  Look: "look",
} as const
export type ScreenActionKind = (typeof ScreenActionKind)[keyof typeof ScreenActionKind]
/** Whether a click plainly belongs to what the person asked and changes nothing, may not be what they want, or changes something. Nessa Panel may take it for more than the agent did, never for less. */
export const ScreenClickKind = {
  Asked: "asked",
  Unsure: "unsure",
  Changes: "changes",
} as const
export type ScreenClickKind = (typeof ScreenClickKind)[keyof typeof ScreenClickKind]
/** Whether a click was made at once, when the countdown ended, or because the person said yes. */
export const ScreenClickBy = { Nessa: "nessa", Time: "time", Person: "person" } as const
export type ScreenClickBy = (typeof ScreenClickBy)[keyof typeof ScreenClickBy]
/** The thing a click was for, as Nessa Panel found it. */
export interface ScreenClicked {
  /** What is written on it. Text from another app. */
  name: string
  /** What Nessa Panel took the click to be. */
  kind: ScreenClickKind
  /** Who set it off. Absent when it was not clicked. */
  by?: ScreenClickBy
}
/** What an agent asks of the screen an ask was made from. */
export interface ScreenAction {
  /** Which. */
  kind: ScreenActionKind
  /** For type: the words. For show: the line on the card. */
  text?: string
  /** For type: the number of the reading the request was made from. */
  reading?: number
  /** For type: the exact text in the field that the words take the place of. Absent types at the caret, or over what is selected. */
  replace?: string
  /** For show: the spot the line is about. Absent points at nothing. For click: where the thing is. */
  at?: ScreenSpot
  /** For show: words the person can copy from the card. */
  copy?: string
  /** For show: what is drawn over the app. Not with drawing. */
  marks?: ScreenMark[]
  /** For show: a drawing on the card. Not with copy or marks. */
  drawing?: ScreenDrawing
  /** For show: a station sign on the card. Not with copy, marks, drawing or reply. */
  trips?: ScreenTrips
  /** For show: the person answers in their own words. Not with copy, marks or drawing. */
  reply?: ScreenReply
  /** For click: what is written on the thing. */
  name?: string
  /** For click: why this click serves what the person asked. */
  reason?: string
  /** For click: what the agent takes it to be. */
  clickKind?: ScreenClickKind
}
/** The color of a line's name on its sign. */
export const LineLetters = { White: "white", Black: "black" } as const
export type LineLetters = (typeof LineLetters)[keyof typeof LineLetters]
/** One line on a station sign. */
export interface TripRow {
  /** The line's name. */
  line: string
  /** The line's color, as its city publishes it. */
  color: string
  /** The color of its name, if it is known. */
  letters?: LineLetters
  /** Where it goes, or how it runs. */
  text: string
  /** When it leaves. */
  time?: string
  /** When it gets there, or its platform. */
  note?: string
}
/** A station sign on a card. */
export interface ScreenTrips {
  /** What the sign is about. */
  title: string
  /** Its lines, from the top. */
  rows: TripRow[]
  /** Where the times are from. */
  source: string
}
/** A place on the card to write an answer. It opens once the turn has finished, and the words are the person's next message. */
export interface ScreenReply {
  /** Whether the person has had a try, and may ask to be shown. */
  tried?: boolean
}
/** A spot in the picture of the screen, from its top left corner. */
export interface ScreenSpot {
  /** Thousandths of its width. */
  x: number
  /** Thousandths of its height. */
  y: number
}
/** What is drawn over the screen. */
export const ScreenMarkKind = {
  Circle: "circle",
  Box: "box",
  Underline: "underline",
  Arrow: "arrow",
  Bracket: "bracket",
} as const
export type ScreenMarkKind = (typeof ScreenMarkKind)[keyof typeof ScreenMarkKind]
/** One mark over the app the ask was about. */
export interface ScreenMark {
  /** Which. */
  kind: ScreenMarkKind
  /** One corner, or where an arrow starts. */
  from: ScreenSpot
  /** The other corner, or where an arrow points. */
  to: ScreenSpot
  /** A word or two beside it. */
  label?: string
}
/** What a part of a drawing is. */
export const DrawnKind = {
  Line: "line",
  Arrow: "arrow",
  Box: "box",
  Circle: "circle",
  Shape: "shape",
  Word: "word",
} as const
export type DrawnKind = (typeof DrawnKind)[keyof typeof DrawnKind]
/** The colors a drawing has. */
export const DrawnColor = {
  Ink: "ink",
  Gray: "gray",
  White: "white",
  Blue: "blue",
  Green: "green",
  Yellow: "yellow",
  Red: "red",
  Brown: "brown",
} as const
export type DrawnColor = (typeof DrawnColor)[keyof typeof DrawnColor]
/** A place in a drawing, from its top left corner. */
export interface DrawnSpot {
  /** Along its width. */
  x: number
  /** Down its height. */
  y: number
}
/** How far parts stand from where they were given. */
export interface DrawnMove {
  /** The parts that move together. */
  names: string[]
  /** To the right. */
  x: number
  /** Down. */
  y: number
}
/** A box with another height, measured from its bottom. */
export interface DrawnHeight {
  /** The box. */
  name: string
  /** How high it stands. */
  height: number
}
/** One part of a drawing. A line has 2 to 24 points, an arrow 2, a box and a circle their 2 corners, a shape 3 to 24, and a word the 1 where it starts. */
export interface DrawnPart {
  /** What steps call it. */
  name: string
  /** Which. */
  kind: DrawnKind
  /** Its color. */
  color: DrawnColor
  /** Where it is. */
  points: DrawnSpot[]
  /** For a word: what it says. */
  word?: string
  /** Whether a box, a circle or a shape is filled. Absent is not. */
  filled?: boolean
}
/** Where everything is in one step. A part it does not name is visible and where it was given. */
export interface DrawingStep {
  /** The line of this step. Absent in the first, whose line is the card's text, and with a guess in the second, whose line is right, low or high. */
  text?: string
  /** The parts that do not show. */
  hidden?: string[]
  /** The parts that stand elsewhere. */
  moved?: DrawnMove[]
  /** The boxes with another height. */
  heights?: DrawnHeight[]
}
/** Which way the line of a guess is dragged. */
export const GuessWay = { Height: "height", Across: "across" } as const
export type GuessWay = (typeof GuessWay)[keyof typeof GuessWay]
/** A line the person drags before they see the second step. */
export interface DrawnGuess {
  way: GuessWay
  /** Where the line belongs: a y for height, an x for across. */
  answer: number
  /** How far off still counts as right. */
  within: number
  /** Said to a right guess. */
  right: string
  /** Said when the line is below the answer, or left of it. */
  low: string
  /** Said when the line is above the answer, or right of it. */
  high: string
}
/** A drawing on a card, 1600 by 900, one step at a time. */
export interface ScreenDrawing {
  /** What it is made of, later ones on top. */
  parts: DrawnPart[]
  /** Its steps. */
  steps: DrawingStep[]
  /** A line the person places before the drawing shows its answer. Absent asks nothing. */
  guess?: DrawnGuess
}
/** A turn's agent asks for the field its message was asked from (window.screenAsked). It goes only to the connection that sent the message. The connection answers with window.answerScreen naming the commandId. */
export interface ScreenAsk {
  /** The gateway's id for this request, for the answer to name. */
  commandId: number
  /** The turn. */
  turnId: string
  /** What is asked. */
  action: ScreenAction
}
/** A turn that could use the screen is over, or can no longer use it (window.screenEnded): nothing more is read or typed for it. */
export interface ScreenEnded {
  /** The turn. */
  turnId: string
  /** The question the turn's agent asked the person, whose answer may use the same field. Absent when it asked none. */
  askId?: string
  /** The turn may go on, but can no longer use the screen, as when somebody else wrote into it. */
  isTaken?: boolean
}
/** Whether a field takes one line, several, or is a terminal, which takes no line break. */
export const ScreenLines = {
  One: "one",
  Several: "several",
  Terminal: "terminal",
} as const
export type ScreenLines = (typeof ScreenLines)[keyof typeof ScreenLines]
/** A picture of the screen, uploaded to the turn's session before it is named here. The gateway hands it to the agent and lets go of the upload. */
export interface ScreenPicture {
  /** SHA-256 of the image bytes: `sha256:` and 64 lowercase hexadecimal digits. */
  digest: string
  /** Image encoding. */
  mediaType: "image/jpeg"
  /** Image length in bytes. */
  size: number
}
/** A field as the connection read it. */
export interface ScreenField {
  /** The app's name. */
  app: string
  /** The reading's number. Only the latest can be typed from. */
  reading: number
  /** The text before the caret or the selection. */
  before: string
  /** The selected text. Empty for a caret. */
  selected: string
  /** The text after it. */
  after: string
  /** Whether the field holds more text than this. */
  isCut: boolean
  /** What the field takes. */
  lines: ScreenLines
}
/** Read it; typed the words, which the field shows; showed the card; clicked, which the app took; took the picture; did nothing; or cannot say whether it was done. */
export const ScreenOutcome = {
  Read: "read",
  Typed: "typed",
  Shown: "shown",
  Clicked: "clicked",
  Looked: "looked",
  Refused: "refused",
  Unsure: "unsure",
} as const
export type ScreenOutcome = (typeof ScreenOutcome)[keyof typeof ScreenOutcome]
/** Why nothing was read, typed or clicked: macOS does not let Nessa Panel use other apps; there is no field Nessa can read; another field or app has the keyboard; the text or the selection changed; the request names no reading, or an old one; keys are held; a password is asked for; the field takes no line break; the words hold characters nobody types; there are no words; they are there already; the text to replace is not there, or is there more than once; the app did not select it; the app may still take earlier words; the app does not answer; the text is too long to read; macOS does not let Nessa Panel use the clipboard; what the person copied could not be kept; too many requests wait; the turn is over; there is nothing to click at the spot; something else is written on it; another app is in front, or it is Nessa; it changed before the click, or before the marks were drawn on it; this ask has had its click, or was stopped; the person stopped it; they did not answer; or the card did not show; a spot on the screen was named before a picture was taken in this turn; or no picture could be taken. */
export const ScreenRefusal = {
  NotAllowed: "not_allowed",
  NoField: "no_field",
  OtherField: "other_field",
  Changed: "changed",
  ReadFirst: "read_first",
  KeysHeld: "keys_held",
  Private: "private",
  LineBreak: "line_break",
  ControlCharacters: "control_characters",
  Empty: "empty",
  AlreadyThere: "already_there",
  NotFound: "not_found",
  FoundTwice: "found_twice",
  NotSelected: "not_selected",
  AppStuck: "app_stuck",
  AppSilent: "app_silent",
  TooLong: "too_long",
  ClipboardNotAllowed: "clipboard_not_allowed",
  ClipboardNotKept: "clipboard_not_kept",
  Busy: "busy",
  Over: "over",
  NothingThere: "nothing_there",
  OtherName: "other_name",
  OtherApp: "other_app",
  Moved: "moved",
  NoMoreClicks: "no_more_clicks",
  Stopped: "stopped",
  NotAnswered: "not_answered",
  NotShown: "not_shown",
  LookFirst: "look_first",
  NotPictured: "not_pictured",
} as const
export type ScreenRefusal = (typeof ScreenRefusal)[keyof typeof ScreenRefusal]
/** The answer to window.screenAsked (window.answerScreen). Read and typed carry the field as it is now, looked carries the picture, refused carries its code, and unsure carries none of them. Any answer to a click carries what was found, if anything was. */
export interface WindowAnswerScreenParams {
  /** Stable action identifier; a request is settled by its first answer only. */
  requestId: string
  /** The request answered. */
  commandId: number
  /** What happened. */
  outcome: ScreenOutcome
  /** The field, for read and typed. */
  field?: ScreenField
  /** Why, for refused. */
  code?: ScreenRefusal
  /** What was found, for a click. */
  click?: ScreenClicked
  /** The picture taken, for looked. */
  picture?: ScreenPicture
}
/** The answer to window.answerScreen: whether the agent got what was answered. It is false when nobody waited any more, and for a picture that could not be handed on. */
export interface WindowAnswerScreenResult {
  /** False when the request was not this connection's to answer, was answered already, or nobody waits for it now. */
  settled: boolean
}
/** One desktop window the person has open, as it last published itself. */
export interface WorkspaceOpenWindow {
  /** The window's own id, which window.arrange and window.closePane take. */
  windowId: string
  /** The publication that shows it. */
  revision: number
  /** What it shows. */
  window: WorkspaceWindow
}
/** The answer to window.get: every desktop window the person has open, the most recently published first. A pane names its session by id only; reading that session is asked for separately. */
export interface WorkspaceReadResult {
  /** The windows. Empty when none is open. */
  windows: WorkspaceOpenWindow[]
  /** False when older windows were left out because they would not fit one message. */
  complete: boolean
}
/** Change what one of the person's desktop windows shows (window.arrange), as a click there would: nothing is taken off the screen, and each change is undone the same way. The window carries it out by its own rules and the answer comes once it has published what it shows after. Audited, as each window change is. */
export interface WindowArrangeParams {
  /** The window, as read_window names it. Absent is the most recently published one. */
  windowId?: string
  /** The change. */
  action: WorkspaceArrangeAction
}
/** Close the pane showing a session in one of the person's desktop windows (window.closePane), as ⌘W does. The session is kept. Audited, as each window change is. */
export interface WindowClosePaneParams {
  /** The window, as read_window names it. Absent is the most recently published one. */
  windowId?: string
  /** The session whose pane closes. */
  sessionId: string
}
/** The answer to window.arrange and window.closePane: the window changed and the publication that shows it. */
export interface WorkspaceControlResult {
  /** The window that made the change. */
  windowId: string
  /** The publication that shows it, held by the gateway when this answer is sent. */
  revision: number
  /** False when it was so already. */
  changed: boolean
}
/** The gateway's id for one terminal. */
export type TerminalId = string
/** The window's id for one view of a terminal (a pane, or a Run block's output). Unique within this connection. */
export type TerminalViewId = string
/** Start a terminal for the person (terminals.open). projectId: a shell in that project's folder and place (⌘J); sessionId with command: runs the command where that session's agent works (Run). Neither: a shell in no project. The gateway resolves the folder; a request never names one. */
export interface TerminalsOpenParams {
  /** Stable action identifier; a retry answers the terminal the first call started. */
  requestId: string
  /** The project the shell starts in; omitted is no project. */
  projectId?: string
  /** The session whose agent's folder a Run starts in. */
  sessionId?: string
  /** What Run runs, given to the person's login shell with -c. */
  command?: string
  /** Columns that fill the view. */
  cols: number
  /** Rows that fill the view. */
  rows: number
}
/** One of the person's terminals. */
export interface TerminalSummary {
  /** The terminal's id. */
  terminalId: TerminalId
  /** The shell's name, or the first line of what Run runs. */
  title: string
  /** shell: opened with ⌘J. run: started by Run in a reply. */
  kind: "shell" | "run"
  /** The project it belongs to; omitted is no project. */
  projectId?: string
  /** The session whose Run started it. */
  sessionId?: string
  /** The terminals.open request that started it, so the window can match a Run block to its terminal. */
  ofRequestId: string
  /** Where it started, on the machine it runs on. */
  folder: string
  /** The shell program. */
  shell: string
  /** The machine: here is the gateway's own, boat or agent37 for a cloud VM, or an SSH host name. */
  runsOn: string
  /** When it started, in milliseconds since the Unix epoch. */
  startedAtMs: number
  /** running until the program ends, then exited. */
  state: "running" | "exited"
  /** The exit code once exited; omitted when it was ended by a signal or is running. */
  exitStatus?: number
  /** When it ended, in milliseconds since the Unix epoch; only once exited. */
  endedAtMs?: number
  /** Most urgent active OSC 7501 program status record (or detected agent app) for this terminal. */
  programStatus?: TerminalProgramStatus
  /** While the terminal's program has asked to come back after a restart (OSC 7577): the command it would come back as, escaped for display. Shown, never run, by a surface. */
  resumeCommand?: string
  /** When a gateway restart opened this terminal again and started its kept program. */
  resumedAtMs?: number
}
/** Active program status for a terminal, from OSC 7501 (Program Status Protocol, rev 0.4). */
export interface TerminalProgramStatus {
  /** The program's reported state. */
  state: "idle" | "working" | "done" | "blocked" | "error"
  /** With blocked: what the program waits on the person for. */
  kind?: "permission" | "question" | "auth"
  /** Progress percentage (0 to 100) when working or blocked. */
  progress?: number
  /** Stable machine-readable program name (for example claude-code or codex). */
  app?: string
  /** Short human-readable label for the active status record. */
  title?: string
  /** Single-line human-readable status message. */
  msg?: string
  /** When this program status last changed, in milliseconds since the Unix epoch. */
  updatedAtMs: number
}
/** The terminal terminals.open started, or the one this requestId already started. */
export interface TerminalsOpenResult {
  /** The terminal that opened, or the one the same requestId opened before. */
  terminal: TerminalSummary
}
/** The person's terminals on this gateway, oldest first. After this answer the connection is sent terminals.listChanged whenever the list changes. */
export interface TerminalsListResult {
  /** The person's terminals, oldest first. */
  items: TerminalSummary[]
}
/** Follow which browser tabs an agent is acting in, told whole at once and each time the set changes. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface WindowFollowAgentTabsParams {
  followId: FollowId
}
/** Every browser tab an agent is acting in now (window.followAgentTabs). */
export interface AgentTabsFollowed {
  /** Every tab an agent is acting in, sorted. */
  tabs: string[]
}
/** The person's terminals, whole, after a change (terminals.listChanged). Sent to a connection that has called terminals.list. */
export interface TerminalListed {
  /** The whole list after the change, oldest first. */
  terminals: TerminalSummary[]
}
/** Show a terminal in a view (terminals.attach), or make the view the size owner (terminals.focus), or report its new fit (terminals.fit). Attach sends a checkpoint of the screen then live terminals.outputAdded. Focus resizes the terminal to the view's fit when it differs; fit resizes it only when this view owns the size. */
export interface TerminalViewParams {
  /** The terminal. */
  terminalId: TerminalId
  /** The view, chosen by the window, unique per connection. */
  viewId: TerminalViewId
  /** Columns that fill the view. */
  cols: number
  /** Rows that fill the view. */
  rows: number
}
/** Stop showing a terminal in a view (terminals.detach). The terminal keeps running; if this view owned the size, the size is kept. */
export interface TerminalsDetachParams {
  /** The terminal. */
  terminalId: TerminalId
  /** The view, chosen by the window, unique per connection. */
  viewId: TerminalViewId
}
/** Bytes the person typed or pasted, for the terminal's program (terminals.write). */
export interface TerminalsWriteParams {
  /** The terminal. */
  terminalId: TerminalId
  /** The bytes, base64. */
  data: string
}
/** Read retained rows for one view (terminals.getHistory); the rows arrive as a history terminals.outputAdded for that view. Reading moves no other view. */
export interface TerminalsGetHistoryParams {
  /** The terminal. */
  terminalId: TerminalId
  /** The view, chosen by the window, unique per connection. */
  viewId: TerminalViewId
  /** The first history row to read, counted from the oldest kept. */
  start: number
  /** How many rows to read. */
  count: number
}
/** Read a terminal's lines as text (terminals.getText), without showing it anywhere. Nothing about the terminal changes. */
export interface TerminalsGetTextParams {
  /** The terminal. */
  terminalId: TerminalId
  /** The first line to read, counted from the oldest kept. Omitted, the newest lines are read, ending at the last one with text. */
  start?: number
  /** How many lines to read. */
  count: number
}
/** A terminal's lines as text, without colours or trailing spaces. Fewer lines than asked for come back when they do not fit one message: read on from start plus the lines received. A terminal printing fast may drop its oldest lines while it is read. */
export interface TerminalsGetTextResult {
  /** The first line answered, counted from the oldest kept. */
  start: number
  /** The lines, oldest first, one per row of the terminal: a long line wraps into several. */
  lines: string[]
  /** How many lines the terminal keeps now, its screen included. */
  total: number
}
/** End a terminal and remove it from the list (terminals.close): its program is hung up, then killed after 5 s. */
export interface TerminalsCloseParams {
  /** The terminal. */
  terminalId: TerminalId
}
/** Give a terminal the person's own name (terminals.rename); every window's list shows it. Kept while the terminal runs. */
export interface TerminalsRenameParams {
  /** The terminal. */
  terminalId: TerminalId
  /** The new name: 1 to 80 characters, no control characters, not only spaces. */
  title: string
}
/** One rule for which terminal programs come back after a restart. Never rules win over Allow rules; a program no Allow rule matches does not come back. */
export interface TerminalResumeRule {
  /** * for every program, a name (claude, nvim) for a program by the last part of its path, or an absolute path for exactly that file. */
  program: string
  /** Only where the program works in this absolute folder or one inside it. */
  folder?: string
  /** Only when every one of these is an argument of the command, exactly. */
  args?: string[]
  /** allow: matching programs come back. never: they never do. */
  action: "allow" | "never"
}
/** Whether terminal programs come back after the gateway restarts (OSC 7577), and which. Off until the person turns it on. */
export interface TerminalsSetResumeSettingsParams {
  /** On: terminals opened from now on are given an OSC7577_TOKEN, and programs the rules allow come back after a restart. Off: no token, and every kept program is forgotten. */
  enabled: boolean
  /** The rules, at most 64. */
  rules: TerminalResumeRule[]
}
/** One terminal program kept to come back after a restart. */
export interface TerminalSavedProgram {
  /** The terminal it comes back in, by the same id. */
  terminalId: TerminalId
  /** The terminal's name. */
  title: string
  /** The command, escaped for display. */
  command: string
  /** Where it runs, when known. */
  folder?: string
  /** When the program last reported it. */
  savedAtMs: number
  /** Whether the next restart starts it, under the settings as they are now. */
  comesBack: boolean
  /** Whether its terminal is running now. */
  open: boolean
}
/** Why the gateway did not get a window to change, or cannot say it did: the change could not be written down; the session is gone or not the person's to read; no such window is open; the window still owes too many answers; or it did not answer in time. */
export const WindowErrorCode = {
  SessionNotFound: "session_not_found",
  WindowUnavailable: "window_unavailable",
  WindowBusy: "window_busy",
  WindowNotAnswering: "window_not_answering",
  AuditUnavailable: "audit_unavailable",
} as const
export type WindowErrorCode = (typeof WindowErrorCode)[keyof typeof WindowErrorCode]
export const PreviewErrorCode = {
  PreviewUnavailable: "preview_unavailable",
  PreviewServiceUnavailable: "preview_service_unavailable",
  PreviewLimit: "preview_limit",
} as const
export type PreviewErrorCode = (typeof PreviewErrorCode)[keyof typeof PreviewErrorCode]
/** Why the gateway refused a terminal method. invalid_request: a size, title, origin or view the method does not take. unavailable: this gateway runs no terminals, its terminal helper did not answer, or it is stopping. terminal_not_found: the caller has no such terminal, or this connection no such view of it; a terminal that ended takes no input. project_not_found and session_not_found: the place the terminal was to open in. terminal_folder_missing: that place's folder is not on this machine. terminal_limit_reached: the caller holds as many terminals, or the terminal as many views, as it may. terminal_start_failed: the program did not start, or the helper did not say in time that it did. terminal_closing: a close of this terminal waits for its answer. terminal_resume_unavailable: the programs that come back could not be read or saved. terminal_resume_rule_limit_reached: too many rules. terminal_resume_rule_invalid: a rule names no program, folder or arguments it could match (details: TerminalResumeRuleDetails). */
export const TerminalErrorCode = {
  InvalidRequest: "invalid_request",
  Unavailable: "unavailable",
  ProjectNotFound: "project_not_found",
  SessionNotFound: "session_not_found",
  TerminalFolderMissing: "terminal_folder_missing",
  TerminalLimitReached: "terminal_limit_reached",
  TerminalStartFailed: "terminal_start_failed",
  TerminalNotFound: "terminal_not_found",
  TerminalClosing: "terminal_closing",
  TerminalResumeUnavailable: "terminal_resume_unavailable",
  TerminalResumeRuleLimitReached: "terminal_resume_rule_limit_reached",
  TerminalResumeRuleInvalid: "terminal_resume_rule_invalid",
} as const
export type TerminalErrorCode = (typeof TerminalErrorCode)[keyof typeof TerminalErrorCode]
/** Attached to a refusal coded terminal_resume_rule_invalid. */
export interface TerminalResumeRuleDetails {
  /** The part of the rule that was refused. */
  field: TerminalResumeRulePart
}
/** A part of a resume rule. */
export const TerminalResumeRulePart = {
  Program: "program",
  Folder: "folder",
  Args: "args",
} as const
export type TerminalResumeRulePart =
  (typeof TerminalResumeRulePart)[keyof typeof TerminalResumeRulePart]
/** The person's terminal resume settings and the programs kept under them. */
export interface TerminalResumeState {
  /** The settings as kept. */
  settings: TerminalsSetResumeSettingsParams
  /** The most recently kept programs, ordered oldest first. */
  saved: TerminalSavedProgram[]
  /** Whether older kept programs were omitted. */
  more: boolean
}
/** Forget one kept terminal program (terminals.deleteSaved): it does not come back. The terminal keeps running. */
export interface TerminalsDeleteSavedParams {
  /** The terminal whose program to forget. */
  terminalId: TerminalId
}
/** One message of pty-runtime's terminal client protocol, version 1 (ready, styles, modes, frame, history, exit, error), for one view (terminals.outputAdded). The server renders: the window paints the rows it is given and runs no terminal emulator. */
export interface TerminalOutput {
  /** The terminal. */
  terminalId: TerminalId
  /** The view, chosen by the window, unique per connection. */
  viewId: TerminalViewId
  /** The protocol message as JSON text. */
  message: string
}
/** Open an HTTP preview for a service in the active session process group. */
export interface PreviewsOpenParams {
  /** Canonical lowercase hyphenated UUID identifying the session within the authenticated organization. */
  sessionId: string
  port: number
}
/** A kind of tab an installed app may ask for. page: a web page. session: a session in the app's own project. artifact: one artifact of such a session. view: the app's own page once more, showing one thing of its own. browser: an empty browser tab. terminal: a new terminal of the person's. artifacts: the list of artifacts in the app's own project. sessions: the list of its sessions. newSession: an unsent message to a new one. The last two need the right to change sessions. */
export const TabKind = {
  Page: "page",
  Session: "session",
  Artifact: "artifact",
  View: "view",
  Browser: "browser",
  Terminal: "terminal",
  Artifacts: "artifacts",
  Sessions: "sessions",
  NewSession: "newSession",
} as const
export type TabKind = (typeof TabKind)[keyof typeof TabKind]
/** Ask to open one tab beside the app, from an installed app's own connection only. The gateway decides and opens nothing itself; the window opens the tab on a yes. Admitted when the person left window.change on, and what it names by app_call.shape. Exactly the field its kind needs is given, or the ask is invalid_request. A person's connection is refused not_allowed. */
export interface WindowOpenTabParams {
  /** What to open. */
  kind: TabKind
  /** For a page: an http or https address with no user name or password in it. */
  url?: string
  /** For a chat: the chat, in the app's own project. For an artifact: the chat that holds it, in the app's own project. */
  sessionId?: string
  /** For an artifact: which one. The gateway decides by the chat alone; the window reads the artifact through that chat, so an artifact of another chat is not found. */
  artifactId?: ArtifactId
  /** For a view: what that page shows, in the app's own words. The page is told it in nessa/app-context. The app has one tab for each. */
  at?: string
  /** For a view: what the tab is called. Asked for again with another title, the open tab takes the new one. */
  title?: string
}
/** The app may open the tab it asked for. */
export interface WindowOpenTabResult {
  /** Every kind of tab the app may open now, each decided by the same policy as the one asked for. */
  opens: TabKind[]
}
/** Why an installed app's tab was refused. plugin_tabs_off: the app may not open tabs; the person turns that on in Settings. plugin_tab_not_its_own: the chat is not in the app's own project or does not exist, which are not told apart so an app cannot look for others. not_allowed: policy refuses this kind of tab to the app. busy: it could not be decided now. */
export const TabErrorCode = {
  InvalidRequest: "invalid_request",
  PluginTabsOff: "plugin_tabs_off",
  PluginTabNotItsOwn: "plugin_tab_not_its_own",
  NotAllowed: "not_allowed",
  Busy: "busy",
} as const
export type TabErrorCode = (typeof TabErrorCode)[keyof typeof TabErrorCode]
/** Why a page of this computer was not answered. project_not_found: the caller has no such project. local_page_unreachable: nothing answers HTTP on that port, or it broke off. local_page_timeout: the page took too long. local_page_port_refused: the gateway itself listens there. local_page_answer_gone: the rest of that answer is no longer kept, or this connection never had it. */
export const LocalPageErrorCode = {
  ProjectNotFound: "project_not_found",
  LocalPageUnreachable: "local_page_unreachable",
  LocalPageTimeout: "local_page_timeout",
  LocalPagePortRefused: "local_page_port_refused",
  LocalPageAnswerGone: "local_page_answer_gone",
} as const
export type LocalPageErrorCode =
  (typeof LocalPageErrorCode)[keyof typeof LocalPageErrorCode]
/** The HTTP method a page is asked with. */
export const LocalPageMethod = {
  GET: "GET",
  HEAD: "HEAD",
  POST: "POST",
  PUT: "PUT",
  PATCH: "PATCH",
  DELETE: "DELETE",
  OPTIONS: "OPTIONS",
} as const
export type LocalPageMethod = (typeof LocalPageMethod)[keyof typeof LocalPageMethod]
/** One HTTP header. A name can come more than once, as set-cookie does. */
export interface LocalPageHeader {
  /** The header's name. */
  name: string
  /** The header's value. Bytes outside ASCII are read as Latin-1. */
  value: string
}
/** Ask a page that runs on this computer (localPages.request), for a device that cannot reach it and for the window's API page: one HTTP request to a port on this computer's own loopback address, never to another machine and never to a port the gateway listens on. Admitted as opening a terminal in the project is. A redirect is answered as it is, never followed. Streams of events and WebSockets are not carried. */
export interface LocalPagesRequestParams {
  /** Names this request in the gateway's log. A page is asked once for each call, a repeated id included. */
  requestId: string
  /** The project the page is opened from, one projects.list returns. */
  projectId: string
  /** The port the page answers on. */
  port: number
  /** The HTTP method. */
  method: LocalPageMethod
  /** The path and query, starting with /, percent-encoded as in an address. */
  path: string
  /** The headers to send. host, content-length, accept-encoding, expect and the ones that concern one connection are left out: the gateway sets its own, and always asks for the page unpacked. */
  headers: LocalPageHeader[]
  /** What to send, standard base64 with padding: at most 32 KiB of bytes. Absent sends nothing. */
  body?: string
}
/** What the page answered (localPages.request), with the first part of its body. When size is more than that part, answerId names the rest: read it with localPages.read until size bytes are there. The rest is kept for this connection until each part was read, or 30 seconds after the last read. */
export interface LocalPagesRequestResult {
  /** The HTTP status. */
  status: number
  /** The headers as the page sent them, without the ones that concern one connection. */
  headers: LocalPageHeader[]
  /** How many bytes of the body the gateway holds, in all parts together. */
  size: number
  /** Whether the page sent more than that: past 4 MiB the rest is left out, and a stream of events is left out whole. */
  truncated: boolean
  /** The first part of the body, standard base64 with padding. */
  body: string
  /** Names the rest of the body. Present exactly when size is more than the first part. */
  answerId?: string
  /** The names of the headers that were asked for and not sent as asked: the gateway sent its own, or none. */
  leftOut: string[]
}
/** Read the next part of a page's body (localPages.read). Only the connection that asked for the page can. */
export interface LocalPagesReadParams {
  /** The answer, as localPages.request named it. */
  answerId: string
  /** Where the part starts: the end of the part before it. Any other place is refused invalid_request. */
  offset: number
}
/** One part of a page's body. */
export interface LocalPagesReadResult {
  /** The part's bytes, standard base64 with padding. The next part starts where it ends. */
  body: string
}
/** Why a project's browser pages can't be listed (browserPages.list). */
export const BrowserPageErrorCode = { ProjectNotFound: "project_not_found" } as const
export type BrowserPageErrorCode =
  (typeof BrowserPageErrorCode)[keyof typeof BrowserPageErrorCode]
/** A page open in a tab of a project. */
export interface BrowserOpenTab {
  /** The project the tab is in. */
  projectId: string
  /** Names the page in this list, for as long as it is listed. */
  pageId: string
  /** The page's own title, cut to 256 characters. Empty when it has none. */
  title: string
  /** The page's address. */
  address: string
  /** When the page was last visited. */
  visitedAtMs: number
}
/** A page of the browser's history. The history is one for all projects. */
export interface BrowserVisitedPage {
  /** Names the page in this list, for as long as it is listed. */
  pageId: string
  /** The page's own title, cut to 256 characters. Empty when it has none. */
  title: string
  /** The page's address. */
  address: string
  /** When the page was last visited. */
  visitedAtMs: number
}
/** What the desktop's browser has open and visited last (window.publishBrowserPages), sent by the desktop window whenever it changes. Each call replaces what the same window said before, and all of it is forgotten when the connection ends. Private tabs are never sent. */
export interface WindowPublishBrowserPagesParams {
  /** Names this call. A repeat says the same again. */
  requestId: string
  /** The window, as window.publish names it. What an older connection of the same window told is forgotten. */
  windowId: string
  /** Grows with each telling of this window. A telling older than the one held changes nothing. */
  revision: number
  /** The open tabs of every project of this gateway. */
  tabs: BrowserOpenTab[]
  /** The pages visited last, one for each address. */
  visits: BrowserVisitedPage[]
  /** False when tabs or visits were left out. */
  complete: boolean
}
/** List a project's browser pages (browserPages.list): its open tabs, then what the browser visited last, for the caller's own desktop. Empty while Nessa isn't running there; a window that is only hidden still counts. */
export interface BrowserPagesListParams {
  /** The project, one projects.list returns. */
  projectId: string
}
/** A page of the desktop's browser. */
export interface BrowserPage {
  /** Names the page in this list, for as long as it is listed. */
  pageId: string
  /** The page's own title, cut to 256 characters. Empty when it has none. */
  title: string
  /** The page's address. */
  address: string
  /** True for a tab open in this project. */
  open: boolean
  /** When the page was last visited. */
  visitedAtMs: number
}
/** Open tabs first, then visited pages, each the latest first. */
export interface BrowserPagesListResult {
  /** The pages. */
  items: BrowserPage[]
  /** False when pages were left out. */
  complete: boolean
}
/** A bookmark, or a folder of them. One without a url is a folder. */
export interface BookmarkItem {
  /** Names it for as long as it is kept, wherever it is moved. */
  itemId: string
  /** What it is called. */
  name: string
  /** The page's address. Left out for a folder. */
  url?: string
  /** The folder it is in. Left out at the top. */
  folderId?: string
}
/** Why bookmarks.change changed nothing. bookmark_not_found: a step names something that is not kept. bookmark_folder_not_found: a step puts something into a folder that is not kept, or into a bookmark. bookmark_place_gone: the item beforeId names is not in that folder. bookmark_inside_itself: a folder can't go into itself. bookmark_too_deep: folders go 8 deep. bookmark_id_taken: an added id is in use. bookmarks_full: 1,000 bookmarks. bookmark_folders_full: 200 folders. */
export const BookmarkErrorCode = {
  BookmarkNotFound: "bookmark_not_found",
  BookmarkFolderNotFound: "bookmark_folder_not_found",
  BookmarkPlaceGone: "bookmark_place_gone",
  BookmarkInsideItself: "bookmark_inside_itself",
  BookmarkTooDeep: "bookmark_too_deep",
  BookmarkIdTaken: "bookmark_id_taken",
  BookmarksFull: "bookmarks_full",
  BookmarkFoldersFull: "bookmark_folders_full",
} as const
export type BookmarkErrorCode = (typeof BookmarkErrorCode)[keyof typeof BookmarkErrorCode]
/** List the caller's bookmarks and folders (bookmarks.list), a page at a time: each folder is followed by all it holds, in the order the person put them in. */
export interface BookmarksListParams {
  /** The next of the page before. Refused revision_moved when the bookmarks changed since that page: begin again without it. */
  after?: string
}
/** A page of the caller's bookmarks. */
export interface BookmarksListResult {
  /** The revision of the whole list. 0 before anything was kept. */
  revision: number
  /** Bookmarks and folders, in order. */
  items: BookmarkItem[]
  /** Send it as after for the next page. Left out on the last. */
  next?: string
}
/** Follow the caller's bookmarks: what bookmarks.list answers, told whole at once and each time they change. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface BookmarksFollowParams {
  followId: FollowId
}
/** Part of the caller's bookmarks, as they are now. All parts of one telling have the same revision and come in order. */
export interface BookmarksFollowed {
  /** The revision of the whole list. 0 before anything was kept. */
  revision: number
  /** The bookmarks and folders of this part, in order. */
  items: BookmarkItem[]
}
/** One step of a change. add: keep a new bookmark, or a folder when url is left out. An address is kept once: a second bookmark of it is not made, and the id then means the one that is kept. rename: give it another name. move: put it, with all it holds, in another place. delete: remove it and all it holds. */
export interface BookmarkStep {
  /** What the step does. */
  kind: BookmarkStepKind
  /** The bookmark or folder. For add, a new id the caller makes up, which later steps can use. */
  itemId: string
  /** For add and rename. A bookmark added with an empty name is called after its site. */
  name?: string
  /** For add: the page's http or https address. Leave it out to make a folder. */
  url?: string
  /** For add and move: the folder it goes into. Leave it out for the top. */
  folderId?: string
  /** For add and move: the item in that folder it goes in front of. Leave it out to put it last. */
  beforeId?: string
}
/** Change the caller's bookmarks (bookmarks.change). The steps are made in order, all of them or none. Who asked, and what was there before, is kept with each change. */
export interface BookmarksChangeParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** What to change, in order. */
  steps: BookmarkStep[]
  /** The revision the steps were made for. Refused revision_moved when the bookmarks have changed since. Leave it out to change them as they are now. */
  ifRevision?: number
}
/** An address that was already kept. */
export interface BookmarkHeld {
  /** The id the step gave. */
  itemId: string
  /** The bookmark that has the address. */
  keptId: string
}
/** The bookmarks were changed. */
export interface BookmarksChangeResult {
  /** The revision now. */
  revision: number
  /** The addresses that were kept already, so no second bookmark was made. */
  held: BookmarkHeld[]
}
/** What a step of bookmarks.change does. */
export const BookmarkStepKind = {
  Add: "add",
  Rename: "rename",
  Move: "move",
  Delete: "delete",
} as const
export type BookmarkStepKind = (typeof BookmarkStepKind)[keyof typeof BookmarkStepKind]
/** A chat the person set aside. It is due once untilMs has passed; the gateway sends nothing at that moment. */
export interface Reminder {
  /** The chat. */
  sessionId: string
  /** When the person wants to see it again, in milliseconds since 1970. Left out when they gave no time. */
  untilMs?: number
}
/** Why reminders.set changed nothing. reminder_session_not_found: no such chat, or not one the caller may read. reminders_full: 500 chats are set aside. */
export const ReminderErrorCode = {
  ReminderSessionNotFound: "reminder_session_not_found",
  RemindersFull: "reminders_full",
} as const
export type ReminderErrorCode = (typeof ReminderErrorCode)[keyof typeof ReminderErrorCode]
/** List the chats the caller set aside (reminders.list). */
export interface RemindersListParams {}
/** The chats the caller set aside. */
export interface RemindersListResult {
  /** The revision of the whole list. 0 before anything was kept. */
  revision: number
  /** The chats set aside, the longest ago first. */
  items: Reminder[]
}
/** Follow the chats the caller set aside: what reminders.list answers, told whole at once and each time it changes. Answered before anything is read; what it reads, or why it may not, comes in follows.changed and follows.ended. */
export interface RemindersFollowParams {
  followId: FollowId
}
/** The chats the caller set aside, as they are now. */
export interface RemindersFollowed {
  /** The revision of the whole list. 0 before anything was kept. */
  revision: number
  /** The chats set aside, the longest ago first. */
  items: Reminder[]
}
/** Set a chat aside (reminders.set). One that is set aside already gets the new time. It is cleared by itself when the caller writes in the chat, and when the chat is deleted. */
export interface RemindersSetParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The chat, one the caller may read. */
  sessionId: string
  /** When to be reminded, in milliseconds since 1970. Leave it out to set the chat aside with no time. */
  untilMs?: number
}
/** The chat is set aside. */
export interface RemindersSetResult {
  /** The revision now. */
  revision: number
}
/** Bring a chat back (reminders.delete). A yes too when it was not set aside. */
export interface RemindersDeleteParams {
  /** Stable action identifier retained for retries of one logical command. A retry reuses it only to send the same thing again; anything else is a new request. */
  requestId: string
  /** The chat. */
  sessionId: string
}
/** The chat is not set aside. */
export interface RemindersDeleteResult {
  /** The revision now. */
  revision: number
}
