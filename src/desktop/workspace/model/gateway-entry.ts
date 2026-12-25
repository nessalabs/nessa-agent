/**
 * One remote gateway entry's status, owned by one reducer (#1531).
 *
 * The design and its checked models are
 * `docs/state/services/desktop/workspace/gateway-entry.md` and
 * `gateway-entry-cloud-box.md`. Two fences and one hold:
 *
 * - Every connection event carries the version of the mount it came from. A
 *   mount is one connection source with the clients it makes as it retries.
 *   Only the current mount's events apply.
 * - Every lookup carries a ticket. Starting a wake or sleep bumps the ticket,
 *   so a lookup read from the box before the change applies nothing.
 * - A wake, sleep or delete holds the entry in `waking`, `stopping` or
 *   `deleting` until the cloud answers it: nothing else starts meanwhile,
 *   not Wake, Sleep, Reconnect, pairing again or Remove.
 *
 * Refused credentials are final: no event moves them, and only pairing
 * again (a new entry) ends them.
 */
import type { GatewayConnectionState } from "./gateway-id"

/** A Cloud Box's state as the gateway that made it records it. */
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
  /** The current mount's version. */
  readonly mount: number
  /** The ticket a lookup started now would carry. */
  readonly ticket: number
  /** Whether a lookup is out, whatever its ticket: one at a time. */
  readonly lookupOut: boolean
  /** When the last lookup went out. */
  readonly lastLookupAtMs?: number
  /** Wakes started by the entry itself since its gateway last answered. */
  readonly autoWakes: number
  /** Whether the current mount had a connection before (shown as reconnecting). */
  readonly again: boolean
  /** What the row shows while a sleep or delete is carried out. */
  readonly link: GatewayConnectionState
  /** The phase a wake, sleep or delete started from. */
  readonly heldFrom?: GatewayEntryPhase
  /**
   * Credentials the current mount was refused while a wake, sleep or delete
   * was carried out. The hold stays until the cloud answers, and the entry
   * is Refused after it, whatever the answer.
   */
  readonly refusedWhileHeld?: string
  readonly detail?: string
}

/** What the entry can do with its box, fixed when the entry is made. */
export interface GatewayEntryAbilities {
  /** The entry can ask the gateway that made its Cloud Box where the box is. */
  readonly canFind: boolean
  /** The entry has something to wake: a Cloud Box or a wake provider. */
  readonly canWake: boolean
}

export type GatewayEntryEvent =
  // Connection events, tagged with the mount that reported them.
  | { readonly kind: "connected"; readonly mount: number }
  | { readonly kind: "reconnecting"; readonly mount: number }
  | { readonly kind: "lost"; readonly mount: number; readonly detail: string }
  | { readonly kind: "authRefused"; readonly mount: number; readonly detail: string }
  | { readonly kind: "wrong_gateway"; readonly mount: number; readonly detail: string }
  // Cloud answers. A lookup answer carries its ticket; a wake, sleep or
  // delete answer is for the one the entry is held for.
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
  // The person.
  | { readonly kind: "pressWake" }
  | { readonly kind: "pressSleep" }
  | { readonly kind: "pressDelete" }
  | { readonly kind: "pressReconnect" }
  | { readonly kind: "pressRemove" }

export type GatewayEntryEffect =
  /** Dispose the current mount and make a new one with this version. */
  | { readonly kind: "mount"; readonly version: number }
  /** Dispose the current mount: nothing is left to try. */
  | { readonly kind: "closeMount" }
  /** Ask the gateway that made the box where it is. */
  | { readonly kind: "lookup"; readonly ticket: number }
  | { readonly kind: "wake" }
  | { readonly kind: "sleep" }
  | { readonly kind: "delete" }
  /** Dispose the entry and forget it. */
  | { readonly kind: "remove" }

/** Why a press was not taken. */
export type GatewayEntryRefusal = "auth-refused" | "busy" | "removed"

