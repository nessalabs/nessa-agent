import type { SignInAgent } from "../provider-authentication/model/recovery"
import type { SignInCommand } from "../provider-authentication/adapters/gateway-sign-in"
/**
 * The desktop window controls, guarded so the same UI also runs in a plain
 * browser (`pnpm dev`) where there is no Tauri host to talk to.
 *
 * Event names and the size payload are the host/shell contract. They are
 * declared here and again in `src-tauri/src/host.rs`; a Rust test fails if a
 * name on that side is missing from this file.
 */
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
  parseGrantStatus,
  type DragFailure,
  type GrantStatus,
  type GuideDragPicture,
  type GuideView,
  type Permission,
} from "./permission-grant"
import { saveInPage } from "./save-in-page"
import { hostRefusalFromInvoke } from "./startup-refusals"
export type { GatewayStartup, HostStartup } from "../startup/application/ports"

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window

/**
 * Whether this webview's host registered the `nessa-sandbox` scheme.
 *
 * A real webview installs `convertFileSrc` with the rest of the host. An IPC
 * stub that only answers commands does not, and a sandboxed frame cannot open
 * a scheme that host did not register.
 */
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
  runtimeCopy: "nessa://runtime-copy",
  reviewNoticeOpened: "nessa://review-notice-opened",
  setupRecorded: "nessa://setup-recorded",
  callPillPicture: "nessa://call-pill-picture",
  callPillPress: "nessa://call-pill-press",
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

/** How many staged runtime files have finished `sync_all`.
 *
 * `settled` means the host stopped reporting. It does not say the generation
 * was published. This is not gateway startup, and setup does not treat it as
 * readiness. */
export interface RuntimeCopy {
  state: "copying" | "settled"
  filesCompleted: number
  filesTotal: number
  bytesCompleted: number
  bytesTotal: number
}

export interface WebviewConsoleEntry {
  level: "warn" | "error"
  message: string
  source: string
}

/** Mirrors a development webview warning or error to the host terminal. */
export async function forwardWebviewConsole(entry: WebviewConsoleEntry): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("plugin:dev-console|forward_webview_console", { entry })
}

export async function recordWindowFailure(failure: {
  message: string
  details: string
}): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("record_window_failure", { failure })
}

/**
 * Whether the host could put itself together at launch (ADR 221). Asked before
 * anything else is mounted; the browser has no native host and is always ready.
 */
export async function hostStartup(): Promise<HostStartup> {
  if (!inTauri) return { state: "ready" }
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<HostStartup>("host_startup")
}

export async function copyNessaToApplications(
  expectedRevision: number,
): Promise<InstallSnapshot | null> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<InstallSnapshot | null>("copy_nessa_to_applications", {
    expectedRevision,
  })
}

export async function observeNessaInstall(
  after: number | null,
): Promise<InstallSnapshot | null> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<InstallSnapshot | null>("observe_nessa_install", { after })
}

export function reloadWindow(): void {
  window.location.reload()
}

export async function restartNessa(): Promise<void> {
  if (!inTauri) {
    reloadWindow()
    return
  }
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("restart_nessa")
}

export async function openNessaApp(): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("open_nessa_app")
}

/** Quits Nessa: the way out of a refused launch that trying again cannot clear. */
export async function quitNessa(): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("quit_nessa")
}

/**
 * What logind says about linger for this account, and what this process has
 * chosen. A browser has no logind; the no-op is not a claim that linger is on.
 */
export async function lingerStatus(): Promise<unknown> {
  if (!inTauri) return { shown: "not-applicable" }
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("linger_status")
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
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<HostedSignInListener>("hosted_sign_in_listen")
}

export async function hostedSignInWait(id: number, state: string): Promise<string> {
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<string>("hosted_sign_in_wait", { id, state })
}

export async function hostedSignInCancel(id: number): Promise<void> {
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("hosted_sign_in_cancel", { id })
}

export async function hostedSignInProbeRedirect(
  url: string,
): Promise<HostedRedirectProbeAnswer | null> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<HostedRedirectProbeAnswer | null>("hosted_sign_in_probe_redirect", {
    url,
  })
}

/** Ask logind to enable linger. The answer is the confirming read. */
export async function lingerAccept(): Promise<unknown> {
  if (!inTauri) return { shown: "not-applicable" }
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("linger_accept")
}

/**
 * The latest gateway startup transition retained by the host.
 *
 * The browser has no native gateway lifecycle. Its same-origin server is
 * already the thing setup asks, so it reports that the native lifecycle is
 * unmanaged and keeps the existing browser workflow.
 */
export async function gatewayStartup(): Promise<GatewayStartup> {
  if (!inTauri) return { revision: 0, state: "unmanaged" }
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<GatewayStartup>("gateway_startup")
}

/** Subscribes to host-owned gateway startup transitions. */
export async function onGatewayStartup(handler: (startup: GatewayStartup) => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<GatewayStartup>(HOST_EVENTS.gatewayStartup, ({ payload }) =>
    handler(payload),
  )
}

/** Subscribes to private-runtime copy progress. A browser has no staged runtime. */
export async function onRuntimeCopy(handler: (progress: RuntimeCopy) => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<RuntimeCopy>(HOST_EVENTS.runtimeCopy, ({ payload }) => handler(payload))
}

/**
 * The latest private-runtime copy report retained by the host.
 *
 * A browser has no staged runtime. `null` means the host has not reported.
 * Subscribe with `onRuntimeCopy` before calling this, and keep an event that
 * arrives while this read is in flight: that event is newer than a snapshot
 * taken before it.
 */
export async function runtimeCopy(): Promise<RuntimeCopy | null> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<RuntimeCopy | null>("runtime_copy")
}

/** Asks the host to retry a failed gateway reconciliation. */
export async function retryGatewayStartup(): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("retry_gateway_startup")
}

/** Saves one supported agent API key in the native secure credential store. */
export async function saveAgentApiKey(
  agent: ApiKeyAgent,
  key: string,
): Promise<AgentApiKeySave> {
  if (!inTauri) throw new Error("native credential store unavailable")
  const { invoke } = await import("@tauri-apps/api/core")
  let response: unknown
  try {
    response = await invoke<unknown>("save_agent_api_key", { agent, key })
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

/**
 * The frosted surface is a native window effect, so the clear surface has to
 * turn it off in the host as well as in CSS.
 */
export async function setFrosted(frosted: boolean) {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("set_frosted", { frosted })
}

/**
 * Zooms the desktop window's page, as a browser zooms one, and moves what the
 * host lines up with it (the traffic lights, the window's smallest size). The
 * host takes only a step of `window-zoom.json` and refuses anything else. A
 * browser has its own zoom, so this is never bound there
 * (`src/desktop/main.tsx`).
 */
export async function setDesktopZoom(zoom: number): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("desktop_zoom", { zoom })
}

export async function moveWindow(): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("plugin:window|start_dragging")
}

export async function toggleWindowZoom(): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("plugin:window|internal_toggle_maximize")
}

export async function setDesktopColorScheme(
  choice: "system" | "light" | "dark",
): Promise<void> {
  if (!inTauri) return
  const { getCurrentWindow } = await import("@tauri-apps/api/window")
  await getCurrentWindow().setTheme(choice === "system" ? null : choice)
}

/**
 * Subscribes to the tray menu's surface request. Returns a promise for the
 * unsubscribe, and a no-op outside Tauri where there is no tray.
 */
