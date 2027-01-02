import type { ScreenClickKind } from "@nessa/client/internal"
import type { SignInAgent } from "../provider-authentication/model/recovery"
import type { SignInCommand } from "../provider-authentication/adapters/gateway-sign-in"
import type { AgentApiKeySave, ApiKeyAgent } from "../onboarding/application/ports"
import {
  AgentApiKeySaveRejected,
  AgentApiKeySaveUncertain,
  type AgentApiKeyAuditStatus,
  type AgentApiKeySaveRejectionReason,
} from "../onboarding/application/ports"
import type {
  InstallSnapshot,
  GatewayStartup,
  HostStartup,
} from "../startup/application/ports"
import {
  parseCallPicture,
  parseCallPress,
  type CallPicture,
  type CallPress,
} from "./call-pill"
import {
  latestViews,
  parseDragFailure,
  parseGrantOpened,
  parseGrantStatus,
  type DragFailure,
  type GrantOpened,
  type GrantStatus,
  type GuideDragPicture,
  type GuideView,
  type Permission,
} from "./permission-grant"
import { invokeHost, invokeHostBinary, listenHost } from "./ipc"
import type {
  HostAsk,
  HostCard,
  HostCardPlace,
  HostCardTold,
  PanelAsk,
  PanelHandoff,
  PanelPageDraw,
  HostSize,
  HostPoint,
  HostScreenAnswer,
  HostCardGiven,
  HostDrawn,
  HostClickAnswer,
  HostClickEnd,
  PreviewPaneAction,
} from "./ipc-contract"
import { saveInPage } from "./save-in-page"
import { hostRefusalFromInvoke } from "./startup-refusals"
export type { GatewayStartup, HostStartup } from "../startup/application/ports"

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window

export function sandboxSchemeRegistered(): boolean {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return false
  const internals = window.__TAURI_INTERNALS__
  return (
    typeof internals === "object" &&
    internals !== null &&
    "convertFileSrc" in internals &&
    typeof internals.convertFileSrc === "function"
  )
}

const HOST_EVENTS = {
  toggleSurface: "nessa://toggle-surface",
  menuShortcut: "nessa://menu-shortcut",
  panelAsk: "nessa://panel-ask",
  summoned: "nessa://summoned",
  focusComposer: "nessa://focus-composer",
  panelSized: "nessa://panel-sized",
  resizeStarted: "nessa://resize-started",
  resizeEnded: "nessa://resize-ended",
  updateAvailable: "nessa://update-available",
  updateProgress: "nessa://update-progress",
  updateFailed: "nessa://update-failed",
  updateWithdrawn: "nessa://update-withdrawn",
  linkNotOpened: "nessa://link-not-opened",
  attachmentDropped: "nessa://attachment-dropped",
  attachmentDragging: "nessa://attachment-dragging",
  attachmentReadying: "nessa://attachment-readying",
  attachmentBatch: "nessa://attachment-batch",
  pathsDragging: "nessa://paths-dragging",
  pathsDropBegan: "nessa://paths-drop-began",
  pathsDropped: "nessa://paths-dropped",
  gatewayStartup: "nessa://gateway-startup",
  reviewNoticeOpened: "nessa://review-notice-opened",
  setupRecorded: "nessa://setup-recorded",
  callPillPicture: "nessa://call-pill-picture",
  callPillPress: "nessa://call-pill-press",
  speechModel: "nessa://speech-model",
  speechElsewhere: "nessa://speech-elsewhere",
  askHold: "nessa://ask-hold",
  asked: "nessa://asked",
  card: "nessa://card",
  cardMouse: "nessa://card-mouse",
  cardTold: "nessa://card-told",
  permissionGrantView: "nessa://permission-grant-view",
  installedAppsChanged: "nessa://installed-apps-changed",
  browserPopup: "nessa://browser-popup",
  browserDownloads: "nessa://browser-downloads",
  browserHistory: "nessa://browser-history",
  browserPermission: "nessa://browser-permission",
  browserOpenTab: "nessa://browser-open-tab",
  browserInput: "nessa://browser-input",
  browserRepainted: "nessa://browser-repainted",
  browserSwipe: "nessa://browser-swipe",
  browserBlocked: "nessa://browser-blocked",
  browserPasskey: "nessa://browser-passkey",
} as const

export interface WebviewConsoleEntry {
  level: "warn" | "error"
  message: string
  source: string
}

export async function forwardWebviewConsole(entry: WebviewConsoleEntry): Promise<void> {
  if (!inTauri) return
  await invokeHost("plugin:dev-console|forward_webview_console", { entry })
}

export async function recordWindowFailure(failure: {
  message: string
  details: string
}): Promise<void> {
  if (!inTauri) return
  await invokeHost("record_window_failure", { failure })
}

export async function hostStartup(): Promise<HostStartup> {
  if (!inTauri) return { state: "ready" }
  return invokeHost("host_startup")
}

export async function copyNessaToApplications(
  expectedRevision: number,
): Promise<InstallSnapshot | null> {
  if (!inTauri) return null
  return invokeHost("copy_nessa_to_applications", { expectedRevision })
}

export async function observeNessaInstall(
  after: number | null,
): Promise<InstallSnapshot | null> {
  if (!inTauri) return null
  return invokeHost("observe_nessa_install", { after })
}

export function reloadWindow(): void {
  window.location.reload()
}

export async function restartNessa(): Promise<void> {
  if (!inTauri) {
    reloadWindow()
    return
  }
  await invokeHost("restart_nessa")
}

export async function openNessaApp(): Promise<void> {
  if (!inTauri) return
  await invokeHost("open_nessa_app")
}

export async function tellPanelUse(inUse: boolean): Promise<void> {
  if (!inTauri) return
  await invokeHost("panel_use_changed", { inUse })
}

export async function quitNessa(): Promise<void> {
  if (!inTauri) return
  await invokeHost("quit_nessa")
}

export async function lingerStatus(): Promise<unknown> {
  if (!inTauri) return { shown: "not-applicable" }
  return invokeHost("linger_status")
}

export type HostedSignInListener = {
  readonly id: number
  readonly port: number
}

export type HostedRedirectProbeAnswer = {
  readonly status: number
  readonly location: string | null
  readonly contentType: string | null
  readonly body: string | null
}

export async function hostedSignInListen(): Promise<HostedSignInListener> {
  return invokeHost("hosted_sign_in_listen")
}

export async function hostedSignInWait(id: number, state: string): Promise<string> {
  return invokeHost("hosted_sign_in_wait", { id, state })
}

export async function hostedSignInCancel(id: number): Promise<void> {
  await invokeHost("hosted_sign_in_cancel", { id })
}

export async function hostedSignInProbeRedirect(
  url: string,
): Promise<HostedRedirectProbeAnswer | null> {
  if (!inTauri) return null
  return invokeHost("hosted_sign_in_probe_redirect", { url })
}

