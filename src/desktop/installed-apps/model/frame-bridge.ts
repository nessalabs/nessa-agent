import type { AppViewPlace } from "../../workspace/model/app-view"

export type SessionPhase = "none" | "opening" | "open"

export interface FrameCall {
  readonly document: number
  readonly id: string | number
  readonly method: string
  readonly params: unknown
  readonly bytes: number
  readonly atLeastMs?: number
}

export interface BridgeLimits {
  readonly calls: number
  readonly bytes: number
}

export const retainedBytesLimit = 8 * 1024 * 1024

export interface BridgeShown {
  readonly view: string
  readonly place: AppViewPlace
}

export interface BridgeContext extends BridgeShown {
  readonly projectId?: string
}

export interface BridgeState {
  readonly appId: string
  readonly shown: BridgeShown
  readonly limits: BridgeLimits
  readonly document: number
  readonly session: SessionPhase
  readonly waiting: readonly FrameCall[]
  readonly sent: readonly FrameCall[]
  readonly ended: boolean
  readonly projectId: string | undefined
  readonly listening: boolean
}

export type BridgeRefusal =
  "app_unavailable" | "app_session_closed" | "invalid_request" | "too_many_requests"

export type BridgeEvent =
  | {
      readonly type: "frameCall"
      readonly document: number
      readonly id: unknown
      readonly method: unknown
      readonly params: unknown
      readonly atLeastMs?: number
    }
  | { readonly type: "sessionOpened" }
  | { readonly type: "sessionRefused"; readonly ended: boolean }
  | { readonly type: "sessionClosed"; readonly ended: boolean }
  | {
      readonly type: "answered"
      readonly call: FrameCall
      readonly answer: BridgeAnswer
    }
  | { readonly type: "documentLeft" }
  | { readonly type: "documentListening"; readonly document: number }
  | { readonly type: "project"; readonly projectId: string | undefined }
  | { readonly type: "commandWaiting" }

export type BridgeAnswer =
  | { readonly kind: "result"; readonly result: unknown }
  | {
      readonly kind: "error"
      readonly code: string
      readonly message?: string
      readonly details?: unknown
    }

export type BridgeEffect =
  | { readonly kind: "openSession" }
  | { readonly kind: "send"; readonly call: FrameCall }
  | {
      readonly kind: "post"
      readonly document: number
      readonly id: string | number
      readonly answer: BridgeAnswer
    }
  | {
      readonly kind: "context"
      readonly document: number
      readonly context: BridgeContext
    }
  | { readonly kind: "command"; readonly document: number }

export function openBridge(
  appId: string,
  shown: BridgeShown,
  limits: BridgeLimits,
): BridgeState {
  return {
    appId,
    shown,
    limits,
    document: 0,
    session: "none",
    waiting: [],
    sent: [],
    ended: false,
    projectId: undefined,
    listening: false,
  }
}

function callOf(
  event: Extract<BridgeEvent, { type: "frameCall" }>,
): FrameCall | undefined {
  const id = event.id
  if (typeof id !== "string" && typeof id !== "number") return undefined
  if (typeof event.method !== "string" || event.method.length === 0) return undefined
  const params = JSON.stringify(event.params) as string | undefined
  return {
    document: event.document,
    id,
    method: event.method,
    params: event.params,
    ...(event.atLeastMs === undefined ? {} : { atLeastMs: event.atLeastMs }),
    bytes:
      utf8.encode(JSON.stringify(id)).length +
      utf8.encode(event.method).length +
      (params === undefined ? 0 : utf8.encode(params).length),
  }
}

const utf8 = new TextEncoder()

function withinLimits(state: BridgeState, call: FrameCall): boolean {
  const held = [...state.waiting, ...state.sent]
  if (held.length >= state.limits.calls) return false
  const bytes = held.reduce((total, each) => total + each.bytes, call.bytes)
  return bytes <= state.limits.bytes
}