export async function onToggleSurface(handler: () => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen(HOST_EVENTS.toggleSurface, () => handler())
}

/**
 * Subscribes to the global summon accelerator, reporting whether the panel is
 * now showing.
 *
 * The host registers that accelerator with the system, so the press is taken
 * before any window sees a key. A surface that teaches the shortcut cannot
 * learn it was pressed any other way.
 */
export async function onSummoned(handler: (showing: boolean) => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<boolean>(HOST_EVENTS.summoned, ({ payload }) => handler(payload))
}

/**
 * Subscribes to the panel being summoned, so the composer can take the caret.
 */
export async function onFocusComposer(handler: () => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen(HOST_EVENTS.focusComposer, () => handler())
}

/** The host window's size, in CSS pixels. Matches `host::PanelSize`. */
export interface PanelSize {
  width: number
  height: number
}

/**
 * Subscribes to the window changing size, whoever is driving it. Returns a
 * promise for the unsubscribe, and a no-op outside Tauri.
 *
 * The size is carried, and it comes from the host rather than from Tauri's own
 * window APIs. The webview is deliberately larger than the window and pinned to
 * its bottom right corner, so that a resize never moves the page's viewport and
 * so cannot displace anything already drawn — see `src-tauri/src/platform/`.
 * Tauri reads a window's inner size off that same view, so with the view
 * detached from the window `innerSize()` answers with the stage, agreeing with
 * `innerHeight` and with nothing the reader can see. The host reads AppKit's
 * content rect instead, which a fixed webview cannot falsify, and sends it.
 */
export async function onWindowResize(handler: (size: PanelSize) => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<PanelSize>(HOST_EVENTS.panelSized, ({ payload }) => handler(payload))
}

/**
 * The window's size now, for a page with no size event coming. The host sends
 * one as it places the panel, which a webview that reloaded mid-session — a
 * devtools reload — will have missed.
 */
export async function windowSize(): Promise<PanelSize | null> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<PanelSize>("panel_size")
}

/**
 * Drops vacated compositor tiles. WebKitGTK keeps the previous frame of a
 * bubble that has changed y; macOS and the browser preview do not need this.
 */
export async function flushCompositor() {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("flush_compositor")
}

/** Stage-scoped shortcuts cache (or null outside Tauri — use bundled defaults). */
export async function loadShortcuts(): Promise<
  import("@nessa/client/internal").ShortcutsDocument | null
> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("load_shortcuts")
}

/**
 * Subscribes to the window being live-resized — held by its frame, as opposed
 * to resized programmatically.
 *
 * macOS runs that gesture itself and tells the webview nothing about it, so
 * the host forwards AppKit's own notifications (see `platform/macos/live_resize.rs`); there
 * is no reading it off the page's own events. Outside Tauri there is no
 * window frame to hold, so the handler is simply never called.
 */
export async function onLiveResize(handler: (active: boolean) => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  const unlisten = await Promise.all([
    listen(HOST_EVENTS.resizeStarted, () => handler(true)),
    listen(HOST_EVENTS.resizeEnded, () => handler(false)),
  ])
  return () => {
    for (const stop of unlisten) stop()
  }
}

/**
 * Starts a live resize from the panel's left edge.
 *
 * West only: the panel is pinned to the right of the screen and spans the work
 * area's height, so width is the one dimension it owns.
 *
 * In practice macOS claims the frame first and resizes the window without ever
 * telling the webview, so this runs only when the pointer lands inside the
 * handle but outside the system's own grab zone. It is kept as the fallback
 * for that band and for hosts with no system resize border of their own; the
 * border glow deliberately does not depend on it firing (see `useEdgeReveal`).
 */
export async function startResizeFromLeftEdge() {
  if (!inTauri) return
  const { getCurrentWindow } = await import("@tauri-apps/api/window")
  await getCurrentWindow().startResizeDragging("West")
}

/**
 * A published release newer than the running build. Matches `updater::Release`.
 *
 * `notes` is what the release manifest published, or `null` when it published
 * none — which is what ships first, since nothing fills that field yet.
 */
export interface Release {
  from: string
  version: string
  notes: string | null
}

/** How far the download has got. Matches `updater::Downloaded`. */
export interface Downloaded {
  downloaded: number
  /** What the server declared, or `null` when it declared nothing. */
  total: number | null
}

/**
 * The release the host has already found, for a panel that has just mounted.
 *
 * The check runs once at launch and can finish before this page exists — or
 * long before, on a launch where the panel is never opened — so the event alone
 * would lose it. The host keeps the announcement and answers this with it.
 */
export async function availableUpdate(): Promise<Release | null> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<Release | null>("available_update")
}

/** Subscribes to a check finding a newer release. */
export async function onUpdateAvailable(handler: (release: Release) => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<Release>(HOST_EVENTS.updateAvailable, ({ payload }) => handler(payload))
}

export async function onUpdateWithdrawn(handler: () => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen(HOST_EVENTS.updateWithdrawn, () => handler())
}

/** Subscribes to the progress of the download this panel asked for. */
export async function onUpdateProgress(handler: (progress: Downloaded) => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<Downloaded>(HOST_EVENTS.updateProgress, ({ payload }) => handler(payload))
}

/**
 * Subscribes to that download being refused, with the host's reason.
 *
 * The one update failure that reaches the screen: a check nobody asked for
 * stays quiet, but an install somebody asked for owes them an answer.
 */
export async function onUpdateFailed(handler: (reason: string) => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<string>(HOST_EVENTS.updateFailed, ({ payload }) => handler(payload))
}

/**
 * Downloads the announced update and restarts onto it.
 *
 * The host owns all of it — the endpoint, the signature, the install — so this
 * only asks. Progress and refusal come back as events; success comes back as
 * the app restarting.
 */
export async function installUpdate(version: string): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("install_update", { version })
}

/** One file the person chose in the host's picker. Matches `attachments::ChosenFile`. */
export interface ChosenFile {
  /** The absolute path, as the operating system spells it. */
  path: string
  /** The final component of that path. */
  name: string
  /** The file's length in bytes. */
  size: number
  /**
   * What the operating system says this file is: lowercase, no parameters, in
   * the same shape a browser puts in `File.type`.
   *
   * It goes exactly where a dropped or pasted file's `type` goes, which is the
   * point of it being here — what becomes of an attachment is decided by its
   * type and never by the gesture that attached it, so a file picked through
   * the host and the same file dropped on the panel must take the same route.
   * macOS answers from the path's Uniform Type Identifier and Linux from
   * shared-mime-info, so a format this app's extension table has never heard of
   * (`.ico`, `.svgz`, `.jp2`, `.xbm`) is still recognised as an image.
   *
   * Empty where the platform has no answer — Windows always, and macOS for a
   * type it knows and has no MIME name for. The host never guesses one from the
   * extension: that is the caller's fallback, and it must not also be the
   * host's, or the two could disagree.
   */
  mimeType: string
  /**
   * The one-shot ticket {@link readAttachmentBytes} reads this file with.
   *
   * Opaque, unguessable, and good exactly once. It is what authorises a read —
   * `path` is not, and has not been since the host stopped opening whatever
   * path the page named. Hand it back unchanged and do not keep it after it has
   * been used: a second presentation rejects with `ticket-already-used`.
   */
  ticket: string
}