export async function lingerAccept(): Promise<unknown> {
  if (!inTauri) return { shown: "not-applicable" }
  return invokeHost("linger_accept")
}

export async function gatewayStartup(): Promise<GatewayStartup> {
  if (!inTauri) return { revision: 0, state: "unmanaged" }
  return invokeHost("gateway_startup")
}

export async function onGatewayStartup(handler: (startup: GatewayStartup) => void) {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.gatewayStartup, handler)
}

export async function retryGatewayStartup(): Promise<void> {
  if (!inTauri) return
  await invokeHost("retry_gateway_startup")
}

export async function saveAgentApiKey(
  agent: ApiKeyAgent,
  key: string,
): Promise<AgentApiKeySave> {
  if (!inTauri) throw new Error("native credential store unavailable")
  let response: unknown
  try {
    response = await invokeHost("save_agent_api_key", { agent, key })
  } catch (failure) {
    throw decodeAgentApiKeySaveFailure(failure)
  }
  return decodeAgentApiKeySave(response)
}

function record(value: unknown): Record<string, unknown> | undefined {
  return typeof value === "object" && value !== null
    ? (value as Record<string, unknown>)
    : undefined
}

function exactKeys(value: Record<string, unknown>, keys: string[]) {
  const present = Object.keys(value).sort()
  return (
    present.length === keys.length && present.every((key, index) => key === keys[index])
  )
}

function auditStatus(value: unknown): AgentApiKeyAuditStatus | undefined {
  return value === "recorded" || value === "failed" || value === "unknown"
    ? value
    : undefined
}

export function decodeAgentApiKeySave(value: unknown): AgentApiKeySave {
  const payload = record(value)
  if (
    payload &&
    exactKeys(payload, ["status"]) &&
    (payload.status === "saved" || payload.status === "saved-audit-failed")
  ) {
    return { status: payload.status }
  }
  throw new AgentApiKeySaveUncertain("unknown")
}

export function decodeAgentApiKeySaveFailure(failure: unknown): Error {
  const payload = record(failure)
  if (!payload || typeof payload.status !== "string") {
    return new AgentApiKeySaveUncertain("unknown")
  }
  if (
    [
      "untrusted-caller",
      "unsupported-agent",
      "store-unavailable",
      "audit-unavailable",
    ].includes(payload.status) &&
    exactKeys(payload, ["status"])
  ) {
    return new AgentApiKeySaveRejected({
      reason: payload.status as Exclude<
        AgentApiKeySaveRejectionReason,
        "invalid-credential"
      >,
    })
  }
  const audit = auditStatus(payload.auditStatus)
  if (!audit || !exactKeys(payload, ["auditStatus", "status"])) {
    return new AgentApiKeySaveUncertain("unknown")
  }
  if (payload.status === "invalid-credential" && audit !== "unknown") {
    return new AgentApiKeySaveRejected({
      reason: "invalid-credential",
      auditStatus: audit,
    })
  }
  if (payload.status === "save-uncertain") return new AgentApiKeySaveUncertain(audit)
  return new AgentApiKeySaveUncertain("unknown")
}

export async function setFrosted(frosted: boolean) {
  if (!inTauri) return
  await invokeHost("set_frosted", { frosted })
}

export async function setDesktopZoom(zoom: number): Promise<void> {
  if (!inTauri) return
  await invokeHost("desktop_zoom", { zoom })
}

export async function moveWindow(): Promise<void> {
  if (!inTauri) return
  await invokeHost("plugin:window|start_dragging")
}

export async function toggleWindowZoom(): Promise<void> {
  if (!inTauri) return
  await invokeHost("plugin:window|internal_toggle_maximize")
}

export async function setDesktopColorScheme(
  choice: "system" | "light" | "dark",
): Promise<void> {
  if (!inTauri) return
  const { getCurrentWindow } = await import("@tauri-apps/api/window")
  await getCurrentWindow().setTheme(choice === "system" ? null : choice)
}

export async function onToggleSurface(handler: () => void) {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.toggleSurface, () => handler())
}

export async function onSummoned(handler: (showing: boolean) => void) {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.summoned, handler)
}

export async function onFocusComposer(handler: () => void) {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.focusComposer, () => handler())
}

export interface PanelSize {
  width: number
  height: number
}

export async function onWindowResize(handler: (size: PanelSize) => void) {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.panelSized, handler)
}

export async function windowSize(): Promise<PanelSize | null> {
  if (!inTauri) return null
  return invokeHost("panel_size")
}

export async function flushCompositor() {
  if (!inTauri) return
  await invokeHost("flush_compositor")
}

export async function loadShortcuts(): Promise<
  import("@nessa/client/internal").ShortcutsDocument | null
> {
  if (!inTauri) return null
  return invokeHost("load_shortcuts")
}

export async function onLiveResize(handler: (active: boolean) => void) {
  if (!inTauri) return () => undefined
  const unlisten = await Promise.all([
    listenHost(HOST_EVENTS.resizeStarted, () => handler(true)),
    listenHost(HOST_EVENTS.resizeEnded, () => handler(false)),
  ])
  return () => {
    for (const stop of unlisten) stop()
  }
}

export async function startResizeFromLeftEdge() {
  if (!inTauri) return
  const { getCurrentWindow } = await import("@tauri-apps/api/window")
  await getCurrentWindow().startResizeDragging("West")
}

export interface Release {
  from: string
  version: string
  notes: string | null
}

export interface Downloaded {
  downloaded: number
  total: number | null
}

export async function availableUpdate(): Promise<Release | null> {
  if (!inTauri) return null
  return invokeHost("available_update")
}

export async function onUpdateAvailable(handler: (release: Release) => void) {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.updateAvailable, handler)
}

export async function onUpdateWithdrawn(handler: () => void) {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.updateWithdrawn, () => handler())
}

export async function onUpdateProgress(handler: (progress: Downloaded) => void) {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.updateProgress, handler)
}

export async function onUpdateFailed(handler: (reason: string) => void) {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.updateFailed, handler)
}

export async function installUpdate(version: string): Promise<void> {
  if (!inTauri) return
  await invokeHost("install_update", { version })
}

export interface ChosenFile {
  path: string
  name: string
  size: number
  mimeType: string
  ticket: string
}

export type PickerRequestId = `p-${string}`

export async function chooseAttachmentFiles(
  requestId: PickerRequestId,
): Promise<ChosenFile[] | null> {
  if (!inTauri) return null
  return invokeHost("choose_attachment_files", { requestId })
}

export async function chooseChannelResources(
  kind: "files" | "folders",
): Promise<string[]> {
  if (!inTauri) return []
  return invokeHost("choose_channel_resources", { folders: kind === "folders" })
}

export async function chooseAgentProgram(): Promise<string | null> {
  if (!inTauri) return null
  return invokeHost("choose_agent_program")
}

