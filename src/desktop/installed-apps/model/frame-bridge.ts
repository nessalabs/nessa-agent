import type { Applied } from "../../widgets/app/model/json-rpc"
import type { ShownPlace } from "../../workspace/model/app-view"
import {
  pickAskOf,
  type AppPick,
  type PickedAccess,
  type PickedAccount,
  type PickedFolder,
  type PickedModel,
} from "./app-pick"
import { tabAskOf, tabKindsOf, tabMethod, type TabAsk, type TabKind } from "./app-tabs"
import {
  endsAll,
  followLimits,
  standing,
  followNameOf,
  heardOne,
  isOpen,
  noFollows,
  stopMethod,
  told,
  without,
  type FollowLimits,
  type FollowTold,
  type FrameFollows,
} from "./frame-follows"

export type SessionPhase = "none" | "opening" | "open"

export interface FrameCall {
  readonly document: number
  readonly id: string | number
  readonly method: string
  readonly params: unknown
  readonly bytes: number
  readonly tab?: TabAsk
  readonly follow?: string
  readonly atLeastMs?: number
  readonly again?: true
}

export interface BridgePick {
  readonly document: number
  readonly id: string | number
}

export type PickAnswer =
  | {
      readonly kind: "picked"
      readonly picked: PickedFolder | PickedModel | PickedAccount | PickedAccess | null
    }
  | { readonly kind: "refused"; readonly code: "unavailable" }

export interface BridgeLimits {
  readonly calls: number
  readonly bytes: number
  readonly follows: number
  readonly following?: FollowLimits
}

export const retainedBytesLimit = 8 * 1024 * 1024

export interface BridgeShown {
  readonly view: string
  readonly place: ShownPlace
  readonly at?: string
  readonly sessionId?: string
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
  readonly follows: FrameFollows
  readonly yielded: boolean
  readonly picking: BridgePick | undefined
}

export type BridgeRefusal =
  | "follow_limit_reached"
  | "app_unavailable"
  | "app_session_closed"
  | "not_allowed"
  | "invalid_request"
  | "too_many_requests"
  | "app_tab_needs_press"
  | "app_tabs_not_drawn"
  | "app_pick_needs_press"
  | "app_pick_open"
  | "unavailable"

export type BridgeEvent =
  | {
      readonly type: "frameCall"
      readonly document: number
      readonly id: unknown
      readonly method: unknown
      readonly params: unknown
      readonly follows?: boolean
      readonly atLeastMs?: number
    }
  | { readonly type: "callForgotten"; readonly document: number; readonly id: unknown }
  | { readonly type: "sessionOpened" }
  | { readonly type: "sessionDropped" }
  | {
      readonly type: "sessionRefused"
      readonly ended: boolean
      readonly allowsNothing?: boolean
      readonly yields?: boolean
      readonly unseen?: boolean
    }
  | {
      readonly type: "sessionClosed"
      readonly ended: boolean
      readonly yields?: boolean
      readonly unseen?: boolean
    }
  | { readonly type: "attended" }
  | {
      readonly type: "followTold"
      readonly document: number
      readonly told: FollowTold
    }
  | { readonly type: "followHeard"; readonly document: number }
  | {
      readonly type: "answered"
      readonly call: FrameCall
      readonly answer: BridgeAnswer
    }
  | {
      readonly type: "pickAsked"
      readonly document: number
      readonly id: unknown
      readonly params: unknown
    }
  | {
      readonly type: "pickAnswered"
      readonly pick: BridgePick
      readonly answer: PickAnswer
    }
  | { readonly type: "documentLeft" }
  | { readonly type: "documentListening"; readonly document: number }
  | { readonly type: "project"; readonly projectId: string | undefined }
  | { readonly type: "at"; readonly at: string | undefined }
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
  | { readonly kind: "follow"; readonly document: number; readonly told: FollowTold }
  | { readonly kind: "stopFollow"; readonly document: number; readonly name: string }
  | { readonly kind: "tabRefused"; readonly code: string }
  | { readonly kind: "tabsEnded" }
  | { readonly kind: "asksDropped" }
  | { readonly kind: "pick"; readonly pick: BridgePick; readonly ask: AppPick }
  | { readonly kind: "pickDropped" }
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
    follows: noFollows,
    yielded: false,
    picking: undefined,
  }
}

