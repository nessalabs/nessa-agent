import type {
  ScreenClicked,
  ScreenClickKind,
  ScreenField,
  ScreenRefusal,
  ShortcutsDocument,
  ScreenDrawing,
  ScreenTrips,
  ScreenMarkKind,
} from "@nessa/client/internal"
import type { ApiKeyAgent } from "../onboarding/application/ports"
import type { SignInCommand } from "../provider-authentication/adapters/gateway-sign-in"
import type { SignInAgent } from "../provider-authentication/model/recovery"
import type {
  GatewayStartup,
  HostStartup,
  InstallSnapshot,
} from "../startup/application/ports"
import type { CallPicture, CallPress } from "./call-pill"
import type { GuideDragPicture, Permission } from "./permission-grant"
import type {
  BrowserPage,
  ChosenFile,
  DesktopGrant,
  Downloaded,
  DroppedOnPanel,
  DroppedPath,
  HostAppPackage,
  HostedRedirectProbeAnswer,
  HostedSignInListener,
  LinkNotOpened,
  NativeSetupHandoff,
  PanelSize,
  PersonKeyRequest,
  PickerRequestId,
  PopupAct,
  PreviewBounds,
  ProfileQuery,
  Release,
  ReviewNoticeText,
  SaveBegun,
  SshForward,
  VaultBiometricsRequest,
  VaultCommandRequest,
  WebviewConsoleEntry,
} from "./window"

export type HostCommandRole = "nessa" | "panel" | "both"

export type PreviewPaneAction =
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
  | { kind: "point"; on: boolean; keep: readonly string[]; taken: string | null }
  | { kind: "zoom"; factor: number }
  | { kind: "popup"; id: number; act: PopupAct }
  | {
      kind: "read" | "glance" | "print" | "reload" | "openInBrowser" | "close"
    }