/**
 * Ask the host for the paths of files to attach.
 *
 * `null` outside Tauri, where there is no picker and no filesystem to name: the
 * caller falls back to the browser's own file input, which can read a file's
 * bytes but never learn where it came from.
 *
 * An empty array is a cancellation — the picker opened and nothing was chosen —
 * and is not a failure. A file the host cannot carry faithfully rejects with
 * `attachments::FileNotAttached` rather than arriving renamed or quietly
 * missing from the array: a path that is not valid UTF-8 (`path-not-text`),
 * something that is not an ordinary file such as a directory or a named pipe
 * (`not-a-regular-file`), or a disk that never answered (`filesystem-stalled`).
 * One unusable file refuses the whole selection.
 *
 * Every file comes back with a {@link ChosenFile.ticket}. Keep it: it is the
 * only way to read that file's bytes, and it is good once.
 * `requestId` is minted and registered by the panel before this call so the
 * separate readiness events keep the same destination even when pickers
 * overlap.
 */
export type PickerRequestId = `p-${string}`

export async function chooseAttachmentFiles(
  requestId: PickerRequestId,
): Promise<ChosenFile[] | null> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<ChosenFile[]>("choose_attachment_files", { requestId })
}

/**
 * The folder a new channel's agents work in, chosen in the system's picker;
 * `null` when the person cancelled, or outside Tauri. Only a choice: the
 * gateway checks the folder again when the channel is made.
 */
export async function chooseChannelFolder(): Promise<string | null> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<string | null>("choose_channel_folder")
}

/**
 * Files, or folders, to attach to a new channel, chosen in the system's
 * picker; empty when the person cancelled, or outside Tauri. One kind at a
 * time: not every system's picker chooses both at once.
 */
export async function chooseChannelResources(
  kind: "files" | "folders",
): Promise<string[]> {
  if (!inTauri) return []
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<string[]>("choose_channel_resources", { folders: kind === "folders" })
}

export async function chooseAgentProgram(): Promise<string | null> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<string | null>("choose_agent_program")
}

/** A file or folder dragged onto the desktop window, as the host names it. */
export interface DroppedPath {
  path: string
  kind: "file" | "folder"
}

/**
 * Be told of files and folders dragged onto the desktop window: `dragging`
 * while a drag carrying paths is over it, `began` the moment a drop lands
 * (named), and `dropped` with the paths it let go of, under the same name,
 * once the host has looked at them (which can be a couple of seconds later). The window receives no drop events of its own (the webview's drag and
 * drop belongs to the host), and a DOM `File` names no path, so this is the
 * only way the page learns where a dropped file is. Only paths, like the
 * channel pickers': the gateway checks each again before using it.
 */
export async function onPathsDragged(handlers: {
  dragging: (over: boolean) => void
  began: (drop: string) => void
  dropped: (drop: string, paths: DroppedPath[], unread: number) => void
}): Promise<() => void> {
  if (!inTauri) return () => {}
  const { listen } = await import("@tauri-apps/api/event")
  const stops = await Promise.all([
    listen<{ dragging: boolean }>(HOST_EVENTS.pathsDragging, ({ payload }) =>
      handlers.dragging(payload.dragging),
    ),
    listen<{ drop: string }>(HOST_EVENTS.pathsDropBegan, ({ payload }) =>
      handlers.began(payload.drop),
    ),
    listen<{ drop: string; paths: DroppedPath[]; unread: number }>(
      HOST_EVENTS.pathsDropped,
      ({ payload }) => handlers.dropped(payload.drop, payload.paths, payload.unread),
    ),
  ])
  return () => stops.forEach((stop) => stop())
}

/**
 * Opens the local gateway's `config.json` in the person's text editor. The
 * host names the file from its own service namespace; nothing here names a
 * path. Rejects with the host's sentence when it can't, and outside Tauri.
 */
export async function openGatewayConfig(): Promise<void> {
  if (!inTauri) throw new Error("This window has no app to open the file with.")
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("open_gateway_config")
}

/** The person's home folder, to write paths under it from `~`; `null` outside Tauri. */
export async function homeFolder(): Promise<string | null> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<string | null>("home_folder")
}

/**
 * What a drag put on the panel, as the host describes it.
 *
 * A drag carries one of the two: `files` for a drag of files, `text` for a
 * drag of anything else. `refused` says why there is neither.
 */
export interface DroppedOnPanel {
  /**
   * Which drop this is — the same name {@link onAttachmentBatch} reported
   * the moment it landed, and the only link back to the conversation the
   * gesture happened over. The files can be three quarters of a minute behind
   * the drop, by which time the open tab may be a different one.
   */
  batch: string
  /**
   * Files, in the order the operating system gave them, each already described
   * and ticketed exactly as {@link chooseAttachmentFiles} describes a picked
   * one — so a dragged file and a picked file are the same thing by the time
   * the panel sees them, which is the whole product rule.
   */
  files: ChosenFile[]
  /**
   * What a drag of text or of a web-page image carried, under the names
   * `DataTransfer` uses, so the panel's existing readers take it unchanged.
   */
  text: { plain: string; uriList: string; html: string }
  /**
   * Why nothing was attached, in `attachments::FileNotAttached`'s own shape. A
   * drop is refused whole or not at all.
   *
   * `unknown` on purpose: the panel reads it with `pickerRefusal`, which is
   * the one place that knows the host's reason names, and which takes whatever
   * arrives rather than trusting a second copy of that vocabulary to have
   * stayed in step. The same value reaches it here as a payload and from the
   * picker as a rejection.
   */
  refused: unknown
}

/**
 * Be told when something is dropped on the panel.
 *
 * **The page no longer receives drops of its own.** `dragDropEnabled` is on,
 * which is the only way a dropped file's path can be known at all, and it costs
 * the webview every HTML5 drag event — not only the ones carrying files. So
 * this is the sole source of drops, and everything that used to arrive through
 * `DataTransfer` arrives here instead.
 *
 * **The page is never asked to name a path.** The host describes the dropped
 * paths itself and mints their tickets, so a dropped file reaches the page in
 * the same shape a picked one does and the page still cannot ask the host to
 * open something nobody dropped.
 */
export async function onAttachmentDropped(
  handler: (dropped: DroppedOnPanel) => void,
): Promise<() => void> {
  if (!inTauri) return () => {}
  const { listen } = await import("@tauri-apps/api/event")
  return listen<DroppedOnPanel>(HOST_EVENTS.attachmentDropped, ({ payload }) =>
    handler(payload),
  )
}

/**
 * Be told while a chosen file is being made readable.
 *
 * A file a cloud service is keeping is not on this disk, and the host asks for
 * it rather than refusing — which can take up to forty-five seconds. The answer
 * arrives at the end of that, so without this the panel would say nothing at
 * all while it happened, and silence reads as broken.
 *
 * `id` is the identity and `name` is only a label. Two folders can each hold a
 * `report.pdf`, and a panel keyed on the name kept one entry for both: the
 * first to settle took the other's tile away and let the draft be sent while
 * the second was still being fetched. The host derives each file identity from
 * its batch and file index. Drops carry a host-minted batch; picks carry the
 * request ID the panel registered before opening the chooser. That correlation
 * keeps the tile with its gesture's destination while the host waits.
 *
 * `readying` false means that file has stopped waiting — it arrived, or it will
 * not — and the tile goes either way.
 *
 * Mechanism-free on purpose. This says a file needs a moment and never what is
 * being done about it, so the panel's sentence stays true if a handler that is
 * not iCloud ever answers.
 */
