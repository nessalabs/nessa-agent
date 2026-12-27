import type { GatewayConnectionState } from "./gateway-id"

export type CloudBoxRecordedState =
  "provisioning" | "running" | "sleeping" | "refused" | "deleted"

export type GatewayEntryPhase =
  | "connecting"
  | "connected"
  | "lost"
  | "waking"
  | "asleep"
  | "silent"
  | "wakeFailed"
  | "stopping"
  | "deleting"
  | "gone"
  | "refused"
  | "wrong_gateway"
  | "removed"

export interface GatewayEntryState {
  readonly phase: GatewayEntryPhase
  readonly mount: number
  readonly ticket: number
  readonly lookupOut: boolean
  readonly lastLookupAtMs?: number
  readonly autoWakes: number
  readonly again: boolean
  readonly link: GatewayConnectionState
  readonly heldFrom?: GatewayEntryPhase
  readonly refusedWhileHeld?: string
  readonly detail?: string
}

export interface GatewayEntryAbilities {
  readonly canFind: boolean
  readonly canWake: boolean
}

export type GatewayEntryEvent =
  | { readonly kind: "connected"; readonly mount: number }
  | { readonly kind: "reconnecting"; readonly mount: number }
  | { readonly kind: "lost"; readonly mount: number; readonly detail: string }
  | { readonly kind: "authRefused"; readonly mount: number; readonly detail: string }
  | { readonly kind: "wrong_gateway"; readonly mount: number; readonly detail: string }
  | {
      readonly kind: "lookupAnswered"
      readonly ticket: number
      readonly state: CloudBoxRecordedState | undefined
    }
  | { readonly kind: "lookupFailed"; readonly ticket: number; readonly detail: string }
  | { readonly kind: "wakeAnswered" }
  | { readonly kind: "wakeFailed"; readonly detail: string }
  | { readonly kind: "sleepAnswered" }
  | { readonly kind: "sleepFailed"; readonly detail: string }
  | { readonly kind: "deleteAnswered" }
  | { readonly kind: "deleteFailed"; readonly detail: string }
  | { readonly kind: "pressWake" }
  | { readonly kind: "pressSleep" }
  | { readonly kind: "pressDelete" }
  | { readonly kind: "pressReconnect" }
  | { readonly kind: "pressRemove" }

export type GatewayEntryEffect =
  | { readonly kind: "mount"; readonly version: number }
  | { readonly kind: "closeMount" }
  | { readonly kind: "lookup"; readonly ticket: number }
  | { readonly kind: "wake" }
  | { readonly kind: "sleep" }
  | { readonly kind: "delete" }
  | { readonly kind: "remove" }

export type GatewayEntryRefusal = "auth-refused" | "busy" | "removed"

export interface GatewayEntryStep {
  readonly state: GatewayEntryState
  readonly effects: readonly GatewayEntryEffect[]
  readonly refused?: GatewayEntryRefusal
}

export const CLOUD_BOX_FIND_INTERVAL_MS = 30_000

export const CLOUD_BOX_AUTO_WAKES = 3

export const SLEEPING_DETAIL = "Sleeping"
export const SILENT_DETAIL =
  "This Cloud Box woke but its gateway did not answer. Press Wake to try again."
export const GONE_DETAIL = "This Cloud Box no longer exists."
export const REFUSED_BY_CLOUD_DETAIL = "This Cloud Box was refused by its cloud."

const HELD: ReadonlySet<GatewayEntryPhase> = new Set(["waking", "stopping", "deleting"])
const TRYING: ReadonlySet<GatewayEntryPhase> = new Set([
  "connecting",
  "connected",
  "lost",
  "silent",
  "wakeFailed",
])

export function initialGatewayEntry(input: {
  readonly hasCredential: boolean
  readonly connected: boolean
}): GatewayEntryState {
  if (!input.hasCredential && !input.connected) {
    return {
      phase: "refused",
      mount: 0,
      ticket: 0,
      lookupOut: false,
      autoWakes: 0,
      again: false,
      link: "auth-refused",
      detail: "Re-pair this gateway to reconnect.",
    }
  }
  return {
    phase: input.connected ? "connected" : "connecting",
    mount: 0,
    ticket: 0,
    lookupOut: false,
    autoWakes: 0,
    again: false,
    link: input.connected ? "connected" : "connecting",
  }
}

export function gatewayEntryHeld(state: GatewayEntryState): boolean {
  return HELD.has(state.phase)
}