export interface HostCommands {
  set_frosted: { args: { frosted: boolean }; result: void; role: "both" }
  panel_size: { args: undefined; result: PanelSize; role: "both" }
  flush_compositor: { args: undefined; result: void; role: "both" }
  desktop_zoom: { args: { zoom: number }; result: void; role: "nessa" }
  open_nessa_app: { args: undefined; result: void; role: "panel" }
  panel_use_changed: { args: { inUse: boolean }; result: void; role: "panel" }
  record_window_failure: {
    args: { failure: { message: string; details: string } }
    result: void
    role: "both"
  }
  preview_pane: {
    args: { key: string; action: PreviewPaneAction }
    result: BrowserPage | null
    role: "nessa"
  }
  browser_profile: { args: { query: ProfileQuery }; result: unknown; role: "nessa" }
  browser_everyday: { args: { query: unknown }; result: unknown; role: "nessa" }
  browser_describe: {
    args: {
      query: {
        tab: string
        document: string
        request: string
        elements: readonly number[]
      }
    }
    result: unknown
    role: "nessa"
  }
  start_forward: {
    args: { key: string; port: number; endpoint: string; ticket: string }
    result: number
    role: "nessa"
  }
  stop_forward: { args: { key: string }; result: void; role: "nessa" }
  ssh_forwards_hold: {
    args: { hosts: { gatewayId: string; sshAlias: string; localPort: number }[] }
    result: readonly SshForward[]
    role: "nessa"
  }
  ssh_forward_retry: { args: { gatewayId: string }; result: void; role: "nessa" }
  ssh_host_run: {
    args: { action: "list" | "add" | "update" | "remove"; alias: string | null }
    result: Record<string, unknown>
    role: "nessa"
  }
  ssh_host_open: { args: { alias: string }; result: void; role: "nessa" }
  finish_setup: {
    args: { completed: boolean; agent: string | null }
    result: NativeSetupHandoff
    role: "nessa"
  }
  retry_setup_record: {
    args: { agent: string | null }
    result: NativeSetupHandoff
    role: "nessa"
  }
  chosen_agent: { args: undefined; result: string | null; role: "both" }
  reveal_setup_window: { args: undefined; result: void; role: "nessa" }
  replay_onboarding: { args: undefined; result: void; role: "nessa" }
  setup_tray_point: {
    args: undefined
    result: { x: number; y: number } | null
    role: "nessa"
  }
  save_agent_api_key: {
    args: { agent: ApiKeyAgent; key: string }
    result: unknown
    role: "both"
  }
  sign_in_to_provider: {
    args: { provider: SignInAgent; command: SignInCommand }
    result: void
    role: "both"
  }
  hosted_sign_in_listen: {
    args: undefined
    result: HostedSignInListener
    role: "nessa"
  }
  hosted_sign_in_wait: {
    args: { id: number; state: string }
    result: string
    role: "nessa"
  }
  hosted_sign_in_cancel: { args: { id: number }; result: void; role: "nessa" }
  hosted_sign_in_probe_redirect: {
    args: { url: string }
    result: HostedRedirectProbeAnswer | null
    role: "nessa"
  }
  provider_login_available: { args: undefined; result: boolean; role: "both" }
  gateway_startup: { args: undefined; result: GatewayStartup; role: "both" }
  retry_gateway_startup: { args: undefined; result: void; role: "both" }
  load_surface_credential: {
    args: { stage: string; url: string }
    result: string
    role: "both"
  }
  load_gateway_endpoint: {
    args: { stage: string }
    result: string | null
    role: "both"
  }
  load_shortcuts: { args: undefined; result: ShortcutsDocument | null; role: "both" }
  available_update: { args: undefined; result: Release | null; role: "panel" }
  install_update: { args: { version: string }; result: void; role: "panel" }
  choose_attachment_files: {
    args: { requestId: PickerRequestId }
    result: ChosenFile[]
    role: "both"
  }
  read_attachment_bytes: {
    args: { ticket: string }
    result: ArrayBuffer
    role: "both"
  }
  choose_channel_resources: {
    args: { folders: boolean }
    result: string[]
    role: "nessa"
  }
  choose_agent_program: { args: undefined; result: string | null; role: "nessa" }
  home_folder: { args: undefined; result: string | null; role: "nessa" }
  open_gateway_config: { args: undefined; result: void; role: "nessa" }
  save_file_begin: { args: { name: string }; result: SaveBegun; role: "both" }
  save_file_part: { args: Uint8Array; result: void; role: "both" }
  save_file_finish: { args: { token: string }; result: void; role: "both" }
  save_file_abort: { args: { token: string }; result: void; role: "both" }
  vault_command: {
    args: { request: VaultCommandRequest }
    result: unknown
    role: "both"
  }
  vault_biometrics: {
    args: { request: VaultBiometricsRequest }
    result: unknown
    role: "both"
  }
  person_key: { args: { request: PersonKeyRequest }; result: unknown; role: "both" }
  host_startup: { args: undefined; result: HostStartup; role: "both" }
  copy_nessa_to_applications: {
    args: { expectedRevision: number }
    result: InstallSnapshot | null
    role: "nessa"
  }
  observe_nessa_install: {
    args: { after: number | null }
    result: InstallSnapshot | null
    role: "nessa"
  }
  restart_nessa: { args: undefined; result: void; role: "both" }
  quit_nessa: { args: undefined; result: void; role: "both" }
  linger_status: { args: undefined; result: unknown; role: "nessa" }
  linger_accept: { args: undefined; result: unknown; role: "nessa" }
  permission_grant_status: {
    args: { permission: Permission }
    result: unknown
    role: "both"
  }
  permission_grant_open: {
    args: { permission: Permission }
    result: unknown
    role: "both"
  }
  permission_grant_close: {
    args: { attempt: number | null }
    result: void
    role: "both"
  }
  permission_guide_drag: {
    args: { picture: GuideDragPicture | null }
    result: void
    role: "both"
  }
  permission_guide_view: { args: undefined; result: unknown; role: "both" }
  reveal_panel: { args: undefined; result: void; role: "panel" }
  review_notice_access: { args: undefined; result: unknown; role: "nessa" }
  review_notice_ask: { args: undefined; result: unknown; role: "nessa" }
  review_notice_sync: {
    args: { reviews: ReviewNoticeText[] }
    result: void
    role: "nessa"
  }
  call_pill_set: {
    args: { call: CallPicture | null; chatShown: boolean }
    result: void
    role: "nessa"
  }
  call_pill_read: { args: undefined; result: unknown; role: "nessa" }
  call_pill_press: { args: { press: CallPress }; result: void; role: "nessa" }
  call_pill_drag: { args: undefined; result: void; role: "nessa" }
  ask_keys: { args: undefined; result: string | null; role: "nessa" }
  set_ask_keys: { args: { keys: string }; result: void; role: "nessa" }
  card_text_size: { args: undefined; result: number | null; role: "both" }
  set_card_text_size: { args: { size: number }; result: void; role: "both" }
  ask_said: { args: { id: number; words: string }; result: boolean; role: "panel" }
  ask_bar_done: { args: undefined; result: void; role: "panel" }
  ask_next: { args: undefined; result: HostAsk | null; role: "panel" }
  ask_picture: { args: { id: number }; result: ArrayBuffer; role: "panel" }
  ask_taken: { args: { id: number }; result: void; role: "panel" }
  screen_begin: { args: { ask: number; turn: string }; result: void; role: "panel" }
  screen_open: {
    args: { turn: string }
    result: { app: string; near: HostPoint } | null
    role: "panel"
  }
  screen_look: {
    args: { turn: string; near: HostPoint }
    result: ArrayBuffer
    role: "panel"
  }
  screen_safe: {
    args: { turn: string; near: HostPoint }
    result: { from: HostPoint; to: HostPoint } | null
    role: "panel"
  }
  screen_is_one: {
    args: { one: HostPoint; other: HostPoint }
    result: boolean
    role: "panel"
  }
  screen_carry: { args: { from: string; to: string }; result: void; role: "panel" }
  screen_over: { args: { turn: string }; result: void; role: "panel" }
  screen_read: { args: { turn: string }; result: HostScreenAnswer; role: "panel" }
  screen_type: {
    args: { turn: string; text: string; reading: number; replace?: string }
    result: HostScreenAnswer
    role: "panel"
  }
  panel_watch_begin: { args: undefined; result: PanelHandoff; role: "panel" }
  panel_page_draw: { args: PanelPageDraw; result: void; role: "panel" }
  panel_watch_put_back: { args: { from: number }; result: void; role: "panel" }
  panel_page_gone: {
    args: { from: number; mount: number; number: number }
    result: void
    role: "panel"
  }
  panel_page_keep: {
    args: { from: number; number: number; copy: string }
    result: void
    role: "panel"
  }
  panel_page_answer: {
    args: { from: number; number: number }
    result: void
    role: "panel"
  }
  panel_page_try: { args: { from: number; name: string }; result: void; role: "panel" }
  screen_click: {
    args: {
      turn: string
      ask: { near: HostPoint; at: HostPoint; name: string; kind: ScreenClickKind }
    }
    result: HostClickAnswer
    role: "panel"
  }
  screen_click_ended: { args: { click: number }; result: HostClickEnd; role: "panel" }
  card_click: { args: { number: number; isYes: boolean }; result: void; role: "panel" }
  card_draw: { args: { card: HostCardGiven | null }; result: HostDrawn; role: "panel" }
  card_takes_clicks: { args: undefined; result: boolean; role: "panel" }
  card_now: { args: undefined; result: HostCard | null; role: "panel" }
  card_sized: {
    args: {
      number: number
      sizes: { card: HostSize; labels: readonly (HostSize | null)[] }
    }
    result: HostCardPlace | null
    role: "panel"
  }
  card_close: { args: { number: number }; result: void; role: "panel" }
  card_pick: { args: { number: number; label: string }; result: void; role: "panel" }
  card_copy: { args: { number: number }; result: void; role: "panel" }
  card_keys: { args: { number: number }; result: boolean; role: "panel" }
  card_reply: { args: { number: number; text: string }; result: void; role: "panel" }
  card_guess: { args: { number: number; at: number }; result: void; role: "panel" }
  card_step: {
    args: { number: number; to: "next" | "back" }
    result: void
    role: "panel"
  }
  ask_panel_open: { args: undefined; result: boolean; role: "panel" }
  ask_not_sent: { args: undefined; result: void; role: "panel" }
  speech_model_read: { args: undefined; result: unknown; role: "both" }
  speech_model_get: { args: undefined; result: unknown; role: "both" }
  speech_model_cancel: { args: undefined; result: void; role: "both" }
  speech_open: { args: { token: string }; result: void; role: "both" }
  speech_hear: { args: Uint8Array; result: unknown; role: "both" }
  speech_finish: { args: Uint8Array; result: unknown; role: "both" }
  speech_stop: { args: { token: string }; result: void; role: "both" }
  installed_app_from_folder: {
    args: undefined
    result: HostAppPackage | null
    role: "nessa"
  }
  installed_app_accept: {
    args: {
      appId: string
      package: HostAppPackage
      digest: string
      accepted: readonly string[]
    }
    result: void
    role: "nessa"
  }
  installed_app_place: {
    args: { appId: string; package: HostAppPackage; digest: string }
    result: void
    role: "nessa"
  }
  installed_app_credential: {
    args: { appId: string; credential: string; expiresAt: number | null }
    result: void
    role: "nessa"
  }
  installed_app_open: {
    args: { appId: string; package: HostAppPackage; digest: string }
    result: void
    role: "nessa"
  }
  installed_app_stop: { args: { appId: string }; result: void; role: "nessa" }
  installed_app_remove: { args: { appId: string }; result: void; role: "nessa" }
  installed_app_running: { args: undefined; result: unknown; role: "nessa" }
  installed_app_grants: { args: { appId: string }; result: unknown; role: "nessa" }
  installed_app_set_grant: {
    args: { appId: string; request: DesktopGrant; on: boolean }
    result: unknown
    role: "nessa"
  }
  installed_app_keep_only: {
    args: { appIds: readonly string[] }
    result: unknown
    role: "nessa"
  }
  "plugin:dev-console|forward_webview_console": {
    args: { entry: WebviewConsoleEntry }
    result: void
    role: "both"
  }
  "plugin:window|start_dragging": { args: undefined; result: void; role: "both" }
  "plugin:window|internal_toggle_maximize": {
    args: undefined
    result: void
    role: "both"
  }
}