export async function onAttachmentReadying(
  handler: (file: { id: string; name: string; readying: boolean }) => void,
): Promise<() => void> {
  if (!inTauri) return () => {}
  const { listen } = await import("@tauri-apps/api/event")
  return listen<{ id: string; name: string; readying: boolean }>(
    HOST_EVENTS.attachmentReadying,
    ({ payload }) => handler(payload),
  )
}

/**
 * Be told while a drag is over the panel, and nothing else.
 *
 * The page receives no drag events of its own any more, so without this the
 * drop target could not be drawn at all: the panel would take a dropped file
 * perfectly well while giving no sign beforehand that it would.
 *
 * Naming the drop rode along here for a while. It made one event two facts
 * with two audiences, and left the picker — which never drags — no way to say
 * the same thing, so every `+` selection went on guessing its draft. That is
 * {@link onAttachmentBatch} now, for both gestures.
 */
export async function onAttachmentDragging(
  handler: (dragging: boolean) => void,
): Promise<() => void> {
  if (!inTauri) return () => {}
  const { listen } = await import("@tauri-apps/api/event")
  return listen<{ dragging: boolean }>(HOST_EVENTS.attachmentDragging, ({ payload }) =>
    handler(payload.dragging),
  )
}

/**
 * Be told that an attach has begun, what it is called, and which gesture it was.
 *
 * A file drop registers its destination on this announcement, before the host
 * reads its files. A picked selection carries the request ID already registered
 * by {@link chooseAttachmentFiles}'s caller, so this event correlates with that
 * existing operation. Neither route reconstructs a destination from a late file
 * result or relies on the picker keeping the page modal.
 */
export async function onAttachmentBatch(
  handler: (batch: string, gesture: "picked" | "dropped") => void,
): Promise<() => void> {
  if (!inTauri) return () => {}
  const { listen } = await import("@tauri-apps/api/event")
  return listen<{ batch: string; gesture: "picked" | "dropped" }>(
    HOST_EVENTS.attachmentBatch,
    ({ payload }) => handler(payload.batch, payload.gesture),
  )
}

/**
 * Read the bytes of a file the picker already handed back.
 *
 * What happens to an attached file is decided by its type, not by how it was
 * attached: an image is uploaded and normalised wherever it came from, so one
 * chosen through the host picker still needs its bytes, and the filesystem is
 * the host's to read.
 *
 * **Takes the `ticket` from {@link ChosenFile}, never a path.** The host holds
 * the paths it minted tickets for and resolves the ticket itself, so this page
 * cannot name a file the host did not already agree to remember. A ticket is
 * good exactly once: presenting it again rejects with `ticket-already-used`,
 * one the host has no record of rejects with `ticket-unknown`, and one left
 * unread for ten minutes rejects with `ticket-expired`. All three are refusals
 * about the ticket and say nothing about any file — picking the file again is
 * the way out of the last two.
 *
 * `null` outside Tauri, where there is nothing to read a file with — the caller
 * there already has the bytes from the browser's own file input.
 *
 * This is deliberately a second read of that file, taken however long after the
 * choice the person spent composing. It may have been moved, replaced,
 * truncated or deleted in between, so the rejection is a typed
 * `attachments::FileNotAttached` — `file-unreadable` for a file that will not
 * read, `file-too-large` for one past what the panel will hold,
 * `not-a-regular-file` for a path that has become a directory or a pipe, and
 * `filesystem-stalled` for a disk that stopped answering — rather than an
 * assumption that a file once chosen still opens.
 *
 * An `ArrayBuffer` rather than an array of numbers: the host answers with
 * `tauri::ipc::Response`, which crosses as binary.
 */
export async function readAttachmentBytes(ticket: string): Promise<ArrayBuffer | null> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<ArrayBuffer>("read_attachment_bytes", { ticket })
}

/**
 * The request header that names the save a part belongs to. Matches
 * `saving::TOKEN_HEADER`.
 */
export const SAVE_TOKEN_HEADER = "x-nessa-save-token"

/**
 * The most one part of a save carries, in bytes. Matches
 * `saving::rule::LARGEST_PART_BYTES`: the host refuses a larger one.
 */
export const SAVE_PART_BYTES = 1024 * 1024

/** Why the host saved nothing. Matches `saving::rule::NotSavedReason`. */
export type NotSavedReason =
  "too-large" | "malformed" | "no-dialog" | "not-open" | "not-written"

/** The host saved nothing, and why. Matches `saving::rule::FileNotSaved`. */
export interface FileNotSaved {
  reason: NotSavedReason
  /** The host's own words, for the diagnostics rather than the screen. */
  detail: string
}

/** What beginning a save came to. Matches `saving::rule::Begun`. */
type SaveBegun = { state: "open"; token: string } | { state: "cancelled" }

/**
 * `text` with each lone surrogate replaced by U+FFFD, as
 * `String.prototype.toWellFormed` does — which the host's JSON reader needs,
 * and which neither this build's library target nor every webview it runs in
 * has.
 */
function wellFormed(text: string): string {
  return text.replace(
    /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g,
    "\uFFFD",
  )
}

/**
 * Save `bytes` as a file the person chooses, suggesting `name`.
 *
 * In the desktop app the host puts its own save dialog on screen
 * (`save_file_begin`), and the bytes follow in parts of at most
 * {@link SAVE_PART_BYTES} (`save_file_part`), one after another, which the
 * host writes beside the chosen place and moves into it once whole
 * (`save_file_finish`). Any part that fails gives the save up
 * (`save_file_abort`), so nothing half-written is left. The webview downloads
 * nothing, and no `<a download>` or `blob:` link is ever followed, which the
 * host's link policy refuses (`src-tauri/src/links.rs`). The host cleans the
 * name before suggesting it. In a plain browser the page downloads them
 * itself (`saveInPage`).
 *
 * Resolves `cancelled` when the person closed the dialog without choosing,
 * which is not a failure. Rejects with {@link FileNotSaved} when nothing was
 * saved for any other reason.
 */
export async function saveFile(
  bytes: Blob,
  name: string,
): Promise<"saved" | "cancelled"> {
  if (!inTauri) return saveInPage(bytes, name)
  const { invoke } = await import("@tauri-apps/api/core")
  const begun = await invoke<SaveBegun>("save_file_begin", { name: wellFormed(name) })
  if (begun.state === "cancelled") return "cancelled"
  const { token } = begun
  try {
    for (let offset = 0; offset < bytes.size; offset += SAVE_PART_BYTES) {
      const part = bytes.slice(offset, offset + SAVE_PART_BYTES)
      await invoke("save_file_part", new Uint8Array(await part.arrayBuffer()), {
        headers: { [SAVE_TOKEN_HEADER]: token },
      })
    }
    await invoke("save_file_finish", { token })
    return "saved"
  } catch (error) {
    // What the host had written goes; the save's own refusal is the answer.
    await invoke("save_file_abort", { token }).catch(() => {})
    throw error
  }
}

/** Why a clicked link did nothing. Matches `host::NotOpened`. */
export type NotOpenedReason = "refused" | "opener-failed"

/** Which link did nothing, and why. Matches `host::LinkNotOpened`. */
export interface LinkNotOpened {
  url: string
  reason: NotOpenedReason
  /** The opener's own error, for the diagnostics rather than the screen. */
  detail: string | null
}

/**
 * Subscribes to a clicked link that did not open.
 *
 * Links leave the app rather than navigating this window, which has no address
 * bar to get back from. When one goes nowhere — a scheme the host refuses, or a
 * browser it could not start — the click is otherwise indistinguishable from a
 * dead page, so the host says so and the panel puts it on screen.
 */