export function gatewayEntryView(state: GatewayEntryState): {
  readonly status: GatewayConnectionState
  readonly detail?: string
} {
  const status = ((): GatewayConnectionState => {
    switch (state.phase) {
      case "connecting":
        return state.again ? "reconnecting" : "connecting"
      case "connected":
        return "connected"
      case "waking":
        return "waking"
      case "stopping":
      case "deleting":
        return state.link
      case "wakeFailed":
      case "wrong_gateway":
        return "refused"
      case "refused":
        return "auth-refused"
      case "lost":
      case "asleep":
      case "silent":
      case "gone":
      case "removed":
        return "disconnected"
    }
  })()
  return state.detail === undefined ? { status } : { status, detail: state.detail }
}

function link(phase: GatewayEntryPhase, again: boolean): GatewayConnectionState {
  if (phase === "connected") return "connected"
  if (phase === "connecting") return again ? "reconnecting" : "connecting"
  return "disconnected"
}

function heldLink(event: Extract<GatewayEntryEvent, { readonly mount: number }>) {
  switch (event.kind) {
    case "connected":
      return "connected"
    case "reconnecting":
      return "reconnecting"
    case "lost":
      return "disconnected"
    case "authRefused":
      return "auth-refused"
    case "wrong_gateway":
      return "refused"
  }
}

function stopFailed(state: GatewayEntryState, detail: string): GatewayEntryStep {
  if (state.link === "connected") {
    return taken({ ...state, phase: "connected", detail })
  }
  return remount(state, detail)
}

const PARKED: ReadonlySet<GatewayEntryPhase> = new Set([
  "refused",
  "wrong_gateway",
  "asleep",
  "gone",
])

function answers(phase: GatewayEntryPhase, kind: GatewayEntryEvent["kind"]): boolean {
  switch (phase) {
    case "waking":
      return kind === "wakeAnswered" || kind === "wakeFailed"
    case "stopping":
      return kind === "sleepAnswered" || kind === "sleepFailed"
    case "deleting":
      return kind === "deleteFailed"
    default:
      return false
  }
}

function taken(state: GatewayEntryState, effects: readonly GatewayEntryEffect[] = []) {
  return { state, effects }
}

function refuse(
  state: GatewayEntryState,
  refused: GatewayEntryRefusal,
): GatewayEntryStep {
  return { state, effects: [], refused }
}

function remount(state: GatewayEntryState, detail?: string): GatewayEntryStep {
  const version = state.mount + 1
  return taken(
    {
      ...state,
      phase: "connecting",
      mount: version,
      again: true,
      link: "reconnecting",
      ...(detail === undefined ? { detail: undefined } : { detail }),
    },
    [{ kind: "mount", version }],
  )
}

function hold(
  state: GatewayEntryState,
  phase: "waking" | "stopping" | "deleting",
  effect: "wake" | "sleep" | "delete",
  changes: Partial<GatewayEntryState> = {},
): GatewayEntryStep {
  return taken(
    {
      ...state,
      ...changes,
      phase,
      heldFrom: state.phase,
      ticket: state.ticket + 1,
      link: phase === "waking" ? state.link : link(state.phase, state.again),
      detail: undefined,
    },
    [{ kind: effect }],
  )
}

function find(
  state: GatewayEntryState,
  detail: string,
  abilities: GatewayEntryAbilities,
  nowMs: number,
): GatewayEntryStep {
  if (!abilities.canFind) return taken({ ...state, phase: "lost", detail })
  if (state.autoWakes >= CLOUD_BOX_AUTO_WAKES) {
    return taken({ ...state, phase: "silent", detail: SILENT_DETAIL })
  }
  const lost: GatewayEntryState = { ...state, phase: "lost", detail }
  const recent =
    state.lastLookupAtMs !== undefined &&
    nowMs - state.lastLookupAtMs < CLOUD_BOX_FIND_INTERVAL_MS
  if (state.lookupOut || recent) return taken(lost)
  return taken({ ...lost, lookupOut: true, lastLookupAtMs: nowMs }, [
    { kind: "lookup", ticket: state.ticket },
  ])
}