export type HostScreenAnswer =
  | { readonly outcome: "read" | "typed"; readonly field: ScreenField }
  | { readonly outcome: "refused"; readonly code: ScreenRefusal }
  | { readonly outcome: "unsure" }

type HostClickBy = NonNullable<ScreenClicked["by"]>

export type HostClickEnd =
  | { readonly outcome: "clicked" | "unsure"; readonly by: HostClickBy }
  | { readonly outcome: "refused"; readonly code: ScreenRefusal }

export type HostClickAnswer = (
  HostClickEnd | { readonly outcome: "waits"; readonly click: number }
) & {
  readonly found: { readonly name: string; readonly kind: ScreenClickKind } | null
}

export interface HostPoint {
  readonly x: number
  readonly y: number
}

export interface HostSize {
  readonly width: number
  readonly height: number
}

export interface HostMark {
  readonly kind: ScreenMarkKind | "line"
  readonly from: HostPoint
  readonly to: HostPoint
  readonly label: string | null
  readonly path: readonly HostPoint[]
  readonly color: string | null
}

type Fixed<T> = T extends object ? { readonly [K in keyof T]: Fixed<T[K]> } : T

export type HostDrawing = Fixed<ScreenDrawing>
export type HostTrips = Fixed<ScreenTrips>

export interface HostClickFace {
  readonly kind: "click"
  readonly click: number
  readonly app: string
  readonly name: string
  readonly reason: string
  readonly counts: boolean
}