export interface DroppedPath {
  path: string
  kind: "file" | "folder"
}

export async function onPathsDragged(handlers: {
  dragging: (over: boolean) => void
  began: (drop: string) => void
  dropped: (drop: string, paths: DroppedPath[], unread: number) => void
}): Promise<() => void> {
  if (!inTauri) return () => {}
  const stops = await Promise.all([
    listenHost(HOST_EVENTS.pathsDragging, (payload) =>
      handlers.dragging(payload.dragging),
    ),
    listenHost(HOST_EVENTS.pathsDropBegan, (payload) => handlers.began(payload.drop)),
    listenHost(HOST_EVENTS.pathsDropped, (payload) =>
      handlers.dropped(payload.drop, payload.paths, payload.unread),
    ),
  ])
  return () => stops.forEach((stop) => stop())
}

export async function openGatewayConfig(): Promise<void> {
  if (!inTauri) throw new Error("This window has no app to open the file with.")
  await invokeHost("open_gateway_config")
}

export async function homeFolder(): Promise<string | null> {
  if (!inTauri) return null
  return invokeHost("home_folder")
}

export interface DroppedOnPanel {
  batch: string
  files: ChosenFile[]
  text: { plain: string; uriList: string; html: string }
  refused: unknown
}

export async function onAttachmentDropped(
  handler: (dropped: DroppedOnPanel) => void,
): Promise<() => void> {
  if (!inTauri) return () => {}
  return listenHost(HOST_EVENTS.attachmentDropped, handler)
}

export async function onAttachmentReadying(
  handler: (file: { id: string; name: string; readying: boolean }) => void,
): Promise<() => void> {
  if (!inTauri) return () => {}
  return listenHost(HOST_EVENTS.attachmentReadying, handler)
}

export async function onAttachmentDragging(
  handler: (dragging: boolean) => void,
): Promise<() => void> {
  if (!inTauri) return () => {}
  return listenHost(HOST_EVENTS.attachmentDragging, (payload) =>
    handler(payload.dragging),
  )
}

export async function onAttachmentBatch(
  handler: (batch: string, gesture: "picked" | "dropped") => void,
): Promise<() => void> {
  if (!inTauri) return () => {}
  return listenHost(HOST_EVENTS.attachmentBatch, (payload) =>
    handler(payload.batch, payload.gesture),
  )
}

export async function readAttachmentBytes(ticket: string): Promise<ArrayBuffer | null> {
  if (!inTauri) return null
  return invokeHost("read_attachment_bytes", { ticket })
}

export const SAVE_TOKEN_HEADER = "x-nessa-save-token"

export const SAVE_PART_BYTES = 1024 * 1024

export type NotSavedReason =
  "too-large" | "malformed" | "no-dialog" | "not-open" | "not-written"

export interface FileNotSaved {
  reason: NotSavedReason
  detail: string
}

export type SaveBegun = { state: "open"; token: string } | { state: "cancelled" }

function wellFormed(text: string): string {
  return text.replace(
    /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g,
    "\uFFFD",
  )
}

export async function saveFile(
  bytes: Blob,
  name: string,
): Promise<"saved" | "cancelled"> {
  if (!inTauri) return saveInPage(bytes, name)
  const begun = await invokeHost("save_file_begin", { name: wellFormed(name) })
  if (begun.state === "cancelled") return "cancelled"
  const { token } = begun
  try {
    for (let offset = 0; offset < bytes.size; offset += SAVE_PART_BYTES) {
      const part = bytes.slice(offset, offset + SAVE_PART_BYTES)
      await invokeHostBinary("save_file_part", new Uint8Array(await part.arrayBuffer()), {
        [SAVE_TOKEN_HEADER]: token,
      })
    }
    await invokeHost("save_file_finish", { token })
    return "saved"
  } catch (error) {
    await invokeHost("save_file_abort", { token }).catch(() => {})
    throw error
  }
}

export type NotOpenedReason = "refused" | "opener-failed"

export interface LinkNotOpened {
  url: string
  reason: NotOpenedReason
  detail: string | null
}

export async function onLinkNotOpened(handler: (link: LinkNotOpened) => void) {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.linkNotOpened, handler)
}

export const NOTICE_ACCESS = ["unsupported", "not-asked", "allowed", "denied"] as const
export type NoticeAccess = (typeof NOTICE_ACCESS)[number]

export interface NoticeReview {
  readonly conversationId: string
  readonly executionId: string
  readonly permissionId: string
}

const noticeAccess = (value: unknown): NoticeAccess =>
  NOTICE_ACCESS.find((tag) => tag === value) ?? "unsupported"

export async function reviewNoticeAccess(): Promise<NoticeAccess> {
  if (!inTauri) return "unsupported"
  return noticeAccess(await invokeHost("review_notice_access"))
}

export async function askReviewNoticeAccess(): Promise<NoticeAccess> {
  if (!inTauri) return "unsupported"
  return noticeAccess(await invokeHost("review_notice_ask"))
}

export interface ReviewNoticeText extends NoticeReview {
  readonly title: string
  readonly body: string
}

export async function syncReviewNotices(
  reviews: readonly ReviewNoticeText[],
): Promise<void> {
  if (!inTauri) return
  await invokeHost("review_notice_sync", {
    reviews: reviews.map(
      ({ conversationId, executionId, permissionId, title, body }) => ({
        conversationId,
        executionId,
        permissionId,
        title,
        body,
      }),
    ),
  })
}

export async function onReviewNoticeOpened(handler: (conversationId: string) => void) {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.reviewNoticeOpened, (payload) => {
    if (typeof payload === "string" && payload.length > 0) handler(payload)
  })
}

export async function setCallPill(
  picture: CallPicture | null,
  chatShown: boolean,
): Promise<void> {
  if (!inTauri) return
  await invokeHost("call_pill_set", { call: picture, chatShown })
}

export function hearsSpeech(): boolean {
  return inTauri
}

export function readSpeechModel(): Promise<unknown> {
  return invokeHost("speech_model_read")
}

export function getSpeechModel(): Promise<unknown> {
  return invokeHost("speech_model_get")
}

export function cancelSpeechModel(): Promise<void> {
  return invokeHost("speech_model_cancel")
}

export async function onSpeechModel(
  handler: (state: unknown) => void,
): Promise<() => void> {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.speechModel, handler)
}

export async function onSpeechElsewhere(handler: () => void): Promise<() => void> {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.speechElsewhere, handler)
}

export function openSpeech(token: string): Promise<void> {
  return invokeHost("speech_open", { token })
}

const speechToken = (token: string) => ({ "x-nessa-speech-token": token })

export function hearSpeech(token: string, sound: Uint8Array): Promise<unknown> {
  return invokeHostBinary("speech_hear", sound, speechToken(token))
}