export async function onLinkNotOpened(handler: (link: LinkNotOpened) => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<LinkNotOpened>(HOST_EVENTS.linkNotOpened, ({ payload }) =>
    handler(payload),
  )
}

/**
 * Whether the system lets the host show review notices. The tags are
 * `AccessWire` in `src-tauri/src/review_notices/infrastructure/commands.rs`;
 * a Rust test fails if the two lists differ.
 */
export const NOTICE_ACCESS = ["unsupported", "not-asked", "allowed", "denied"] as const
export type NoticeAccess = (typeof NOTICE_ACCESS)[number]

export interface NoticeReview {
  readonly conversationId: string
  readonly executionId: string
  readonly permissionId: string
}

const noticeAccess = (value: unknown): NoticeAccess =>
  NOTICE_ACCESS.find((tag) => tag === value) ?? "unsupported"

/** Whether the system lets the host show review notices. A browser has no host. */
export async function reviewNoticeAccess(): Promise<NoticeAccess> {
  if (!inTauri) return "unsupported"
  const { invoke } = await import("@tauri-apps/api/core")
  return noticeAccess(await invoke("review_notice_access"))
}

/** Ask the person, through the system, to allow review notices. */
export async function askReviewNoticeAccess(): Promise<NoticeAccess> {
  if (!inTauri) return "unsupported"
  const { invoke } = await import("@tauri-apps/api/core")
  return noticeAccess(await invoke("review_notice_ask"))
}

/** A waiting review's notice: which review, and what it says. */
export interface ReviewNoticeText extends NoticeReview {
  readonly title: string
  readonly body: string
}

/**
 * Make the system's notices the ones for `reviews`, the whole set still
 * waiting. The host posts what arrived and takes back what left, so the
 * empty set takes every notice back.
 */
export async function syncReviewNotices(
  reviews: readonly ReviewNoticeText[],
): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("review_notice_sync", {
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

/**
 * Subscribes to a review notice the person opened. The host has already
 * brought this window forward; the payload is the conversation to open.
 */
export async function onReviewNoticeOpened(handler: (conversationId: string) => void) {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<unknown>(HOST_EVENTS.reviewNoticeOpened, ({ payload }) => {
    if (typeof payload === "string" && payload.length > 0) handler(payload)
  })
}

/*
 * The call pill (`src-tauri/src/call_pill.rs`): a small window that floats
 * over everything while a voice call is open and its composer is not in
 * view (the desktop window is not in front, or shows other chats). The host carries the call's picture from the desktop window to
 * it and its presses back. A plain browser has no second window to float,
 * so there the pill is never shown.
 */

/**
 * Says what the desktop window's call looks like now, null when no call is
 * open, and whether a pane shows the chat it talks to. The host shows the
 * pill while there is a call and its composer is not in view: this window is
 * not in front, or no pane shows that chat. Desktop window only.
 */
export async function setCallPill(
  picture: CallPicture | null,
  chatShown: boolean,
): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("call_pill_set", { call: picture, chatShown })
}

/** Subscribes the desktop window to presses on the pill. */
export async function onCallPillPress(
  handler: (press: CallPress) => void,
): Promise<() => void> {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<unknown>(
    HOST_EVENTS.callPillPress,
    ({ payload }) => {
      const press = parseCallPress(payload)
      if (press) handler(press)
    },
    // Only what the host sends this window: not every page hears a press.
    { target: { kind: "WebviewWindow", label: "desktop" } },
  )
}

/**
 * Subscribes the pill to its call's picture, starting with the one that
 * stands now; null is no call. Listening comes first, so a change between
 * the two cannot be lost, and a newer picture is never replaced by the read.
 */
export async function onCallPillPicture(
  handler: (picture: CallPicture | null) => void,
): Promise<() => void> {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  const { invoke } = await import("@tauri-apps/api/core")
  let heard = false
  const stop = await listen<unknown>(
    HOST_EVENTS.callPillPicture,
    ({ payload }) => {
      heard = true
      handler(parseCallPicture(payload))
    },
    // Only what the host sends the pill: a chat's title is no other page's.
    { target: { kind: "WebviewWindow", label: "call" } },
  )
  const now = parseCallPicture(await invoke<unknown>("call_pill_read"))
  if (!heard) handler(now)
  return stop
}

/** Hands a press on the pill to the window that holds the call. Pill only. */
export async function pressCallPill(press: CallPress): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("call_pill_press", { press })
}

/** Moves the pill with the drag that began on it. Pill only. */
export async function dragCallPill(): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("call_pill_drag")
}

export { inTauri }

/**
 * Which surface this window was opened to paint.
 *
 * The desktop host opens setup in its own window pointed at the same bundle
 * with `?surface=setup`, so the query is the window's identity as far as the
 * shell is concerned. A plain browser has no second window and always paints
 * the panel.
 */
export function windowSurface(): "panel" | "setup" {
  if (typeof window === "undefined") return "panel"
  return new URLSearchParams(window.location.search).get("surface") === "setup"
    ? "setup"
    : "panel"
}

/**
 * What handing off from setup to the panel actually did.
 *
 * Outcomes rather than a rejection, because the caller has to act on all of
 * them and only one is a panel fault: a browser has no second window, and a
 * setup window that is still on screen — whether because the panel never came
 * up or because the window itself would not go — must not sit there empty.
 *
 * The last two are deliberately distinct. They put different things on screen
 * and offer different ways out, and collapsing them told people the panel was
 * unavailable while it stood open behind the sentence saying so.
 */
export type SetupHandoff =
  /** The panel is up and this window is closing. */
  | { outcome: "handed-over" }
  /** No second window exists; the caller renders the panel in place. */
  | { outcome: "no-native-host" }
  /** The panel did not come up. This window is still on screen. */
  | { outcome: "panel-unavailable"; cause: unknown }
  /**
   * The panel is up and setup is over, but this machine did not write it down.
   * The host deliberately leaves this window open for it: the write carries the
   * completion flag and the chosen agent in one update, so losing it loses the
   * choice too, and every conversation of this launch would run on the
   * gateway's default while the screen said the handoff worked.
   */
  | { outcome: "setup-not-recorded"; cause: unknown }
  /** The panel is up; this window is the only thing that did not go. */
  | { outcome: "setup-close-failed"; panelShown: true; cause: unknown }

/**
 * What closing this window did.
 *
 * Three outcomes rather than a rejection, for the same reason the handoff has
 * them: a browser tab has no window of its own to close, and a close that the
 * window system refuses is something the surface has to keep a screen up about
 * rather than crash on.
 */
export type SetupWindowClose =
  /** The window is closing. */
  | { outcome: "closed" }
  /** There is no host window here; nothing was closed. */
  | { outcome: "no-native-host" }
  /** The window is still on screen, and why. */
  | { outcome: "close-failed"; cause: unknown }

/**
 * Close the window this page is painted in.
 *
 * The recovery screen's way out, and only that. The handoff closes this window
 * on the host, in order and after the completion write (`finishSetupWindow`);
 * this is what the setup surface offers when the handoff left the window on
 * screen and it would otherwise sit there for good.
 */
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

/** `panel::SetupHandoff`, as the host serializes it. */
interface NativeSetupHandoff {
  setupClosed: boolean
  closeError: string | null
  recordError: string | null
}