export interface GatewayEntryStep {
  readonly state: GatewayEntryState
  readonly effects: readonly GatewayEntryEffect[]
  /** Set when a press was not taken; the state is then unchanged. */
  readonly refused?: GatewayEntryRefusal
}

/** How often a Cloud Box that stopped answering is looked for. */
export const CLOUD_BOX_FIND_INTERVAL_MS = 30_000

/** How many times in a row a box is woken by itself before Wake is asked for. */
export const CLOUD_BOX_AUTO_WAKES = 3

export const SLEEPING_DETAIL = "Sleeping"
export const SILENT_DETAIL =
  "This Cloud Box woke but its gateway did not answer. Press Wake to try again."
export const GONE_DETAIL = "This Cloud Box no longer exists."
export const REFUSED_BY_CLOUD_DETAIL = "This Cloud Box was refused by its cloud."

/** A wake, sleep or delete is being carried out. */
const HELD: ReadonlySet<GatewayEntryPhase> = new Set(["waking", "stopping", "deleting"])
/** Phases whose mount keeps trying to connect. */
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

/** Whether the entry is held by a wake, sleep or delete. */
export function gatewayEntryHeld(state: GatewayEntryState): boolean {
  return HELD.has(state.phase)
}

/** The status and detail the row shows. */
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

/**
 * A stop the cloud refused, or whose answer never came. A mount that stayed
 * connected the whole time is kept: the box is still serving it, and if the
 * stop happened after all, the mount's own close finds the box asleep. Any
 * other mount is replaced, since the box may have moved.
 */
function stopFailed(state: GatewayEntryState, detail: string): GatewayEntryStep {
  if (state.link === "connected") {
    return taken({ ...state, phase: "connected", detail })
  }
  return remount(state, detail)
}

/** Phases a delete started from that have no mount trying: kept as they were. */
const PARKED: ReadonlySet<GatewayEntryPhase> = new Set([
  "refused",
  "wrong_gateway",
  "asleep",
  "gone",
])

/** Whether `kind` is the cloud's answer to the hold `phase` is in. */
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

/** A new mount, and with it a new version. */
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

/** Start a wake, sleep or delete: every lookup still out goes stale. */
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

/**
 * The mount cannot connect: ask where the box is, unless a lookup is out,
 * one went out less than `CLOUD_BOX_FIND_INTERVAL_MS` ago, or the box was
 * woken `CLOUD_BOX_AUTO_WAKES` times in a row without its gateway answering.
 */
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

/**
 * Take one event. Pure: the caller runs the effects, and reports their
 * outcomes back as events.
 */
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
      // Only the current mount speaks for the entry.
      if (event.mount !== state.mount) return taken(state)
      return connection(state, event, abilities, nowMs)

    case "lookupAnswered":
    case "lookupFailed": {
      const settled: GatewayEntryState = { ...state, lookupOut: false }
      // A lookup read before a wake or sleep started is stale.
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
          // Still being made: the mount's next failure asks again.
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
      // The box may answer at a new address: a new mount.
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
      // A refusal, a sleeping box or an ended one stays as it was: a failed
      // delete does not retry what only Wake, Reconnect or pairing ends.
      if (state.heldFrom !== undefined && PARKED.has(state.heldFrom)) {
        return taken({ ...state, phase: state.heldFrom, detail: event.detail })
      }
      return stopFailed(state, event.detail)

    case "pressWake":
      if (state.phase === "refused") return refuse(state, "auth-refused")
      if (gatewayEntryHeld(state)) return refuse(state, "busy")
      if (!abilities.canWake) return taken(state)
      // Pressed by a person: the box may be woken by itself again.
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
    // Refused credentials are final even mid-hold: the mount stops now, and
    // the hold ends in Refused once the cloud answers.
    if (event.kind === "authRefused") {
      return taken({ ...state, link: "auth-refused", refusedWhileHeld: event.detail }, [
        { kind: "closeMount" },
      ])
    }
    // The mount keeps running while the cloud is asked: remember how it is,
    // so a refused stop can keep a connection that never dropped.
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
      // The client reconnects by itself after a blip: nothing is asked.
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