export function finishSpeech(token: string, sound: Uint8Array): Promise<unknown> {
  return invokeHostBinary("speech_finish", sound, speechToken(token))
}

export function stopSpeech(token: string): Promise<void> {
  return invokeHost("speech_stop", { token })
}

export async function onAskHold(handler: (hold: unknown) => void): Promise<() => void> {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.askHold, handler)
}

export function askSaid(id: number, words: string): Promise<boolean> {
  return invokeHost("ask_said", { id, words })
}

export function askBarDone(): Promise<void> {
  return invokeHost("ask_bar_done")
}

export async function onAsked(handler: () => void): Promise<() => void> {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.asked, handler)
}

export function nextAsk(): Promise<HostAsk | null> {
  return invokeHost("ask_next")
}

export function askPicture(id: number): Promise<ArrayBuffer> {
  return invokeHost("ask_picture", { id })
}

export function askTaken(id: number): Promise<void> {
  return invokeHost("ask_taken", { id })
}

export function screenBegin(ask: number, turn: string): Promise<void> {
  return invokeHost("screen_begin", { ask, turn })
}

export function screenOpen(
  turn: string,
): Promise<{ app: string; near: HostPoint } | null> {
  return invokeHost("screen_open", { turn })
}

export function screenLook(turn: string, near: HostPoint): Promise<ArrayBuffer> {
  return invokeHost("screen_look", { turn, near })
}

export function screenSafe(
  turn: string,
  near: HostPoint,
): Promise<{ from: HostPoint; to: HostPoint } | null> {
  return invokeHost("screen_safe", { turn, near })
}

export function screenIsOne(one: HostPoint, other: HostPoint): Promise<boolean> {
  return invokeHost("screen_is_one", { one, other })
}

export function screenCarry(from: string, to: string): Promise<void> {
  return invokeHost("screen_carry", { from, to })
}

export async function onPanelAsk(handler: (ask: PanelAsk) => void): Promise<() => void> {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.panelAsk, handler)
}

export function beginPanelWatch(): Promise<PanelHandoff> {
  return invokeHost("panel_watch_begin")
}

export function panelAnswers(ask: PanelAsk): Promise<void> {
  return invokeHost("panel_page_answer", { from: ask.window, number: ask.number })
}

export function panelPageDraw(page: PanelPageDraw): Promise<void> {
  return invokeHost("panel_page_draw", page)
}

export function panelPageGone(
  from: number,
  mount: number,
  number: number,
): Promise<void> {
  return invokeHost("panel_page_gone", { from, mount, number })
}

export function panelWorkIsBack(from: number): Promise<void> {
  return invokeHost("panel_watch_put_back", { from })
}

export function keepPanelWork(from: number, number: number, copy: string): Promise<void> {
  return invokeHost("panel_page_keep", { from, number, copy })
}

export function panelPageTry(from: number, name: string): Promise<void> {
  return invokeHost("panel_page_try", { from, name })
}

export function drawCard(card: HostCardGiven | null): Promise<HostDrawn> {
  return invokeHost("card_draw", { card })
}

export function cardTakesClicks(): Promise<boolean> {
  return invokeHost("card_takes_clicks")
}

export async function onCardTold(
  handler: (told: HostCardTold) => void,
): Promise<() => void> {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.cardTold, handler)
}

export function cardNow(): Promise<HostCard | null> {
  return invokeHost("card_now")
}

export function onCard(handler: (card: HostCard | null) => void): Promise<() => void> {
  return listenHost(HOST_EVENTS.card, handler)
}

export function onCardMouse(
  handler: (at: HostPoint | null) => void,
): Promise<() => void> {
  return listenHost(HOST_EVENTS.cardMouse, handler)
}

export function cardSized(
  number: number,
  sizes: { card: HostSize; labels: readonly (HostSize | null)[] },
): Promise<HostCardPlace | null> {
  return invokeHost("card_sized", { number, sizes })
}

export function closeCard(number: number): Promise<void> {
  return invokeHost("card_close", { number })
}

export function pickOnCard(number: number, label: string): Promise<void> {
  return invokeHost("card_pick", { number, label })
}

export function takeKeysOnCard(number: number): Promise<boolean> {
  return invokeHost("card_keys", { number })
}

export function replyOnCard(number: number, text: string): Promise<void> {
  return invokeHost("card_reply", { number, text })
}

export function guessOnCard(number: number, at: number): Promise<void> {
  return invokeHost("card_guess", { number, at })
}

export function stepOnCard(number: number, to: "next" | "back"): Promise<void> {
  return invokeHost("card_step", { number, to })
}

export function copyFromCard(number: number): Promise<void> {
  return invokeHost("card_copy", { number })
}

export function screenOver(turn: string): Promise<void> {
  return invokeHost("screen_over", { turn })
}

export function screenRead(turn: string): Promise<HostScreenAnswer> {
  return invokeHost("screen_read", { turn })
}

export function screenType(
  turn: string,
  words: { text: string; reading: number; replace?: string },
): Promise<HostScreenAnswer> {
  return invokeHost("screen_type", { turn, ...words })
}

export function screenClick(
  turn: string,
  ask: { near: HostPoint; at: HostPoint; name: string; kind: ScreenClickKind },
): Promise<HostClickAnswer> {
  return invokeHost("screen_click", { turn, ask })
}

export function screenClickEnded(click: number): Promise<HostClickEnd> {
  return invokeHost("screen_click_ended", { click })
}

export function clickOnCard(number: number, isYes: boolean): Promise<void> {
  return invokeHost("card_click", { number, isYes })
}

export function askPanelOpen(): Promise<boolean> {
  return invokeHost("ask_panel_open")
}

export function askNotSent(): Promise<void> {
  return invokeHost("ask_not_sent")
}

export async function readCardTextSize(): Promise<number | null> {
  if (!inTauri) return null
  return invokeHost("card_text_size")
}

export async function setCardTextSize(size: number): Promise<void> {
  if (!inTauri) return
  return invokeHost("set_card_text_size", { size })
}

export async function readAskKeys(): Promise<string | null> {
  if (!inTauri) return null
  return invokeHost("ask_keys")
}

export function setAskKeys(keys: string): Promise<void> {
  return invokeHost("set_ask_keys", { keys })
}

export async function onCallPillPress(
  handler: (press: CallPress) => void,
): Promise<() => void> {
  if (!inTauri) return () => undefined
  return listenHost(
    HOST_EVENTS.callPillPress,
    (payload) => {
      const press = parseCallPress(payload)
      if (press) handler(press)
    },
    { target: { kind: "WebviewWindow", label: "desktop" } },
  )
}