/**
 * Hand off from setup to the panel.
 *
 * One call, because the sequence behind it — show the panel, record that setup
 * finished, close this window — has to survive this window. Running it from
 * here meant the completion write was issued by a webview that had already
 * awaited its own destruction, so a teardown that got there first left
 * `onboarding.completed` unset on a machine somebody had just set up. The order
 * now lives in `panel::finish_setup`, in the process that outlives the window.
 *
 * `completed` is how setup ended: a finish, or somebody leaving. Only a finish
 * is written off for good, which is the host's rule to apply — this carries the
 * fact, not the decision. `agent` is what was chosen, recorded with it, because
 * the panel is a different window and cannot be handed anything this one knows.
 *
 * Outside Tauri there is no second window, so this is a no-op and the caller
 * simply carries on rendering the panel in place.
 *
 * In the ordinary case this promise never settles: the window it was called
 * from is gone before the answer gets back. Everything that had to happen has
 * happened by then.
 */
export async function finishSetupWindow(
  completed: boolean,
  agent?: string,
): Promise<SetupHandoff> {
  if (!inTauri) return { outcome: "no-native-host" }
  const { invoke } = await import("@tauri-apps/api/core")
  let handoff: NativeSetupHandoff
  try {
    handoff = await invoke<NativeSetupHandoff>("finish_setup", {
      completed,
      agent: agent ?? null,
    })
  } catch (cause) {
    // The one step that abandons the handoff. Nothing was written and this
    // window is still on screen, which is what the surface has to say.
    return { outcome: "panel-unavailable", cause }
  }
  // Not survivable in the way this used to claim. The host writes the
  // completion and the agent in one update, so a failure loses both:
  // `chosen_agent` then truthfully says nobody chose, the panel rightly
  // declines to remember that, and every conversation of this launch runs on
  // the gateway's default — the same failure the in-place handover exists to
  // prevent, reached by a different road. The host leaves this window up for
  // it, and the surface offers the write again.
  if (handoff.recordError) {
    return { outcome: "setup-not-recorded", cause: handoff.recordError }
  }
  // The panel is up. A window that will not close is not a panel failure and is
  // no longer reported as one — the surface says what actually happened and
  // offers a close rather than another handoff.
  if (!handoff.setupClosed) {
    return { outcome: "setup-close-failed", panelShown: true, cause: handoff.closeError }
  }
  return { outcome: "handed-over" }
}

/**
 * Where the menu bar icon is, in this page's CSS pixels.
 *
 * The finished setup window flies into it. Undefined when there is nothing to
 * aim at: no native host, no tray, or a system that does not say where its tray
 * items are. The caller then picks a corner, so a failed ask is never an error.
 */
export async function setupTrayPoint(): Promise<{ x: number; y: number } | undefined> {
  if (!inTauri) return undefined
  try {
    const { invoke } = await import("@tauri-apps/api/core")
    return (
      (await invoke<{ x: number; y: number } | null>("setup_tray_point")) ?? undefined
    )
  } catch {
    return undefined
  }
}

/**
 * Write setup off again, after a handoff whose write the host refused.
 *
 * The panel is already up, so this asks for the write and the close alone.
 * Asking for the whole handoff again would summon a panel that is on screen,
 * which re-anchors and refits a window somebody may have moved to.
 *
 * The agent travels again because nothing was recorded for the host to read it
 * back from, and this window still has the choice setup finished on.
 */
export async function retrySetupRecord(agent?: string): Promise<SetupHandoff> {
  if (!inTauri) return { outcome: "no-native-host" }
  const { invoke } = await import("@tauri-apps/api/core")
  let handoff: NativeSetupHandoff
  try {
    handoff = await invoke<NativeSetupHandoff>("retry_setup_record", {
      agent: agent ?? null,
    })
  } catch (cause) {
    // The host could not be asked at all. Nothing was written, and the screen
    // that asked is still the right one: it offers this again.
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

/**
 * Show the setup window, once its page has rendered.
 *
 * It is created hidden: a window is on screen the moment it exists, and a
 * webview has painted nothing the moment it is created, so a window visible
 * from the start shows whatever the window server has for it until the first
 * frame lands — a flash at exactly the point the opening begins from darkness.
 *
 * Rendered, not painted. A hidden window is never drawn, so its page cannot
 * wait for a frame to arrive before asking for this — see
 * `onboarding/ui/setup-gate.tsx`, whose effect asks directly rather than waiting.
 */
export async function revealSetupWindow() {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("reveal_setup_window")
}

/**
 * Shows first-run setup again, from its first step, for somebody who asked to
 * see it from Settings.
 *
 * A replay, not a restart: what setup recorded stays recorded, so leaving
 * part-way changes nothing and only finishing writes a choice again. A browser
 * has no setup window to open; Settings only offers this with a native host.
 */
export async function replayOnboarding(): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("replay_onboarding")
}

/**
 * Subscribes to setup recording a finish, which may have chosen another agent:
 * a replay from Settings finishes while this window is running.
 */
export async function onSetupRecorded(handler: () => void) {
  if (!inTauri) return () => undefined
  // Never rejects: composition starts this and does not wait for it, and a
  // host that cannot be listened to costs the replay's new agent until the
  // next launch, not the window.
  try {
    const { listen } = await import("@tauri-apps/api/event")
    return await listen(HOST_EVENTS.setupRecorded, () => handler())
  } catch (cause) {
    console.warn("[nessa] could not listen for setup being recorded", cause)
    return () => undefined
  }
}

/**
 * What the host has to say about the agent first-run setup chose.
 *
 * `"unavailable"` is kept apart from `"none"` on purpose. Both leave this
 * conversation on the gateway's own default, but only one of them is an answer:
 * a host that could not be asked may answer perfectly well a moment later, and
 * treating that as "nobody chose" is how a saved choice gets dropped for good.
 */
export type ChosenAgent =
  /** Setup recorded this agent, and every conversation should run on it. */
  | { outcome: "chosen"; agent: string }
  /** Nobody has chosen: a first run still in progress, a setup that was left,
   *  or a browser with no host to ask. */
  | { outcome: "none" }
  /** The host could not be asked. Not an answer, and not one to remember. */
  | { outcome: "unavailable" }

/**
 * The agent first-run setup chose, as the host recorded it.
 *
 * Read rather than remembered: setup runs in its own window, which is gone by
 * the time the panel needs the answer.
 *
 * Never rejects. A host that cannot be read is survivable — the conversation
 * starts on the gateway's default, which is a worse answer and not a broken
 * panel — but it is reported as the failure it is, because a caller that
 * remembers answers must not remember this one.
 */
export async function loadChosenAgent(): Promise<ChosenAgent> {
  if (!inTauri) return { outcome: "none" }
  try {
    // The import is inside the try with the call it makes. Loading the host
    // module is a fetch like any other and can fail on its own; left outside,
    // that failure would come back as a rejection from a function whose whole
    // contract is that it answers.
    const { invoke } = await import("@tauri-apps/api/core")
    const agent = await invoke<string | null>("chosen_agent")
    return agent === null || agent === undefined
      ? { outcome: "none" }
      : { outcome: "chosen", agent }
  } catch (cause) {
    console.warn("[nessa] could not read the agent setup chose", cause)
    return { outcome: "unavailable" }
  }
}

/** Whether this page runs inside the trusted desktop host. */
export function hasNativeHost(): boolean {
  return inTauri
}

/** Load only the bundled chat credential from native private storage. */
export async function loadAssignedSurfaceCredential(
  stage: string,
  url: string,
): Promise<string> {
  if (!inTauri) throw new Error("A native host is required for local credential storage")
  const { invoke } = await import("@tauri-apps/api/core")
  try {
    return await invoke<string>("load_surface_credential", { stage, url })
  } catch (error) {
    throw invokeFailure(error, "Could not load the desktop gateway credential.")
  }
}

/** Resolve the private endpoint publication through the native host. */
export async function loadAssignedGatewayEndpoint(
  stage: string,
): Promise<string | undefined> {
  if (!inTauri) return undefined
  const { invoke } = await import("@tauri-apps/api/core")
  try {
    return (await invoke<string | null>("load_gateway_endpoint", { stage })) ?? undefined
  } catch (error) {
    throw invokeFailure(error, "Could not verify the desktop gateway endpoint.")
  }
}

/**
 * A command rejection as an Error the page can branch on.
 *
 * A startup refusal is the host's typed payload. An Error is kept. A string,
 * or an object whose `message` is text, is that text. Anything else stays
 * off the page: the fallback names the command, not the payload.
 */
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

/** Opens the provider CLI login; launch acknowledgement is not authentication. */
export async function signInToProvider(
  provider: SignInAgent,
  command: SignInCommand,
): Promise<void> {
  if (!inTauri) throw new Error("Provider sign-in requires the native desktop host.")
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("sign_in_to_provider", { provider, command })
}

/** Native composition owns login availability; unreachable hosts offer no action. */
export async function providerLoginAvailable(): Promise<boolean> {
  if (!inTauri) return false
  try {
    const { invoke } = await import("@tauri-apps/api/core")
    return await invoke<boolean>("provider_login_available")
  } catch {
    return false
  }
}

/** Writes only in response to a person's Copy action. */
export async function writeClipboardText(text: string): Promise<void> {
  if (inTauri) {
    const { writeText } = await import("@tauri-apps/plugin-clipboard-manager")
    await writeText(text)
    return
  }
  if (!navigator.clipboard?.writeText) throw new Error("Clipboard is unavailable.")
  await navigator.clipboard.writeText(text)
}

/** Transient local-vault input; the native host retains one app-owned connection.
 * Browser composition uses the gateway adapter instead of invoking this seam. */
export async function vaultCommand(request: {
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
  /** Setup and unlock: keep the accepted passphrase for Touch ID. */
  remember?: boolean
}): Promise<unknown> {
  if (!inTauri) return undefined
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("vault_command", { request })
}

/** Touch ID unlock of the same vault. `unlock` shows the system prompt and
 * answers as `vaultCommand` does; the passphrase never reaches the window. */
export async function vaultBiometrics(request: {
  operation: "status" | "unlock" | "forget"
}): Promise<unknown> {
  if (!inTauri) return undefined
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("vault_biometrics", { request })
}

export type PersonKeyRequest =
  | { operation: "read"; gateway: string }
  | { operation: "keep"; gateway: string; key: string }
  | { operation: "forget"; gateway: string }

export async function personKey(request: PersonKeyRequest): Promise<unknown> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("person_key", { request })
}