export function stepGatewayEntry(
  state: GatewayEntryState,
  event: GatewayEntryEvent,
  abilities: GatewayEntryAbilities,
  nowMs: number,
): GatewayEntryStep {
  if (state.phase === "removed") {
    return event.kind.startsWith("press") ? refuse(state, "removed") : taken(state)
  }
  switch (event.kind) {
    case "connected":
    case "reconnecting":
    case "lost":
    case "authRefused":
    case "wrong_gateway":
      if (event.mount !== state.mount) return taken(state)
      return connection(state, event, abilities, nowMs)

    case "lookupAnswered":
    case "lookupFailed": {
      const settled: GatewayEntryState = { ...state, lookupOut: false }
      if (event.ticket !== state.ticket || state.phase !== "lost") return taken(settled)
      if (event.kind === "lookupFailed") {
        return taken({ ...settled, detail: event.detail })
      }
      switch (event.state) {
        case "running":
          return hold(settled, "waking", "wake", { autoWakes: state.autoWakes + 1 })
        case "sleeping":
          return taken({ ...settled, phase: "asleep", detail: SLEEPING_DETAIL }, [
            { kind: "closeMount" },
          ])
        case "refused":
        case "deleted":
        case undefined:
          return taken(
            {
              ...settled,
              phase: "gone",
              detail: event.state === "refused" ? REFUSED_BY_CLOUD_DETAIL : GONE_DETAIL,
            },
            [{ kind: "closeMount" }],
          )
        case "provisioning":
          return taken(settled)
      }
      return taken(settled)
    }

    case "wakeAnswered":
    case "wakeFailed":
    case "sleepAnswered":
    case "sleepFailed":
    case "deleteFailed":
      if (state.refusedWhileHeld !== undefined && answers(state.phase, event.kind)) {
        return taken({
          ...state,
          phase: "refused",
          link: "auth-refused",
          detail: state.refusedWhileHeld,
          refusedWhileHeld: undefined,
        })
      }
      break
  }
  switch (event.kind) {
    case "wakeAnswered":
      if (state.phase !== "waking") return taken(state)
      return remount(state)
    case "wakeFailed":
      if (state.phase !== "waking") return taken(state)
      return taken({ ...state, phase: "wakeFailed", detail: event.detail })
    case "sleepAnswered":
      if (state.phase !== "stopping") return taken(state)
      return taken({ ...state, phase: "asleep", detail: SLEEPING_DETAIL }, [
        { kind: "closeMount" },
      ])
    case "sleepFailed":
      if (state.phase !== "stopping") return taken(state)
      return stopFailed(state, event.detail)
    case "deleteAnswered":
      if (state.phase !== "deleting") return taken(state)
      return taken({ ...state, phase: "removed" }, [{ kind: "remove" }])
    case "deleteFailed":
      if (state.phase !== "deleting") return taken(state)
      if (state.heldFrom !== undefined && PARKED.has(state.heldFrom)) {
        return taken({ ...state, phase: state.heldFrom, detail: event.detail })
      }
      return stopFailed(state, event.detail)

    case "pressWake":
      if (state.phase === "refused") return refuse(state, "auth-refused")
      if (gatewayEntryHeld(state)) return refuse(state, "busy")
      if (!abilities.canWake) return taken(state)
      return hold(state, "waking", "wake", { autoWakes: 0 })
    case "pressSleep":
      if (gatewayEntryHeld(state)) return refuse(state, "busy")
      if (!TRYING.has(state.phase)) return taken(state)
      return hold(state, "stopping", "sleep")
    case "pressDelete":
      if (gatewayEntryHeld(state)) return refuse(state, "busy")
      return hold(state, "deleting", "delete")
    case "pressReconnect":
      if (state.phase === "refused") return refuse(state, "auth-refused")
      if (gatewayEntryHeld(state)) return refuse(state, "busy")
      return remount(state)
    case "pressRemove":
      if (gatewayEntryHeld(state)) return refuse(state, "busy")
      return taken({ ...state, phase: "removed" }, [{ kind: "remove" }])
  }
}

function connection(
  state: GatewayEntryState,
  event: Extract<GatewayEntryEvent, { readonly mount: number }>,
  abilities: GatewayEntryAbilities,
  nowMs: number,
): GatewayEntryStep {
  const trying = TRYING.has(state.phase)
  if (gatewayEntryHeld(state)) {
    if (event.kind === "authRefused") {
      return taken({ ...state, link: "auth-refused", refusedWhileHeld: event.detail }, [
        { kind: "closeMount" },
      ])
    }
    if (state.phase === "waking") return taken(state)
    return taken({ ...state, link: heldLink(event) })
  }
  switch (event.kind) {
    case "connected":
      if (!trying) return taken(state)
      return taken({
        ...state,
        phase: "connected",
        autoWakes: 0,
        again: true,
        link: "connected",
        detail: undefined,
      })
    case "reconnecting":
      if (state.phase !== "connected") return taken(state)
      return taken({ ...state, phase: "connecting", again: true, link: "reconnecting" })
    case "lost":
      if (state.phase === "silent") return taken({ ...state, link: "disconnected" })
      if (!trying) return taken(state)
      return find({ ...state, link: "disconnected" }, event.detail, abilities, nowMs)
    case "authRefused":
      if (!trying) return taken(state)
      return taken(
        { ...state, phase: "refused", link: "auth-refused", detail: event.detail },
        [{ kind: "closeMount" }],
      )
    case "wrong_gateway":
      if (!trying) return taken(state)
      return taken(
        { ...state, phase: "wrong_gateway", link: "refused", detail: event.detail },
        [{ kind: "closeMount" }],
      )
  }
}