export async function onCallPillPicture(
  handler: (picture: CallPicture | null) => void,
): Promise<() => void> {
  if (!inTauri) return () => undefined
  let heard = false
  const stop = await listenHost(
    HOST_EVENTS.callPillPicture,
    (payload) => {
      heard = true
      handler(parseCallPicture(payload))
    },
    { target: { kind: "WebviewWindow", label: "call" } },
  )
  const now = parseCallPicture(await invokeHost("call_pill_read"))
  if (!heard) handler(now)
  return stop
}

export async function pressCallPill(press: CallPress): Promise<void> {
  if (!inTauri) return
  await invokeHost("call_pill_press", { press })
}

export async function dragCallPill(): Promise<void> {
  if (!inTauri) return
  await invokeHost("call_pill_drag")
}

export { inTauri }

export function windowSurface(): "panel" | "setup" {
  if (typeof window === "undefined") return "panel"
  return new URLSearchParams(window.location.search).get("surface") === "setup"
    ? "setup"
    : "panel"
}

export type SetupHandoff =
  | { outcome: "handed-over" }
  | { outcome: "no-native-host" }
  | { outcome: "panel-unavailable"; cause: unknown }
  | { outcome: "setup-not-recorded"; cause: unknown }
  | { outcome: "setup-close-failed"; panelShown: true; cause: unknown }

export type SetupWindowClose =
  | { outcome: "closed" }
  | { outcome: "no-native-host" }
  | { outcome: "close-failed"; cause: unknown }

export async function closeSetupWindow(): Promise<SetupWindowClose> {
  if (!inTauri) return { outcome: "no-native-host" }
  const { getCurrentWindow } = await import("@tauri-apps/api/window")
  try {
    await getCurrentWindow().close()
  } catch (cause) {
    return { outcome: "close-failed", cause }
  }
  return { outcome: "closed" }
}

export interface NativeSetupHandoff {
  setupClosed: boolean
  closeError: string | null
  recordError: string | null
}

export async function finishSetupWindow(
  completed: boolean,
  agent?: string,
): Promise<SetupHandoff> {
  if (!inTauri) return { outcome: "no-native-host" }
  let handoff: NativeSetupHandoff
  try {
    handoff = await invokeHost("finish_setup", {
      completed,
      agent: agent ?? null,
    })
  } catch (cause) {
    return { outcome: "panel-unavailable", cause }
  }
  if (handoff.recordError) {
    return { outcome: "setup-not-recorded", cause: handoff.recordError }
  }
  if (!handoff.setupClosed) {
    return { outcome: "setup-close-failed", panelShown: true, cause: handoff.closeError }
  }
  return { outcome: "handed-over" }
}

export async function setupTrayPoint(): Promise<{ x: number; y: number } | undefined> {
  if (!inTauri) return undefined
  try {
    return (await invokeHost("setup_tray_point")) ?? undefined
  } catch {
    return undefined
  }
}

export async function retrySetupRecord(agent?: string): Promise<SetupHandoff> {
  if (!inTauri) return { outcome: "no-native-host" }
  let handoff: NativeSetupHandoff
  try {
    handoff = await invokeHost("retry_setup_record", {
      agent: agent ?? null,
    })
  } catch (cause) {
    return { outcome: "setup-not-recorded", cause }
  }
  if (handoff.recordError) {
    return { outcome: "setup-not-recorded", cause: handoff.recordError }
  }
  if (!handoff.setupClosed) {
    return { outcome: "setup-close-failed", panelShown: true, cause: handoff.closeError }
  }
  return { outcome: "handed-over" }
}

export async function revealSetupWindow() {
  if (!inTauri) return
  await invokeHost("reveal_setup_window")
}

export async function replayOnboarding(): Promise<void> {
  if (!inTauri) return
  await invokeHost("replay_onboarding")
}

export async function onSetupRecorded(handler: () => void) {
  if (!inTauri) return () => undefined
  try {
    return await listenHost(HOST_EVENTS.setupRecorded, () => handler())
  } catch (cause) {
    console.warn("[nessa] could not listen for setup being recorded", cause)
    return () => undefined
  }
}

export type ChosenAgent =
  { outcome: "chosen"; agent: string } | { outcome: "none" } | { outcome: "unavailable" }

export async function loadChosenAgent(): Promise<ChosenAgent> {
  if (!inTauri) return { outcome: "none" }
  try {
    const agent = await invokeHost("chosen_agent")
    return agent === null || agent === undefined
      ? { outcome: "none" }
      : { outcome: "chosen", agent }
  } catch (cause) {
    console.warn("[nessa] could not read the agent setup chose", cause)
    return { outcome: "unavailable" }
  }
}

export function hasNativeHost(): boolean {
  return inTauri
}

export async function loadAssignedSurfaceCredential(
  stage: string,
  url: string,
): Promise<string> {
  if (!inTauri) throw new Error("A native host is required for local credential storage")
  try {
    return await invokeHost("load_surface_credential", { stage, url })
  } catch (error) {
    throw invokeFailure(error, "Could not load the desktop gateway credential.")
  }
}

export async function loadAssignedGatewayEndpoint(
  stage: string,
): Promise<string | undefined> {
  if (!inTauri) return undefined
  try {
    return (await invokeHost("load_gateway_endpoint", { stage })) ?? undefined
  } catch (error) {
    throw invokeFailure(error, "Could not verify the desktop gateway endpoint.")
  }
}

function textField(error: unknown, key: string): string | undefined {
  if (typeof error !== "object" || error === null || !Object.hasOwn(error, key))
    return undefined
  const value = error[key as keyof typeof error]
  return typeof value === "string" ? value : undefined
}

function invokeFailure(error: unknown, fallback: string): Error {
  const refusal = hostRefusalFromInvoke(error)
  if (refusal) return refusal
  if (error instanceof Error) return error
  const message = typeof error === "string" ? error : textField(error, "message")
  return new Error(typeof message === "string" && message.trim() ? message : fallback, {
    cause: error,
  })
}

export async function signInToProvider(
  provider: SignInAgent,
  command: SignInCommand,
): Promise<void> {
  if (!inTauri) throw new Error("Provider sign-in requires the native desktop host.")
  await invokeHost("sign_in_to_provider", { provider, command })
}

export async function providerLoginAvailable(): Promise<boolean> {
  if (!inTauri) return false
  try {
    return await invokeHost("provider_login_available")
  } catch {
    return false
  }
}

export async function writeClipboardText(text: string): Promise<void> {
  if (inTauri) {
    const { writeText } = await import("@tauri-apps/plugin-clipboard-manager")
    await writeText(text)
    return
  }
  if (!navigator.clipboard?.writeText) throw new Error("Clipboard is unavailable.")
  await navigator.clipboard.writeText(text)
}

export interface VaultCommandRequest {
  operation:
    | "status"
    | "setup"
    | "unlock"
    | "lock"
    | "changePassphrase"
    | "makeRecoveryCode"
    | "confirmRecoveryCode"
    | "unlockWithRecoveryCode"
  passphrase?: string
  code?: string
  remember?: boolean
}