/* ——— Installed apps ——— */

/** A verified package as the host is handed it and hands it back. */
export interface HostAppPackage {
  readonly manifest: string
  readonly assets: readonly { readonly path: string; readonly bytes: string }[]
}

/** Whether this host can install apps: the desktop app, not a browser. */
export function canInstallApps(): boolean {
  return inTauri
}

export async function chooseAppFolder(): Promise<HostAppPackage | null> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<HostAppPackage | null>("installed_app_from_folder")
}

export async function acceptAppSetup(
  review: { readonly pluginId: string; readonly digest: string },
  pkg: HostAppPackage,
  accepted: readonly string[],
): Promise<void> {
  if (!inTauri) throw new Error("Apps install only in the desktop app")
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("installed_app_accept", {
    appId: review.pluginId,
    package: pkg,
    digest: review.digest,
    accepted,
  })
}

/**
 * Writes `appId`'s launcher, so it is an app of its own in Applications or the
 * menu. The host verifies `pkg` again and refuses one whose digest is not
 * `digest`. Only the desktop window may ask.
 */
export async function placeInstalledApp(
  appId: string,
  pkg: HostAppPackage,
  digest: string,
): Promise<void> {
  if (!inTauri) throw new Error("Apps install only in the desktop app")
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("installed_app_place", { appId, package: pkg, digest })
}

/**
 * Opens `appId` as an app of its own, or brings it forward, placing its
 * launcher first as `placeInstalledApp` does. Only the desktop window may ask.
 */
export async function openInstalledApp(
  appId: string,
  pkg: HostAppPackage,
  digest: string,
): Promise<void> {
  if (!inTauri) throw new Error("Apps open only in the desktop app")
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("installed_app_open", { appId, package: pkg, digest })
}

/**
 * Hands a dynamic app the credential the gateway issued it: the host keeps
 * it in the app's launcher, readable only by this user, for its server to
 * sign in with. Only the desktop window may ask.
 */
export async function handInstalledAppCredential(
  appId: string,
  credential: string,
  expiresAt: number | undefined,
): Promise<void> {
  if (!inTauri) throw new Error("Apps install only in the desktop app")
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("installed_app_credential", {
    appId,
    credential,
    expiresAt: expiresAt ?? null,
  })
}

/** Ends `appId`, if it is running. Only the desktop window may ask. */
export async function stopInstalledApp(appId: string): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("installed_app_stop", { appId })
}

/** Removes `appId`'s launcher once it has stopped. Only the desktop window may ask. */
export async function removeInstalledApp(appId: string): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("installed_app_remove", { appId })
}

/**
 * Stops and removes every launcher whose app is not in `appIds`, the
 * gateway's list read after the last change, so an uninstall that failed
 * halfway or one made from another client leaves no app behind. Answers the
 * apps removed. Only the desktop window may ask.
 */
export async function keepOnlyInstalledApps(
  appIds: readonly string[],
): Promise<readonly string[]> {
  if (!inTauri) return []
  const { invoke } = await import("@tauri-apps/api/core")
  const answer = await invoke<unknown>("installed_app_keep_only", { appIds })
  return Array.isArray(answer) && answer.every((id) => typeof id === "string")
    ? (answer as string[])
    : []
}

/** The apps running now, by id. */
export async function runningInstalledApps(): Promise<readonly string[]> {
  if (!inTauri) return []
  const { invoke } = await import("@tauri-apps/api/core")
  const answer = await invoke<unknown>("installed_app_running")
  return Array.isArray(answer) && answer.every((id) => typeof id === "string")
    ? (answer as string[])
    : []
}

/** Something an installed app may ask for on this computer. */
export type DesktopGrant = "localCode" | "notifications" | "tray"

/** What an installed app asks for on this computer, and what is granted now. */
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

/**
 * What `appId` asks for on this computer (notifications, a tray item) and
 * what its launcher's grants allow now. Nothing where there is no host.
 */
export async function installedAppGrants(appId: string): Promise<InstalledAppGrants> {
  if (!inTauri) return NO_GRANTS
  const { invoke } = await import("@tauri-apps/api/core")
  return grantsOf(await invoke<unknown>("installed_app_grants", { appId }))
}

/**
 * Grants `appId` one thing it asks for on this computer, or takes it away.
 * Its own host takes back what it had up at once. Answers the grants after.
 */
