import {
  NessaConnectionClosedError,
  NessaRequestTooLargeError,
  NessaRpcError,
  NessaSessionUnavailableError,
  pageMessages,
  maxConnectionFollows,
  pluginFollows,
  pageSessionClosed,
  type PageCommand,
  type PageContext,
  type PageFollowTold,
} from "@nessa/client/internal"
import type { FrameBridgeLink } from "../../widgets/app/ui/sandboxed-document-frame"
import { refuseFor } from "../../widgets/app/model/json-rpc"
import { pendingLimit } from "../../widgets/app/application/bridge"
import {
  bridgeStep,
  openBridge,
  retainedBytesLimit,
  type BridgeAnswer,
  type BridgeEvent,
  type BridgeRefusal,
  type BridgeShown,
  type FrameCall,
  type PickAnswer,
} from "../model/frame-bridge"
import type { AppPick } from "../model/app-pick"
import type { TabAsk, TabKind } from "../model/app-tabs"
import type { PickedCommand } from "../../workspace/model/chat-command"
import {
  AppSessionClosed,
  followIdOf,
  type AppSessions,
  type SessionNews,
} from "./app-sessions"
import { stopMethod, type FollowTold } from "../model/frame-follows"
import { frameLiveFeeds } from "./frame-live-feeds"

const openReference = "window.show"

export const appContextNotification = pageMessages.context

export const pressLastsMs = 30_000

export type After = (ms: number, run: () => void) => () => void

const afterTimeout: After = (ms, run) => {
  const timer = setTimeout(run, ms)
  return () => clearTimeout(timer)
}

export interface FrameTabs {
  open(tab: TabAsk, opens: readonly TabKind[]): void
  refused(code: string): void
  ended(): void
  dropped(): void
  inFront(): boolean
}

export interface FramePicks {
  ask(ask: AppPick, answer: (answer: PickAnswer) => void): void
  dropped(): void
}

const noPicks: FramePicks = {
  ask: (_, answer) => answer({ kind: "refused", code: "unavailable" }),
  dropped: () => {},
}

export const commandNotification = pageMessages.command

export interface FrameBridge extends FrameBridgeLink {
  project(projectId: string | undefined): void
  at(at: string | undefined): void
  tabsDrawn(drawn: boolean): void
  commandWaiting(): void
  attended(): void
  end(): void
}

function refusalOf(cause: unknown): Extract<BridgeAnswer, { kind: "error" }> {
  if (cause instanceof NessaRpcError) {
    const { code, message, details, applied } = cause
    return { kind: "error", code, message, details, applied }
  }
  if (cause instanceof AppSessionClosed)
    return { kind: "error", code: cause.code, applied: "no" }
  if (cause instanceof NessaConnectionClosedError)
    return {
      kind: "error",
      code: pageSessionClosed satisfies BridgeRefusal,
      applied: "unknown",
    }
  if (cause instanceof NessaRequestTooLargeError)
    return {
      kind: "error",
      code: "request_too_large",
      message: cause.message,
      applied: "no",
    }
  return {
    kind: "error",
    code: "unavailable",
    applied: cause instanceof NessaSessionUnavailableError ? "no" : "unknown",
  }
}

export function frameAnswer(id: string | number, answer: BridgeAnswer): unknown {
  return answer.kind === "result"
    ? { jsonrpc: "2.0", id, result: answer.result }
    : refuseFor(id, answer.code, answer)
}

const followMethods: ReadonlySet<unknown> = new Set(
  Object.values(pluginFollows).flatMap((group) => Object.values(group)),
)

export const isFollow = (method: unknown): boolean => followMethods.has(method)

const inDocument = /^(\d+)\.(.+)$/

const nameIn = (document: number, name: string): string => `${document}.${name}`

function followMessage({ name, ended, payload }: FollowTold): unknown {
  return {
    jsonrpc: "2.0",
    method: pageMessages.follow,
    params: { ended, payload: { ...payload, followId: name } } satisfies PageFollowTold,
  }
}

