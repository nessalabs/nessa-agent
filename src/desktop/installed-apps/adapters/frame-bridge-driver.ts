import { NessaConnectionClosedError, NessaRpcError } from "@nessa/client"
import type { FrameBridgeLink } from "../../widgets/app/ui/sandboxed-document-frame"
import { errorCodes } from "../../widgets/app/model/json-rpc"
import { pendingLimit } from "../../widgets/app/application/bridge"
import {
  bridgeStep,
  openBridge,
  retainedBytesLimit,
  type BridgeAnswer,
  type BridgeEvent,
  type BridgeShown,
} from "../model/frame-bridge"
import type { TabAsk, TabKind } from "../model/app-tabs"
import { AppSessionClosed, type AppSessions } from "./app-sessions"

export const appContextNotification = "nessa/app-context"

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
}

export interface FrameBridge extends FrameBridgeLink {
  project(projectId: string | undefined): void
  tabsDrawn(drawn: boolean): void
  end(): void
}

function refusalCode(cause: unknown): string {
  if (cause instanceof NessaRpcError) return cause.code
  if (cause instanceof AppSessionClosed || cause instanceof NessaConnectionClosedError) {
    return "app_session_closed"
  }
  return "unavailable"
}

export function frameAnswer(id: string | number, answer: BridgeAnswer): unknown {
  return answer.kind === "result"
    ? { jsonrpc: "2.0", id, result: answer.result }
    : {
        jsonrpc: "2.0",
        id,
        error: {
          code: errorCodes.refused,
          message: answer.code,
          data: { code: answer.code },
        },
      }
}

export function frameBridge(
  appId: string,
  shown: BridgeShown,
  sessions: AppSessions | undefined,
  holder: string,
  tabs: FrameTabs,
  after: After = afterTimeout,
): FrameBridge {
  let state = openBridge(appId, shown, { calls: pendingLimit, bytes: retainedBytesLimit })
  let post: ((message: unknown) => void) | undefined
  let ended = false
  let keepPress = () => {}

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
          ? sessions.call(appId, call.method, call.params)
          : Promise.reject(new AppSessionClosed())
        ).then(
          (result) => answered({ kind: "result", result }),
          (cause: unknown) => answered({ kind: "error", code: refusalCode(cause) }),
        )
      } else if (effect.kind === "openTab") {
        tabs.open(effect.tab, effect.opens)
      } else if (effect.kind === "tabRefused") {
        tabs.refused(effect.code)
      } else if (effect.kind === "tabsEnded") {
        tabs.ended()
      } else if (effect.kind === "asksDropped") {
        tabs.dropped()
      } else if (effect.document === state.document) {
        post?.(
          effect.kind === "context"
            ? {
                jsonrpc: "2.0",
                method: appContextNotification,
                params: effect.context,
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
    project: (projectId) => dispatch({ type: "project", projectId }),
    pressed: () => {
      const { document } = state
      keepPress()
      dispatch({ type: "pressed", document })
      keepPress = after(pressLastsMs, () => dispatch({ type: "pressLapsed", document }))
    },
    tabsDrawn: (drawn) => dispatch({ type: "tabsDrawn", drawn }),
    heard: (id, method, params) =>
      dispatch({ type: "frameCall", document: state.document, id, method, params }),
    left: () => {
      post = undefined
      dispatch({ type: "documentLeft" })
    },
    end: () => {
      if (ended) return
      ended = true
      keepPress()
      post = undefined
      if (sessions?.release(appId, holder)) tabs.ended()
    },
  }
}