export interface HostClickCount {
  readonly seconds: number | null
  readonly keys: "soon" | "taken" | "none"
}

export type HostDrawn = "shown" | "moved" | "on_panel"

export type HostCard = CardWith<HostClickFace & { readonly count: HostClickCount }> & {
  readonly textSize: number
}
export type HostCardGiven = CardWith<HostClickFace>

interface CardWith<Click> {
  readonly number: number
  readonly turn: string
  readonly near: HostPoint
  readonly at: HostPoint | null
  readonly marks: readonly HostMark[]
  readonly face:
    | Click
    | {
        readonly kind: "line"
        readonly text: string
        readonly copy: string | null
        readonly choices: readonly { readonly label: string; readonly means: string }[]
        readonly picked: string | null
        readonly isWriting: boolean
        readonly drawing: HostDrawing | null
        readonly trips: HostTrips | null
        readonly step: number
        readonly guess: number | null
        readonly reply: {
          readonly isTried: boolean
          readonly phase: "waiting" | "open" | "sending"
          readonly isFailed: boolean
          readonly longest: number
        } | null
      }
    | {
        readonly kind: "question"
        readonly question: string
        readonly choices: readonly { readonly label: string; readonly means: string }[]
        readonly picked: string | null
        readonly isFailed: boolean
      }
}

