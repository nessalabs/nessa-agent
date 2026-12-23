import {
  NessaConnectionClosedError,
  NessaRequestTooLargeError,
  NessaRpcError,
  pageMessages,
  type PageCommand,
  type PageContext,
} from "@nessa/client"
import type { FrameBridgeLink } from "../../widgets/app/ui/sandboxed-document-frame"
import { refuseFor } from "../../widgets/app/model/json-rpc"
import { pendingLimit } from "../../widgets/app/application/bridge"
import {
  bridgeStep,
  openBridge,
  retainedBytesLimit,
  type BridgeAnswer,
  type BridgeEvent,
  type BridgeShown,
  type FrameCall,
} from "../model/frame-bridge"
import type { PickedCommand } from "../../workspace/model/chat-command"
import { AppSessionClosed, type AppSessions } from "./app-sessions"

const openReference = "reference.open"

export const appContextNotification = pageMessages.context

export const commandNotification = pageMessages.command

export interface FrameBridge extends FrameBridgeLink {
  project(projectId: string | undefined): void
  commandWaiting(): void
  end(): void
}

function refusalOf(cause: unknown): Extract<BridgeAnswer, { kind: "error" }> {
  if (cause instanceof NessaRpcError) {
    const { code, message, details } = cause
    return { kind: "error", code, message, details }
  }
  if (cause instanceof AppSessionClosed || cause instanceof NessaConnectionClosedError)
    return { kind: "error", code: "app_session_closed" }
  if (cause instanceof NessaRequestTooLargeError)
    return { kind: "error", code: "request_too_large", message: cause.message }
  return { kind: "error", code: "unavailable" }
}

export function frameAnswer(id: string | number, answer: BridgeAnswer): unknown {
  return answer.kind === "result"
    ? { jsonrpc: "2.0", id, result: answer.result }
    : refuseFor(id, answer.code, answer)
}

export function frameBridge(
  appId: string,
  shown: BridgeShown,
  sessions: AppSessions | undefined,
  holder: string,
  takeCommand: () => PickedCommand | undefined = () => undefined,
): FrameBridge {
  let state = openBridge(appId, shown, { calls: pendingLimit, bytes: retainedBytesLimit })
  let post: ((message: unknown) => void) | undefined
  let ended = false
  const shows = new WeakMap<object, () => string | undefined>()

  const settled = (call: FrameCall, result: unknown): BridgeAnswer => {
    const show =
      typeof call.params === "object" && call.params !== null
        ? shows.get(call.params)
        : undefined
    if (show === undefined) return { kind: "result", result }
    if (ended || call.document !== state.document)
      return { kind: "error", code: "not_focused" }
    const refused = show()
    return refused === undefined
      ? { kind: "result", result: {} }
      : { kind: "error", code: refused }
  }

  const dispatch = (event: BridgeEvent) => {
    if (ended) return
    const [next, effects] = bridgeStep(state, event)
    state = next
    for (const effect of effects) {
      if (effect.kind === "openSession") {
        if (sessions) sessions.want(appId, holder, dispatch)
        else dispatch({ type: "sessionRefused", ended: true })
      } else if (effect.kind === "send") {
        const { call } = effect
        const answered = (answer: BridgeAnswer) =>
          dispatch({ type: "answered", call, answer })
        ;(sessions
          ? sessions.call(
              appId,
              call.method,
              call.params,
              ...(call.atLeastMs === undefined ? [] : [{ atLeastMs: call.atLeastMs }]),
            )
          : Promise.reject(new AppSessionClosed())
        ).then(
          (result) => answered(settled(call, result)),
          (cause: unknown) => answered(refusalOf(cause)),
        )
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
    commandWaiting: () => dispatch({ type: "commandWaiting" }),
    project: (projectId) => dispatch({ type: "project", projectId }),
    heard: (call) => dispatch({ type: "frameCall", document: state.document, ...call }),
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
    left: () => {
      post = undefined
      dispatch({ type: "documentLeft" })
    },
    end: () => {
      if (ended) return
      ended = true
      post = undefined
      sessions?.release(appId, holder)
    },
  }
}