function refuse(call: FrameCall, code: BridgeRefusal): BridgeEffect {
  return {
    kind: "post",
    document: call.document,
    id: call.id,
    answer: { kind: "error", code },
  }
}

function contextFor(state: BridgeState): readonly BridgeEffect[] {
  if (!state.listening) return []
  const context =
    state.projectId === undefined
      ? state.shown
      : { ...state.shown, projectId: state.projectId }
  return [{ kind: "context", document: state.document, context }]
}

function commandFor(state: BridgeState): readonly BridgeEffect[] {
  return state.listening ? [{ kind: "command", document: state.document }] : []
}

function sameCall(left: FrameCall, right: FrameCall): boolean {
  return left.document === right.document && left.id === right.id
}

export function bridgeStep(
  state: BridgeState,
  event: BridgeEvent,
): readonly [BridgeState, readonly BridgeEffect[]] {
  switch (event.type) {
    case "frameCall": {
      if (event.document !== state.document) return [state, []]
      const call = callOf(event)
      if (!call) {
        const id = event.id
        return typeof id === "string" || typeof id === "number"
          ? [
              state,
              [
                refuse(
                  {
                    document: event.document,
                    id,
                    method: "",
                    params: undefined,
                    bytes: 0,
                  },
                  "invalid_request",
                ),
              ],
            ]
          : [state, []]
      }
      if (
        state.waiting.some((held) => sameCall(held, call)) ||
        state.sent.some((held) => sameCall(held, call))
      ) {
        return [state, [refuse(call, "invalid_request")]]
      }
      if (state.ended) return [state, [refuse(call, "app_unavailable")]]
      if (!withinLimits(state, call)) return [state, [refuse(call, "too_many_requests")]]
      if (state.session === "open") {
        return [{ ...state, sent: [...state.sent, call] }, [{ kind: "send", call }]]
      }
      const waiting = [...state.waiting, call]
      return state.session === "opening"
        ? [{ ...state, waiting }, []]
        : [{ ...state, session: "opening", waiting }, [{ kind: "openSession" }]]
    }
    case "sessionOpened": {
      if (state.session !== "opening") return [state, []]
      return [
        {
          ...state,
          session: "open",
          waiting: [],
          sent: [...state.sent, ...state.waiting],
        },
        state.waiting.map((call) => ({ kind: "send", call }) as const),
      ]
    }
    case "sessionRefused":
    case "sessionClosed": {
      if (event.type === "sessionRefused" && state.session !== "opening") {
        return [state, []]
      }
      if (event.type === "sessionClosed" && state.session !== "open") {
        return [state, []]
      }
      const code: BridgeRefusal = event.ended ? "app_unavailable" : "app_session_closed"
      const owed = [...state.waiting, ...state.sent]
      return [
        {
          ...state,
          session: "none",
          waiting: [],
          sent: [],
          ended: state.ended || event.ended,
        },
        owed
          .filter((call) => call.document === state.document)
          .map((call) => refuse(call, code)),
      ]
    }
    case "answered": {
      if (!state.sent.some((held) => sameCall(held, event.call))) return [state, []]
      const sent = state.sent.filter((held) => !sameCall(held, event.call))
      if (event.call.document !== state.document) return [{ ...state, sent }, []]
      return [
        { ...state, sent },
        [
          {
            kind: "post",
            document: event.call.document,
            id: event.call.id,
            answer: event.answer,
          },
        ],
      ]
    }
    case "documentLeft":
      return [
        {
          ...state,
          document: state.document + 1,
          waiting: [],
          listening: false,
        },
        [],
      ]
    case "documentListening": {
      if (event.document !== state.document) return [state, []]
      const next = { ...state, listening: true }
      return [next, [...contextFor(next), ...commandFor(next)]]
    }
    case "commandWaiting":
      return [state, commandFor(state)]
    case "project": {
      if (event.projectId === state.projectId) return [state, []]
      const next = { ...state, projectId: event.projectId }
      return [next, contextFor(next)]
    }
  }
}