export function frameBridge(
  appId: string,
  shown: BridgeShown,
  sessions: AppSessions | undefined,
  holder: string,
  tabs: FrameTabs,
  takeCommand: () => PickedCommand | undefined = () => undefined,
  after: After = afterTimeout,
  isAttended: () => boolean = () => true,
  picks: FramePicks = noPicks,
): FrameBridge {
  let state = openBridge(appId, shown, {
    calls: pendingLimit,
    bytes: retainedBytesLimit,
    follows: maxConnectionFollows,
  })
  let post: ((message: unknown) => void) | undefined
  let ended = false
  let keepPress = () => {}
  const shows = new WeakMap<object, () => string | undefined>()

  const live = frameLiveFeeds(
    (ticket, reader) => {
      if (sessions) return sessions.openFeed(appId, ticket, reader)
      queueMicrotask(() => reader.ended?.("lost"))
      return { close: () => {} }
    },
    (told) => post?.({ jsonrpc: "2.0", method: pageMessages.live, params: told }),
  )

  const settled = (call: FrameCall, result: unknown): BridgeAnswer => {
    const show =
      typeof call.params === "object" && call.params !== null
        ? shows.get(call.params)
        : undefined
    if (show === undefined) return { kind: "result", result }
    if (ended || call.document !== state.document)
      return { kind: "error", code: "not_focused", applied: "no" }
    const refused = show()
    return refused === undefined
      ? { kind: "result", result: {} }
      : { kind: "error", code: refused, applied: "no" }
  }

  const hearSession = (news: SessionNews) => {
    if (news.type === "sessionClosed" || news.type === "sessionRefused") {
      const { type, ended, revoked } = news
      return dispatch({
        type,
        ended,
        yields: revoked && !isAttended(),
        unseen: revoked && !tabs.inFront(),
        ...(news.type === "sessionRefused" && news.allowsNothing
          ? { allowsNothing: true }
          : {}),
      })
    }
    if (news.type !== "followTold") return dispatch(news)
    const named = inDocument.exec(news.name)
    if (!named?.[1] || !named[2]) return
    const { ended, payload } = news
    dispatch({
      type: "followTold",
      document: Number(named[1]),
      told: { name: named[2], ended, payload },
    })
  }

  const sentParams = ({ follow, document, params }: FrameCall): unknown =>
    follow === undefined
      ? params
      : {
          ...(params as object),
          followId: followIdOf(holder, nameIn(document, follow)),
        }

  const stopFollow = (document: number, name: string) => {
    const followId = followIdOf(holder, nameIn(document, name))
    sessions?.call(appId, stopMethod, { followId }).catch(() => {})
  }

  const dispatch = (event: BridgeEvent) => {
    if (ended) return
    const [next, effects] = bridgeStep(state, event)
    state = next
    for (const effect of effects) {
      if (effect.kind === "openSession") {
        if (sessions) sessions.want(appId, holder, hearSession)
        else dispatch({ type: "sessionRefused", ended: true })
      } else if (effect.kind === "send") {
        const { call } = effect
        const answered = (answer: BridgeAnswer) =>
          dispatch({ type: "answered", call, answer })
        ;(sessions
          ? sessions.call(
              appId,
              call.method,
              sentParams(call),
              ...(call.atLeastMs === undefined ? [] : [{ atLeastMs: call.atLeastMs }]),
            )
          : Promise.reject(new AppSessionClosed())
        ).then(
          (result) => answered(settled(call, result)),
          (cause: unknown) => answered(refusalOf(cause)),
        )
      } else if (effect.kind === "stopFollow") {
        stopFollow(effect.document, effect.name)
      } else if (effect.kind === "openTab") {
        tabs.open(effect.tab, effect.opens)
      } else if (effect.kind === "tabRefused") {
        tabs.refused(effect.code)
      } else if (effect.kind === "tabsEnded") {
        tabs.ended()
      } else if (effect.kind === "asksDropped") {
        tabs.dropped()
      } else if (effect.kind === "pick") {
        const { pick, ask } = effect
        picks.ask(ask, (answer) => dispatch({ type: "pickAnswered", pick, answer }))
      } else if (effect.kind === "pickDropped") {
        picks.dropped()
      } else if (effect.kind === "command") {
        const picked = takeCommand()
        if (picked)
          post?.({
            jsonrpc: "2.0",
            method: commandNotification,
            params: picked satisfies PageCommand,
          })
      } else if (effect.document === state.document) {
        post?.(
          effect.kind === "context"
            ? {
                jsonrpc: "2.0",
                method: appContextNotification,
                params: effect.context satisfies PageContext,
              }
            : effect.kind === "follow"
              ? followMessage(effect.told)
              : frameAnswer(effect.id, effect.answer),
        )
      }
    }
  }

  return {
    opened: (poster) => {
      post = poster
    },
    listening: () => dispatch({ type: "documentListening", document: state.document }),
    attended: () => dispatch({ type: "attended" }),
    followHeard: () => dispatch({ type: "followHeard", document: state.document }),
    live: (said) => {
      if (!ended) live.heard(said)
    },
    commandWaiting: () => dispatch({ type: "commandWaiting" }),
    project: (projectId) => dispatch({ type: "project", projectId }),
    at: (at) => dispatch({ type: "at", at }),
    pressed: () => {
      const { document } = state
      keepPress()
      dispatch({ type: "attended" })
      dispatch({ type: "pressed", document })
      keepPress = after(pressLastsMs, () => dispatch({ type: "pressLapsed", document }))
    },
    tabsDrawn: (drawn) => dispatch({ type: "tabsDrawn", drawn }),
    heard: (call) =>
      dispatch({
        type: "frameCall",
        document: state.document,
        ...call,
        follows: isFollow(call.method),
      }),
    forgotten: (id) => dispatch({ type: "callForgotten", document: state.document, id }),
    open: (id, reference, show) => {
      if (typeof reference === "object" && reference !== null) shows.set(reference, show)
      dispatch({
        type: "frameCall",
        document: state.document,
        id,
        method: openReference,
        params: reference,
      })
    },
    pick: (id, params) =>
      dispatch({ type: "pickAsked", document: state.document, id, params }),
    left: () => {
      live.end()
      post = undefined
      dispatch({ type: "documentLeft" })
    },
    end: () => {
      if (ended) return
      for (const { name } of state.follows.open) stopFollow(state.document, name)
      ended = true
      live.end()
      keepPress()
      if (state.picking) picks.dropped()
      post = undefined
      if (sessions?.release(appId, holder)) tabs.ended()
    },
  }
}