export interface HostCardPlace {
  readonly corner: HostPoint
  readonly tip: HostPoint | null
  readonly mouse: HostPoint | null
  readonly marks: readonly {
    readonly from: HostPoint
    readonly to: HostPoint
    readonly label: HostPoint | null
    readonly isLabelTurned: boolean
  }[]
  readonly isLeft: boolean
  readonly isAbove: boolean
  readonly isTipLeft: boolean
  readonly isTipAbove: boolean
}

export type HostCardTold =
  | { readonly kind: "closed"; readonly number: number }
  | { readonly kind: "picked"; readonly number: number; readonly label: string }
  | { readonly kind: "replied"; readonly number: number; readonly text: string }
  | { readonly kind: "attended"; readonly number: number; readonly isAttended: boolean }
  | { readonly kind: "stepped"; readonly number: number; readonly to: "next" | "back" }
  | { readonly kind: "guessed"; readonly number: number; readonly at: number }
  | { readonly kind: "movedOn"; readonly number: number }

export interface HostAsk {
  readonly id: number
  readonly words: string
  readonly seen: boolean
  readonly near: HostPoint
  readonly screen: { readonly app: string } | null
}

export interface PanelHandoff {
  readonly window: number
  readonly copy: string | null
  readonly stopped: readonly string[]
}

export type PanelPageDraw = {
  from: number
  mount: number
  name: string
  number: number
  copy: string
}

export interface PanelAsk {
  readonly window: number
  readonly number: number
}

export type HostCommandName = keyof HostCommands
export type HostCommandArgs<K extends HostCommandName> = HostCommands[K]["args"]
export type HostCommandResult<K extends HostCommandName> = HostCommands[K]["result"]

export interface HostEvents {
  "nessa://toggle-surface": void
  "nessa://menu-shortcut": unknown
  "nessa://summoned": boolean
  "nessa://panel-ask": PanelAsk
  "nessa://focus-composer": void
  "nessa://panel-sized": PanelSize
  "nessa://resize-started": void
  "nessa://resize-ended": void
  "nessa://update-available": Release
  "nessa://update-progress": Downloaded
  "nessa://update-failed": string
  "nessa://update-withdrawn": void
  "nessa://link-not-opened": LinkNotOpened
  "nessa://attachment-dropped": DroppedOnPanel
  "nessa://attachment-dragging": { dragging: boolean }
  "nessa://attachment-readying": { id: string; name: string; readying: boolean }
  "nessa://attachment-batch": { batch: string; gesture: "picked" | "dropped" }
  "nessa://paths-dragging": { dragging: boolean }
  "nessa://paths-drop-began": { drop: string }
  "nessa://paths-dropped": { drop: string; paths: DroppedPath[]; unread: number }
  "nessa://gateway-startup": GatewayStartup
  "nessa://review-notice-opened": unknown
  "nessa://setup-recorded": void
  "nessa://call-pill-picture": unknown
  "nessa://call-pill-press": unknown
  "nessa://speech-model": unknown
  "nessa://speech-elsewhere": unknown
  "nessa://ask-hold": unknown
  "nessa://asked": void
  "nessa://card": HostCard | null
  "nessa://card-mouse": HostPoint | null
  "nessa://card-told": HostCardTold
  "nessa://permission-grant-view": unknown
  "nessa://installed-apps-changed": void
  "nessa://browser-popup": unknown
  "nessa://browser-downloads": unknown
  "nessa://browser-history": unknown
  "nessa://browser-permission": unknown
  "nessa://browser-open-tab": unknown
  "nessa://browser-input": unknown
  "nessa://browser-repainted": unknown
  "nessa://browser-swipe": unknown
  "nessa://browser-blocked": unknown
  "nessa://browser-passkey": unknown
  "nessa://preview-closed": string
  "ssh-forward-changed": SshForward
}

export type HostEventName = keyof HostEvents