export async function vaultCommand(request: VaultCommandRequest): Promise<unknown> {
  if (!inTauri) return undefined
  return invokeHost("vault_command", { request })
}

export interface VaultBiometricsRequest {
  operation: "status" | "unlock" | "forget"
}

export async function vaultBiometrics(request: VaultBiometricsRequest): Promise<unknown> {
  if (!inTauri) return undefined
  return invokeHost("vault_biometrics", { request })
}

export type PersonKeyRequest =
  | { operation: "read"; gateway: string }
  | { operation: "keep"; gateway: string; key: string }
  | { operation: "forget"; gateway: string }

export async function personKey(request: PersonKeyRequest): Promise<unknown> {
  if (!inTauri) return null
  return invokeHost("person_key", { request })
}

export interface HostAppPackage {
  readonly manifest: string
  readonly assets: readonly { readonly path: string; readonly bytes: string }[]
}

export function canInstallApps(): boolean {
  return inTauri
}

export async function chooseAppFolder(): Promise<HostAppPackage | null> {
  if (!inTauri) return null
  return invokeHost("installed_app_from_folder")
}

export async function acceptAppSetup(
  review: { readonly pluginId: string; readonly digest: string },
  pkg: HostAppPackage,
  accepted: readonly string[],
): Promise<void> {
  if (!inTauri) throw new Error("Apps install only in the desktop app")
  await invokeHost("installed_app_accept", {
    appId: review.pluginId,
    package: pkg,
    digest: review.digest,
    accepted,
  })
}

export async function placeInstalledApp(
  appId: string,
  pkg: HostAppPackage,
  digest: string,
): Promise<void> {
  if (!inTauri) throw new Error("Apps install only in the desktop app")
  await invokeHost("installed_app_place", { appId, package: pkg, digest })
}

export async function openInstalledApp(
  appId: string,
  pkg: HostAppPackage,
  digest: string,
): Promise<void> {
  if (!inTauri) throw new Error("Apps open only in the desktop app")
  await invokeHost("installed_app_open", { appId, package: pkg, digest })
}

export async function handInstalledAppCredential(
  appId: string,
  credential: string,
  expiresAt: number | undefined,
): Promise<void> {
  if (!inTauri) throw new Error("Apps install only in the desktop app")
  await invokeHost("installed_app_credential", {
    appId,
    credential,
    expiresAt: expiresAt ?? null,
  })
}

export async function stopInstalledApp(appId: string): Promise<void> {
  if (!inTauri) return
  await invokeHost("installed_app_stop", { appId })
}

export async function removeInstalledApp(appId: string): Promise<void> {
  if (!inTauri) return
  await invokeHost("installed_app_remove", { appId })
}

export async function keepOnlyInstalledApps(
  appIds: readonly string[],
): Promise<readonly string[]> {
  if (!inTauri) return []
  const answer = await invokeHost("installed_app_keep_only", { appIds })
  return Array.isArray(answer) && answer.every((id) => typeof id === "string")
    ? (answer as string[])
    : []
}

export async function runningInstalledApps(): Promise<readonly string[]> {
  if (!inTauri) return []
  const answer = await invokeHost("installed_app_running")
  return Array.isArray(answer) && answer.every((id) => typeof id === "string")
    ? (answer as string[])
    : []
}

export type DesktopGrant = "localCode" | "notifications" | "tray"

export interface InstalledAppGrants {
  readonly requested: readonly DesktopGrant[]
  readonly granted: readonly DesktopGrant[]
}

const NO_GRANTS: InstalledAppGrants = { requested: [], granted: [] }

function grantsOf(answer: unknown): InstalledAppGrants {
  const list = (value: unknown): DesktopGrant[] =>
    Array.isArray(value)
      ? value.filter(
          (item): item is DesktopGrant =>
            item === "localCode" || item === "notifications" || item === "tray",
        )
      : []
  if (typeof answer !== "object" || answer === null) return NO_GRANTS
  const { requested, granted } = answer as { requested?: unknown; granted?: unknown }
  return { requested: list(requested), granted: list(granted) }
}

export async function installedAppGrants(appId: string): Promise<InstalledAppGrants> {
  if (!inTauri) return NO_GRANTS
  return grantsOf(await invokeHost("installed_app_grants", { appId }))
}

export async function setInstalledAppGrant(
  appId: string,
  request: DesktopGrant,
  on: boolean,
): Promise<InstalledAppGrants> {
  if (!inTauri) throw new Error("Apps run only in the desktop app")
  return grantsOf(await invokeHost("installed_app_set_grant", { appId, request, on }))
}

export async function onInstalledAppsChanged(handler: () => void): Promise<() => void> {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.installedAppsChanged, () => handler(), {
    target: { kind: "WebviewWindow", label: "desktop" },
  })
}

export interface OutputWindowFile {
  readonly name: string
  readonly mimeType: string
  readonly bytes: Uint8Array<ArrayBuffer>
}

const ASK = "output-window:ask"
const FILE = "output-window:file"
const OPENER = "desktop"

export function outputWindowLabel(token: string): string {
  return `output-${token}`
}

export function createOutputWindowOpener(): (file: OutputWindowFile) => Promise<void> {
  const pending = new Map<string, OutputWindowFile>()
  let answering: Promise<void> | undefined

  function take(token: unknown): OutputWindowFile | undefined {
    if (typeof token !== "string") return undefined
    const file = pending.get(token)
    pending.delete(token)
    return file
  }

  function answerAsks(): Promise<void> {
    answering ??= (async () => {
      if (inTauri) {
        const { listen, emitTo } = await import("@tauri-apps/api/event")
        await listen<unknown>(
          ASK,
          ({ payload }) => {
            const token = isRecord(payload) ? payload.token : undefined
            const file = take(token)
            void emitTo(outputWindowLabel(String(token)), FILE, {
              token,
              file: file && {
                name: file.name,
                mimeType: file.mimeType,
                bytes: toBase64(file.bytes),
              },
            })
          },
          { target: { kind: "WebviewWindow", label: OPENER } },
        )
        return
      }
      window.addEventListener("message", (event) => {
        if (event.origin !== window.location.origin || !isRecord(event.data)) return
        if (event.data.kind !== ASK || !event.source) return
        const file = take(event.data.token)
        ;(event.source as Window).postMessage(
          { kind: FILE, token: event.data.token, file },
          window.location.origin,
        )
      })
    })()
    return answering
  }

  return async function openOutputWindow(file: OutputWindowFile): Promise<void> {
    const token = crypto.randomUUID()
    pending.set(token, file)
    try {
      await answerAsks()
      const url = `/output.html#${token}`
      if (inTauri) {
        const { WebviewWindow } = await import("@tauri-apps/api/webviewWindow")
        const opened = new WebviewWindow(outputWindowLabel(token), {
          url,
          title: file.name,
          width: 960,
          height: 720,
          minWidth: 360,
          minHeight: 240,
        })
        await new Promise<void>((resolve, reject) => {
          void opened.once("tauri://created", () => resolve())
          void opened.once("tauri://error", (event) =>
            reject(new Error(String(event.payload))),
          )
        })
      } else if (!window.open(url, "_blank", "popup,width=960,height=720")) {
        throw new Error("The window was not allowed to open")
      }
    } catch (error) {
      pending.delete(token)
      throw error
    }
  }
}

