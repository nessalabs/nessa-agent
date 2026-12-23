import type { Applied } from "../../widgets/app/model/json-rpc"
import type { AppViewPlace } from "../../workspace/model/app-view"
import { tabAskOf, tabKindsOf, tabMethod, type TabAsk, type TabKind } from "./app-tabs"

export type SessionPhase = "none" | "opening" | "open"

export interface FrameCall {
  readonly document: number
  readonly id: string | number
  readonly method: string
  readonly params: unknown
  readonly bytes: number
  readonly tab?: TabAsk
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
  readonly pressed: boolean
  readonly tabsDrawn: boolean
}

export type BridgeRefusal =
  | "app_unavailable"
  | "app_session_closed"
  | "invalid_request"
  | "too_many_requests"
  | "app_tab_needs_press"
  | "app_tabs_not_drawn"
  | "unavailable"

export type BridgeEvent =
  | {
      readonly type: "frameCall"
      readonly document: number
      readonly id: unknown
      readonly method: unknown
      readonly params: unknown
      readonly atLeastMs?: number
    }
  | { readonly type: "callForgotten"; readonly document: number; readonly id: unknown }
  | { readonly type: "sessionOpened" }
  | { readonly type: "sessionDropped" }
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
  | { readonly type: "pressed"; readonly document: number }
  | { readonly type: "pressLapsed"; readonly document: number }
  | { readonly type: "tabsDrawn"; readonly drawn: boolean }
  | { readonly type: "commandWaiting" }

export type BridgeAnswer =
  | { readonly kind: "result"; readonly result: unknown }
  | {
      readonly kind: "error"
      readonly code: string
      readonly message?: string
      readonly details?: unknown
      readonly applied: Applied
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
  | {
      readonly kind: "openTab"
      readonly tab: TabAsk
      readonly opens: readonly TabKind[]
    }
  | { readonly kind: "tabRefused"; readonly code: string }
  | { readonly kind: "tabsEnded" }
  | { readonly kind: "asksDropped" }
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
    pressed: false,
    tabsDrawn: false,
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

function refuse(
  call: FrameCall,
  code: BridgeRefusal,
  applied: Applied = "no",
): readonly BridgeEffect[] {
  return answerTo(call, { kind: "error", code, applied })
}

function answerTo(call: FrameCall, given: BridgeAnswer): readonly BridgeEffect[] {
  const named = call.tab && given.kind === "result" ? tabKindsOf(given.result) : undefined
  const opens = call.tab && named?.includes(call.tab.kind) ? named : undefined
  const answer: BridgeAnswer =
    call.tab && given.kind === "result" && opens === undefined
      ? {
          kind: "error",
          code: "unavailable" satisfies BridgeRefusal,
          applied: "unknown",
        }
      : given
  const post: BridgeEffect = {
    kind: "post",
    document: call.document,
    id: call.id,
    answer,
  }
  if (!call.tab) return [post]
  if (answer.kind === "error") return [post, { kind: "tabRefused", code: answer.code }]
  return [post, { kind: "openTab", tab: call.tab, opens: opens ?? [] }]
}

function taken(
  state: BridgeState,
  call: FrameCall,
): readonly [BridgeState, readonly BridgeEffect[]] {
  if (state.ended) return [state, refuse(call, "app_unavailable")]
  if (!withinLimits(state, call)) return [state, refuse(call, "too_many_requests")]
  if (state.session === "open") {
    return [{ ...state, sent: [...state.sent, call] }, [{ kind: "send", call }]]
  }
  const waiting = [...state.waiting, call]
  return state.session === "opening"
    ? [{ ...state, waiting }, []]
    : [{ ...state, session: "opening", waiting }, [{ kind: "openSession" }]]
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
            ]
          : [state, []]
      }
      if (
        state.waiting.some((held) => sameCall(held, call)) ||
        state.sent.some((held) => sameCall(held, call))
      ) {
        return [state, refuse(call, "invalid_request")]
      }
      if (call.method !== tabMethod) return taken(state, call)
      const tab = tabAskOf(call.params)
      if (!tab) return [state, refuse(call, "invalid_request")]
      if (!state.pressed) return [state, refuse(call, "app_tab_needs_press")]
      const used = { ...state, pressed: false }
      return state.tabsDrawn
        ? taken(used, { ...call, tab })
        : [used, refuse({ ...call, tab }, "app_tabs_not_drawn")]
    }
    case "callForgotten": {
      const { document, id } = event
      const waiting = state.waiting.filter(
        (call) => call.document !== document || call.id !== id,
      )
      return waiting.length === state.waiting.length
        ? [state, []]
        : [{ ...state, waiting }, []]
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
    case "sessionDropped": {
      if (state.session !== "open") return [state, []]
      return [
        { ...state, session: "opening", sent: [] },
        state.sent
          .filter((call) => call.document === state.document)
          .flatMap((call) => refuse(call, "app_session_closed", "unknown")),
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
      const shown = (call: FrameCall) => call.document === state.document
      return [
        {
          ...state,
          session: "none",
          waiting: [],
          sent: [],
          ended: state.ended || event.ended,
        },
        [
          ...state.waiting.filter(shown).flatMap((call) => refuse(call, code)),
          ...state.sent.filter(shown).flatMap((call) => refuse(call, code, "unknown")),
          { kind: "tabsEnded" },
        ],
      ]
    }
    case "answered": {
      const held = state.sent.find((each) => sameCall(each, event.call))
      if (!held) return [state, []]
      return [
        { ...state, sent: state.sent.filter((each) => each !== held) },
        held.document === state.document ? answerTo(held, event.answer) : [],
      ]
    }
    case "documentLeft":
      return [
        {
          ...state,
          document: state.document + 1,
          waiting: [],
          listening: false,
          pressed: false,
        },
        [{ kind: "asksDropped" }],
      ]
    case "pressed":
      return event.document === state.document && !state.pressed
        ? [{ ...state, pressed: true }, []]
        : [state, []]
    case "pressLapsed":
      return event.document === state.document && state.pressed
        ? [{ ...state, pressed: false }, []]
        : [state, []]
    case "tabsDrawn":
      return event.drawn === state.tabsDrawn
        ? [state, []]
        : [{ ...state, tabsDrawn: event.drawn }, []]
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