function callOf(
  event: Extract<BridgeEvent, { type: "frameCall" }>,
): FrameCall | undefined {
  const id = event.id
  if (typeof id !== "string" && typeof id !== "number") return undefined
  if (typeof event.method !== "string" || event.method.length === 0) return undefined
  const params = JSON.stringify(event.params) as string | undefined
  const follow = event.follows ? followNameOf(event.params) : undefined
  return {
    document: event.document,
    id,
    method: event.method,
    params: event.params,
    ...(follow === undefined ? {} : { follow }),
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
  const counted = held.filter((each) => each.follow === undefined).length
  if (call.follow === undefined && counted >= state.limits.calls) return false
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
  if (state.session === "opening") return [{ ...state, waiting }, []]
  return state.yielded && call.follow !== undefined
    ? [{ ...state, waiting }, []]
    : opening({ ...state, waiting })
}

const opening = (state: BridgeState): readonly [BridgeState, readonly BridgeEffect[]] => [
  { ...state, session: "opening", yielded: false },
  [{ kind: "openSession" }],
]

const limitsOf = (state: BridgeState): FollowLimits =>
  state.limits.following ?? followLimits

const posted = (
  state: BridgeState,
  posts: readonly FollowTold[],
): readonly BridgeEffect[] =>
  posts.map((each) => ({ kind: "follow", document: state.document, told: each }))

const stops = (state: BridgeState, names: readonly string[]): readonly BridgeEffect[] =>
  state.session === "open"
    ? names.map((name) => ({ kind: "stopFollow", document: state.document, name }))
    : []

const isWaiting = (state: BridgeState, name: string): boolean =>
  state.waiting.some((call) => call.follow === name && call.document === state.document)

const askedNames = (state: BridgeState): readonly string[] =>
  state.follows.open.map(({ name }) => name).filter((name) => !isWaiting(state, name))

function followed(
  state: BridgeState,
  call: FrameCall,
): readonly [BridgeState, readonly BridgeEffect[]] {
  const name = call.follow
  if (name === undefined || isOpen(state.follows, name))
    return [state, refuse(call, "invalid_request")]
  const pending = [...state.waiting, ...state.sent].filter(
    (each) => each.follow !== undefined && !isOpen(state.follows, each.follow),
  ).length
  if (standing(state.follows) + pending >= state.limits.follows)
    return [state, refuse(call, "follow_limit_reached")]
  const [next, effects] = taken(state, call)
  if (next === state) return [state, effects]
  const open = [...state.follows.open, { name, asked: call.id }]
  return [{ ...next, follows: { ...state.follows, open } }, effects]
}

function stopped(
  state: BridgeState,
  call: FrameCall,
): readonly [BridgeState, readonly BridgeEffect[]] {
  const name = followNameOf(call.params)
  const done = answerTo(call, { kind: "result", result: {} })
  if (name === undefined) return [state, done]
  const asked = isOpen(state.follows, name) && !isWaiting(state, name)
  return [
    {
      ...state,
      waiting: state.waiting.filter((each) => each.follow !== name),
      follows: without(state.follows, name),
    },
    [...(asked ? stops(state, [name]) : []), ...done],
  ]
}

function endedAgain(
  state: BridgeState,
  names: readonly string[],
): readonly [FrameFollows, readonly BridgeEffect[]] {
  const [follows, posts] = endsAll(state.follows, names, limitsOf(state))
  return [follows, posted(state, posts)]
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

const asksAgain = (state: BridgeState): readonly FrameCall[] =>
  state.sent
    .filter(({ document, tab, again }) => document === state.document && tab && !again)
    .map((call) => ({ ...call, again: true }))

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
      if (call.method === stopMethod) return stopped(state, call)
      if (event.follows) return followed(state, call)
      if (call.method !== tabMethod) return taken(state, call)
      const tab = tabAskOf(call.params)
      if (!tab) return [state, refuse(call, "invalid_request")]
      if (!state.pressed) return [state, refuse(call, "app_tab_needs_press")]
      const used = { ...state, pressed: false }
      if (state.tabsDrawn) return taken(used, { ...call, tab })
      const told = tab.kind === "view" ? call : { ...call, tab }
      return [used, refuse(told, "app_tabs_not_drawn")]
    }
    case "callForgotten": {
      const { document, id } = event
      const given = state.waiting.find(
        (call) => call.document === document && call.id === id,
      )
      if (!given) return [state, []]
      const waiting = state.waiting.filter((call) => call !== given)
      const follows =
        given.follow === undefined ? state.follows : without(state.follows, given.follow)
      return [{ ...state, waiting, follows }, []]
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
      const [follows, ends] = endedAgain(state, askedNames(state))
      const waiting = asksAgain(state)
      return [
        { ...state, session: "opening", waiting, sent: [], follows },
        [
          ...state.sent
            .filter((call) => call.document === state.document)
            .filter((call) => !waiting.some((kept) => sameCall(kept, call)))
            .flatMap((call) => refuse(call, "app_session_closed", "unknown")),
          ...ends,
        ],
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
      const allowsNothing = event.type === "sessionRefused" && event.allowsNothing
      const code: BridgeRefusal = event.ended
        ? "app_unavailable"
        : allowsNothing
          ? "not_allowed"
          : "app_session_closed"
      const shown = (call: FrameCall) => call.document === state.document
      const [open, ends] = endedAgain(state, askedNames(state))
      const follows = state.follows.open
        .map(({ name }) => name)
        .filter((name) => isWaiting(state, name))
        .reduce(without, open)
      const gone = event.ended || event.yields || event.unseen || allowsNothing
      const waiting = gone ? [] : asksAgain(state)
      const lost = state.sent
        .filter(shown)
        .filter((call) => !waiting.some((kept) => sameCall(kept, call)))
      const closed: BridgeState = {
        ...state,
        session: "none",
        waiting,
        sent: [],
        ended: state.ended || event.ended,
        follows,
        yielded: event.yields === true,
      }
      const [next, reopens] = waiting.length > 0 ? opening(closed) : [closed, []]
      return [
        next,
        [
          ...state.waiting.filter(shown).flatMap((call) => refuse(call, code)),
          ...lost.flatMap((call) => refuse(call, code, "unknown")),
          ...ends,
          { kind: "tabsEnded" },
          ...reopens,
        ],
      ]
    }
    case "answered": {
      const held = state.sent.find(
        (each) => sameCall(each, event.call) && each.again === event.call.again,
      )
      if (!held) return [state, []]
      const next = { ...state, sent: state.sent.filter((each) => each !== held) }
      if (held.document !== state.document) return [next, []]
      const effects = answerTo(held, event.answer)
      const name = held.follow
      const lapsed =
        name !== undefined &&
        event.answer.kind === "error" &&
        state.follows.open.some((each) => each.name === name && each.asked === held.id)
      if (!lapsed || event.answer.kind !== "error") return [next, effects]
      if (event.answer.applied === "no")
        return [{ ...next, follows: without(state.follows, name) }, effects]
      const [follows, ends] = endedAgain(state, [name])
      return [{ ...next, follows }, [...effects, ...stops(state, [name]), ...ends]]
    }
    case "attended": {
      if (!state.yielded) return [state, []]
      return state.waiting.length > 0 && state.session === "none"
        ? opening(state)
        : [{ ...state, yielded: false }, []]
    }
    case "followTold": {
      if (event.document !== state.document) return [state, []]
      const [follows, posts, overrun] = told(state.follows, event.told, limitsOf(state))
      return follows === state.follows
        ? [state, []]
        : [{ ...state, follows }, [...posted(state, posts), ...stops(state, overrun)]]
    }
    case "followHeard": {
      if (event.document !== state.document) return [state, []]
      const [follows, posts] = heardOne(state.follows)
      return follows === state.follows
        ? [state, []]
        : [{ ...state, follows }, posted(state, posts)]
    }
    case "pickAsked": {
      const { document, id } = event
      if (document !== state.document) return [state, []]
      if (typeof id !== "string" && typeof id !== "number") return [state, []]
      const refusal = (code: BridgeRefusal): readonly BridgeEffect[] => [
        { kind: "post", document, id, answer: { kind: "error", code, applied: "no" } },
      ]
      const ask = pickAskOf(event.params)
      if (!ask) return [state, refusal("invalid_request")]
      if (state.picking) return [state, refusal("app_pick_open")]
      if (!state.pressed) return [state, refusal("app_pick_needs_press")]
      const pick = { document, id }
      return [{ ...state, pressed: false, picking: pick }, [{ kind: "pick", pick, ask }]]
    }
    case "pickAnswered": {
      if (state.picking !== event.pick) return [state, []]
      const { document, id } = event.pick
      const answer: BridgeAnswer =
        event.answer.kind === "picked"
          ? { kind: "result", result: { picked: event.answer.picked } }
          : { kind: "error", code: event.answer.code, applied: "no" }
      return [{ ...state, picking: undefined }, [{ kind: "post", document, id, answer }]]
    }
    case "documentLeft":
      return [
        {
          ...state,
          document: state.document + 1,
          waiting: [],
          listening: false,
          pressed: false,
          follows: noFollows,
          picking: undefined,
        },
        [
          { kind: "asksDropped" },
          ...(state.picking ? [{ kind: "pickDropped" } as const] : []),
          ...stops(state, askedNames(state)),
        ],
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
    case "at": {
      const { at, ...shown } = state.shown
      if (event.at === at) return [state, []]
      const next = {
        ...state,
        shown: event.at === undefined ? shown : { ...shown, at: event.at },
      }
      return [next, contextFor(next)]
    }
  }
}