export const openOutputWindow = createOutputWindowOpener()

export async function receiveOutputFile(
  token: string,
): Promise<OutputWindowFile | undefined> {
  if (inTauri) {
    const { listen, emitTo } = await import("@tauri-apps/api/event")
    return new Promise((resolve) => {
      void listen<unknown>(
        FILE,
        ({ payload }) => {
          if (!isRecord(payload) || payload.token !== token) return
          resolve(parseFile(payload.file, (bytes) => fromBase64(bytes)))
        },
        { target: { kind: "WebviewWindow", label: outputWindowLabel(token) } },
      ).then(() => emitTo(OPENER, ASK, { token }))
    })
  }
  const opener = window.opener as Window | null
  if (!opener) return undefined
  return new Promise((resolve) => {
    const heard = (event: MessageEvent) => {
      if (event.origin !== window.location.origin || event.source !== opener) return
      if (!isRecord(event.data) || event.data.kind !== FILE || event.data.token !== token)
        return
      window.removeEventListener("message", heard)
      resolve(
        parseFile(event.data.file, (bytes) =>
          bytes instanceof Uint8Array && bytes.buffer instanceof ArrayBuffer
            ? new Uint8Array(bytes)
            : undefined,
        ),
      )
    }
    window.addEventListener("message", heard)
    opener.postMessage({ kind: ASK, token }, window.location.origin)
  })
}

function parseFile(
  value: unknown,
  bytesOf: (bytes: unknown) => Uint8Array<ArrayBuffer> | undefined,
): OutputWindowFile | undefined {
  if (!isRecord(value)) return undefined
  const bytes = bytesOf(value.bytes)
  if (typeof value.name !== "string" || typeof value.mimeType !== "string" || !bytes)
    return undefined
  return { name: value.name, mimeType: value.mimeType, bytes }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null
}

export function toBase64(bytes: Uint8Array): string {
  let text = ""
  for (let at = 0; at < bytes.length; at += 0x8000)
    text += String.fromCharCode(...bytes.subarray(at, at + 0x8000))
  return btoa(text)
}

function fromBase64(value: unknown): Uint8Array<ArrayBuffer> | undefined {
  if (typeof value !== "string") return undefined
  try {
    const text = atob(value)
    const bytes = new Uint8Array(text.length)
    for (let at = 0; at < text.length; at += 1) bytes[at] = text.charCodeAt(at)
    return bytes
  } catch {
    return undefined
  }
}

export type PreviewBounds = { left: number; top: number; width: number; height: number }
export type PageMemory = {
  readonly process: number
  readonly used: number
  readonly room: number
}
export type BrowserPage = {
  url: string
  favicon: string | null
  faviconSettled: boolean
  title: string | null
  color?: string | null
  audible: boolean
  snapshot: string | null
  canGoBack: boolean
  canGoForward: boolean
  blocked?: string | null
  passkeyAsks?: number
  memory?: PageMemory
  pointed?: { element: unknown; component: unknown }
}

export type ProfileQuery = { kind: "signIns" } | { kind: "signOut" } | { kind: "helpers" }
export type CookieHelperState = "ready" | "missing" | "failed"
export interface CookieHelperRow {
  hosts: string[]
  state: CookieHelperState
}
export type ProfileAnswer =
  | { kind: "kept" }
  | { kind: "noneSignedIn" }
  | { kind: "wiped" }
  | { kind: "helpers"; helpers: CookieHelperRow[] }
  | {
      kind: "refused"
      code: "needs-macos-14" | "views-open" | "history-stays" | "unavailable"
      message: string
    }

export function profileAnswer(value: unknown): ProfileAnswer | null {
  if (!value || typeof value !== "object") return null
  const kind = (value as { kind?: unknown }).kind
  if (kind === "kept" || kind === "noneSignedIn" || kind === "wiped") return { kind }
  if (kind === "helpers") {
    const helpers = (value as { helpers?: unknown }).helpers
    if (!Array.isArray(helpers)) return null
    const rows: CookieHelperRow[] = []
    for (const row of helpers) {
      const hosts = (row as { hosts?: unknown } | null)?.hosts
      const state = (row as { state?: unknown } | null)?.state
      if (
        !Array.isArray(hosts) ||
        !hosts.every((host) => typeof host === "string") ||
        (state !== "ready" && state !== "missing" && state !== "failed")
      )
        return null
      rows.push({ hosts: hosts as string[], state })
    }
    return { kind, helpers: rows }
  }
  if (kind !== "refused") return null
  const code = (value as { code?: unknown }).code
  const message = (value as { message?: unknown }).message
  if (
    (code === "needs-macos-14" ||
      code === "unavailable" ||
      code === "views-open" ||
      code === "history-stays") &&
    typeof message === "string"
  ) {
    return { kind, code, message }
  }
  return null
}

export async function browserProfile(query: ProfileQuery): Promise<ProfileAnswer> {
  if (!inTauri) {
    return {
      kind: "refused",
      code: "unavailable",
      message: "Sign-out runs in the desktop app.",
    }
  }
  const unreachable: ProfileAnswer = {
    kind: "refused",
    code: "unavailable",
    message: "The browser profile could not be reached.",
  }
  try {
    return profileAnswer(await invokeHost("browser_profile", { query })) ?? unreachable
  } catch {
    return unreachable
  }
}

export interface PopupWindow {
  readonly id: number
  readonly size: { readonly width: number; readonly height: number } | null
}

export interface BrowserPopup {
  key: string
  open: readonly PopupWindow[]
}

export type PopupAct =
  | { kind: "place"; bounds: PreviewBounds | null }
  | { kind: "read" | "snapshot" | "close" }

function popupWindow(value: unknown): PopupWindow | null {
  if (!value || typeof value !== "object") return null
  const { id, size } = value as { id?: unknown; size?: unknown }
  if (typeof id !== "number") return null
  if (!Array.isArray(size)) return { id, size: null }
  const [width, height] = size as unknown[]
  return typeof width === "number" && typeof height === "number"
    ? { id, size: { width, height } }
    : { id, size: null }
}

export function popupNotice(value: unknown): BrowserPopup | null {
  if (!value || typeof value !== "object") return null
  const { key, open } = value as { key?: unknown; open?: unknown }
  if (typeof key !== "string" || !Array.isArray(open)) return null
  const windows = open.map(popupWindow)
  return windows.includes(null)
    ? null
    : { key, open: windows.filter((each) => each !== null) }
}