export async function setInstalledAppGrant(
  appId: string,
  request: DesktopGrant,
  on: boolean,
): Promise<InstalledAppGrants> {
  if (!inTauri) throw new Error("Apps run only in the desktop app")
  const { invoke } = await import("@tauri-apps/api/core")
  return grantsOf(
    await invoke<unknown>("installed_app_set_grant", { appId, request, on }),
  )
}

/** Calls `handler` whenever an app starts or stops. */
export async function onInstalledAppsChanged(handler: () => void): Promise<() => void> {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen(HOST_EVENTS.installedAppsChanged, () => handler(), {
    target: { kind: "WebviewWindow", label: "desktop" },
  })
}

/* ——— A published file in a window of its own ——— */

/**
 * A published file in a window of its own (`output.html`). The window that
 * opens it keeps the file's bytes until the new window asks for them, once,
 * by the token in its address; nothing else can ask, and a reload finds
 * nothing. In the desktop app the two windows speak through the host's
 * events; in a browser, through `postMessage` between same-origin windows.
 */
export interface OutputWindowFile {
  readonly name: string
  readonly mimeType: string
  readonly bytes: Uint8Array<ArrayBuffer>
}

const ASK = "output-window:ask"
const FILE = "output-window:file"
const OPENER = "desktop"
const pending = new Map<string, OutputWindowFile>()
let answering: Promise<void> | undefined

export function outputWindowLabel(token: string): string {
  return `output-${token}`
}

export async function openOutputWindow(file: OutputWindowFile): Promise<void> {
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

/** The trusted desktop toolbar owns the isolated native browser child. */
export type PreviewBounds = { left: number; top: number; width: number; height: number }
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
      code: "needs-macos-14" | "views-open" | "unavailable"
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
    (code === "needs-macos-14" || code === "unavailable" || code === "views-open") &&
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
    const { invoke } = await import("@tauri-apps/api/core")
    return profileAnswer(await invoke("browser_profile", { query })) ?? unreachable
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
  const { listen } = await import("@tauri-apps/api/event")
  return listen<unknown>(HOST_EVENTS.browserPasskey, ({ payload }) => {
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
  const { listen } = await import("@tauri-apps/api/event")
  return listen<unknown>(HOST_EVENTS.browserBlocked, ({ payload }) => {
    const notice = blockedNotice(payload)
    if (notice) handler(notice)
  })
}

export async function listenBrowserPopup(
  handler: (popup: BrowserPopup) => void,
): Promise<() => void> {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<unknown>(HOST_EVENTS.browserPopup, ({ payload }) => {
    const notice = popupNotice(payload)
    if (notice) handler(notice)
  })
}

export async function browserEveryday(query: unknown): Promise<unknown> {
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("browser_everyday", { query })
}

export async function browserDescribe(query: {
  tab: string
  document: string
  request: string
  elements: readonly number[]
}): Promise<unknown> {
  if (!inTauri) return null
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("browser_describe", { query }).catch(() => null)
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
  action:
    | {
        kind: "show"
        url: string
        bounds: PreviewBounds | null
        tab?: string
        private?: boolean
      }
    | {
        kind: "publish"
        scope: string
        tabs: { id: string; title: string; url: string; front: boolean }[]
      }
    | { kind: "adopt"; tab: string }
    | { kind: "yield" }
    | { kind: "navigate"; url: string }
    | { kind: "place"; bounds: PreviewBounds | null }
    | { kind: "snapshot"; full?: boolean }
    | { kind: "zoom"; factor: number }
    | { kind: "popup"; id: number; act: PopupAct }
    | {
        kind: "read" | "glance" | "print" | "reload" | "openInBrowser" | "close"
      },
): Promise<BrowserPage | null> {
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("preview_pane", { key, action })
}

export async function publishBrowserTabs(
  scope: string,
  tabs: { id: string; title: string; url: string; front: boolean; private?: boolean }[],
): Promise<void> {
  if (!inTauri) return
  await previewPane("publish", { kind: "publish", scope, tabs }).catch(() => undefined)
}

/** The desktop receives a gateway ticket only after the conversation admits its port. */
export async function startBrowserForward(
  key: string,
  port: number,
  grant: { endpoint: string; ticket: string },
): Promise<number> {
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("start_forward", { key, port, ...grant })
}

export async function stopBrowserForward(key: string): Promise<void> {
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("stop_forward", { key })
}

export interface MenuShortcut {
  readonly code: string
  readonly key: string
  readonly shift?: boolean
}

/**
 * Bridges native macOS app-menu shortcuts (`⌘T`, `⌘L`, `⌘W`, `⇧⌘B`) into this
 * window's existing `keydown` handlers so there is one shortcut owner even
 * when an embedded browser's native child webview held keyboard focus.
 */
export async function installMenuShortcuts(): Promise<() => void> {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  return listen<unknown>(HOST_EVENTS.menuShortcut, ({ payload }) => {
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
  const { listen } = await import("@tauri-apps/api/event")
  return listen<string>("nessa://preview-closed", (event) => closed(event.payload))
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
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("ssh_forwards_hold", {
    hosts: hosts.map(({ gatewayId, sshAlias, localPort }) => ({
      gatewayId,
      sshAlias,
      localPort,
    })),
  })
}

export async function retrySshForward(gatewayId: string): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("ssh_forward_retry", { gatewayId })
}

export async function onSshForwardChanged(
  changed: (forward: SshForward) => void,
): Promise<() => void> {
  if (!inTauri) return () => {}
  const { listen } = await import("@tauri-apps/api/event")
  return listen<SshForward>("ssh-forward-changed", (event) => changed(event.payload))
}

export async function runSshHost(
  action: "list" | "add" | "update" | "remove",
  alias?: string,
): Promise<Record<string, unknown>> {
  if (!inTauri) throw new Error("Adding SSH hosts needs the Nessa app.")
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("ssh_host_run", { action, alias: alias ?? null })
}

export async function openSshHost(alias: string): Promise<void> {
  if (!inTauri) throw new Error("Opening an SSH host in a browser needs the Nessa app.")
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke("ssh_host_open", { alias })
}

export async function permissionGrantStatus(
  permission: Permission,
): Promise<GrantStatus> {
  if (!inTauri) return "not-applicable"
  const { invoke } = await import("@tauri-apps/api/core")
  return parseGrantStatus(
    await invoke<unknown>("permission_grant_status", { permission }),
  )
}

export async function openPermissionGrant(permission: Permission): Promise<GrantStatus> {
  if (!inTauri) return "not-applicable"
  const { invoke } = await import("@tauri-apps/api/core")
  return parseGrantStatus(await invoke<unknown>("permission_grant_open", { permission }))
}

export async function closePermissionGrant(): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("permission_grant_close")
}

export async function dragPermissionGuide(
  picture: GuideDragPicture | null,
): Promise<DragFailure | null> {
  if (!inTauri) return "not-applicable"
  const { invoke } = await import("@tauri-apps/api/core")
  try {
    await invoke("permission_guide_drag", { picture })
    return null
  } catch (refusal: unknown) {
    return parseDragFailure(refusal) ?? "unreadable"
  }
}

export async function onPermissionGuideView(
  handler: (view: GuideView | null) => void,
): Promise<() => void> {
  if (!inTauri) return () => undefined
  const { listen } = await import("@tauri-apps/api/event")
  const { invoke } = await import("@tauri-apps/api/core")
  const deliver = latestViews(handler)
  const stop = await listen<unknown>(HOST_EVENTS.permissionGrantView, ({ payload }) =>
    deliver(payload),
  )
  deliver(await invoke<unknown>("permission_guide_view"))
  return stop
}