export interface BrowserPasskey {
  key: string
  asks: number
}

export async function listenBrowserPasskey(
  handler: (notice: BrowserPasskey) => void,
): Promise<() => void> {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.browserPasskey, (payload) => {
    if (!payload || typeof payload !== "object") return
    const { key, asks } = payload as Partial<Record<string, unknown>>
    if (typeof key === "string" && typeof asks === "number") handler({ key, asks })
  })
}

export type BrowserBlocked = { key: string; message: string }

export function blockedNotice(value: unknown): BrowserBlocked | null {
  if (!value || typeof value !== "object") return null
  if (!Object.hasOwn(value, "key") || !Object.hasOwn(value, "message")) return null
  const { key, message } = value as Partial<Record<string, unknown>>
  if (typeof key !== "string" || typeof message !== "string" || message.length === 0)
    return null
  return { key, message }
}

export async function listenBrowserBlocked(
  handler: (notice: BrowserBlocked) => void,
): Promise<() => void> {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.browserBlocked, (payload) => {
    const notice = blockedNotice(payload)
    if (notice) handler(notice)
  })
}

export async function listenBrowserPopup(
  handler: (popup: BrowserPopup) => void,
): Promise<() => void> {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.browserPopup, (payload) => {
    const notice = popupNotice(payload)
    if (notice) handler(notice)
  })
}

export async function browserEveryday(query: unknown): Promise<unknown> {
  return invokeHost("browser_everyday", { query })
}

export async function browserDescribe(query: {
  tab: string
  document: string
  request: string
  elements: readonly number[]
}): Promise<unknown> {
  if (!inTauri) return null
  return invokeHost("browser_describe", { query }).catch(() => null)
}

export async function listenHostEvent(
  name: string,
  handler: (payload: unknown) => void,
): Promise<() => void> {
  const { listen } = await import("@tauri-apps/api/event")
  return listen<unknown>(name, ({ payload }) => handler(payload))
}

export async function previewPane(
  key: string,
  action: PreviewPaneAction,
): Promise<BrowserPage | null> {
  return invokeHost("preview_pane", { key, action })
}

export async function publishBrowserTabs(
  scope: string,
  tabs: { id: string; title: string; url: string; front: boolean; private?: boolean }[],
): Promise<void> {
  if (!inTauri) return
  await previewPane("publish", { kind: "publish", scope, tabs }).catch(() => undefined)
}

export async function startBrowserForward(
  key: string,
  port: number,
  grant: { endpoint: string; ticket: string },
): Promise<number> {
  return invokeHost("start_forward", { key, port, ...grant })
}

export async function stopBrowserForward(key: string): Promise<void> {
  return invokeHost("stop_forward", { key })
}

export interface MenuShortcut {
  readonly code: string
  readonly key: string
  readonly shift?: boolean
}

export async function installMenuShortcuts(): Promise<() => void> {
  if (!inTauri) return () => undefined
  return listenHost(HOST_EVENTS.menuShortcut, (payload) => {
    if (
      typeof payload !== "object" ||
      payload === null ||
      typeof (payload as { code?: unknown }).code !== "string" ||
      typeof (payload as { key?: unknown }).key !== "string"
    )
      return
    const { code, key, shift } = payload as MenuShortcut
    window.dispatchEvent(
      new KeyboardEvent("keydown", {
        code,
        key,
        metaKey: true,
        shiftKey: shift === true,
        cancelable: true,
        bubbles: true,
      }),
    )
  })
}

export async function onBrowserForwardClosed(closed: (key: string) => void) {
  return listenHost("nessa://preview-closed", closed)
}

export interface SshForward {
  readonly forward: number
  readonly seq: number
  readonly gatewayId: string
  readonly sshAlias: string
  readonly port: number
  readonly phase:
    | "idle"
    | "starting"
    | "up"
    | "lost"
    | "backoff"
    | "needsAuth"
    | "unreachable"
    | "removing"
    | "removed"
  readonly generation: number
  readonly fails: number
  readonly detail: string | null
}

export async function holdSshForwards(
  hosts: readonly { gatewayId: string; sshAlias: string; localPort: number }[],
): Promise<readonly SshForward[]> {
  if (!inTauri) return []
  return invokeHost("ssh_forwards_hold", {
    hosts: hosts.map(({ gatewayId, sshAlias, localPort }) => ({
      gatewayId,
      sshAlias,
      localPort,
    })),
  })
}

export async function retrySshForward(gatewayId: string): Promise<void> {
  if (!inTauri) return
  return invokeHost("ssh_forward_retry", { gatewayId })
}

export async function onSshForwardChanged(
  changed: (forward: SshForward) => void,
): Promise<() => void> {
  if (!inTauri) return () => {}
  return listenHost("ssh-forward-changed", changed)
}

export async function runSshHost(
  action: "list" | "add" | "update" | "remove",
  alias?: string,
): Promise<Record<string, unknown>> {
  if (!inTauri) throw new Error("Adding SSH hosts needs the Nessa app.")
  return invokeHost("ssh_host_run", { action, alias: alias ?? null })
}

export async function openSshHost(alias: string): Promise<void> {
  if (!inTauri) throw new Error("Opening an SSH host in a browser needs the Nessa app.")
  return invokeHost("ssh_host_open", { alias })
}

export async function permissionGrantStatus(
  permission: Permission,
): Promise<GrantStatus> {
  if (!inTauri) return "not-applicable"
  return parseGrantStatus(await invokeHost("permission_grant_status", { permission }))
}

export async function openPermissionGrant(permission: Permission): Promise<GrantOpened> {
  if (!inTauri) return { status: "not-applicable", attempt: null }
  return parseGrantOpened(await invokeHost("permission_grant_open", { permission }))
}

export async function revealPanel(): Promise<void> {
  if (!inTauri) return
  await invokeHost("reveal_panel")
}

export async function closePermissionGrant(attempt: number | null): Promise<void> {
  if (!inTauri) return
  await invokeHost("permission_grant_close", { attempt })
}

export async function dragPermissionGuide(
  picture: GuideDragPicture | null,
): Promise<DragFailure | null> {
  if (!inTauri) return "not-applicable"
  try {
    await invokeHost("permission_guide_drag", { picture })
    return null
  } catch (refusal: unknown) {
    return parseDragFailure(refusal) ?? "unreadable"
  }
}

export async function onPermissionGuideView(
  handler: (view: GuideView | null) => void,
): Promise<() => void> {
  if (!inTauri) return () => undefined
  const deliver = latestViews(handler)
  const stop = await listenHost(HOST_EVENTS.permissionGrantView, (payload) =>
    deliver(payload),
  )
  deliver(await invokeHost("permission_guide_view"))
  return stop
}
