import { chatAt } from "../../../model/chat-address"
import { appDocument, approvedDomains, cspPolicy } from "../model/csp"
import { sandboxMethods } from "../model/sandbox-methods"
import { appHostContext, changedContext, inlineMaxHeight } from "../model/host-context"
import {
  errorCodes,
  notify,
  refuse,
  relayError,
  reply,
  request,
  type JsonObject,
  type Outgoing,
  type RequestId,
} from "../model/json-rpc"
import {
  advance,
  firstState,
  frameOn,
  type Lifecycle,
  type LifecycleEffect,
  type LifecycleEvent,
} from "../model/lifecycle"
import {
  contentModalities,
  type AppRequest,
  type FromFrame,
  type Initialize,
} from "../model/messages"
import { requestMode } from "../model/places"
import { frameAllow, uiResource, type UiResource } from "../model/resource"
import {
  callView,
  nothingTold,
  toolNotifications,
  type AppCall,
  type CallTold,
} from "../model/tool-call"
import { blockedOrigins, firstView, type AppViewState } from "../model/app-view"
import type { HostContext, OpenPlace, WidgetPlace } from "../../model/widget-state"
import type { AppAddress, ConversationAnswer, McpAppPorts, ServerAnswer } from "./ports"

export const protocolVersion = "2026-01-26"

export const deadlines = {
  proxy: 15_000,
  initialize: 15_000,
  teardown: 3_000,
  retryRead: 1_000,
  request: 60_000,
} as const

export const pendingLimit = 16

export const busyReads = 15

export const teardownId = "nessa-teardown"

export interface BridgeOptions {
  readonly place: WidgetPlace
  readonly server: string
  readonly call: AppCall
  readonly context: HostContext
  readonly ports: McpAppPorts
  readonly post: (message: Outgoing) => void
  readonly host: {
    open(place: OpenPlace): void
    close(): void
    openSession?(sessionId: string): void
  }
  readonly onView: (view: AppViewState) => void
}

export interface AppBridge {
  receive(message: FromFrame): void
  setCall(call: AppCall): void
  setContext(context: HostContext): void
  remove(): void
  view(): AppViewState
}

const logLimit = 100

export function createAppBridge(options: BridgeOptions): AppBridge {
  const { place, ports } = options
  let lifecycle: Lifecycle = firstState
  let view: AppViewState = firstView
  let call = options.call
  let context = options.context
  let resource: UiResource | undefined
  let told: CallTold = nothingTold
  let given: JsonObject | undefined
  let cancelDeadline: (() => void) | undefined
  const pending = new Map<RequestId, () => void>()
  let logged = 0

  const address: AppAddress = {
    sessionId: call.sessionId,
    server: options.server,
    app: {
      turnId: call.executionId,
      toolId: call.toolId,
      instanceId: ports.newId(),
    },
  }
  const gone = () => lifecycle.kind === "gone"
  const mount = new AbortController()
  let asked = false
  const toServer = {
    readResource(uri: string) {
      asked = true
      return ports.server.readResource(address, uri, mount.signal)
    },
    callTool(tool: string, args: JsonObject) {
      asked = true
      return ports.server.callTool(address, tool, args)
    },
  }

  let cancelReadAgain: (() => void) | undefined
  const initialized = () => lifecycle.kind === "live" || lifecycle.kind === "ending"

  const show = (next: Partial<AppViewState>) => {
    view = { ...view, ...next, lifecycle }
    options.onView(view)
  }

  const send = (message: Outgoing) => {
    if (frameOn(lifecycle)) options.post(message)
  }

  const hostContext = () => appHostContext(place, context, ports.page(), call.definition)

  function hostCapabilities(): JsonObject {
    return {
      serverTools: {},
      serverResources: {},
      logging: {},
      sandbox: {
        permissions: resource?.permissions.microphone ? { microphone: {} } : {},
        csp: resource ? approvedDomains(resource.csp) : {},
      },
      ...(ports.links ? { openLinks: {} } : {}),
      ...(ports.downloads ? { downloadFile: {} } : {}),
      ...(ports.conversation
        ? {
            message: { ...contentModalities },
            updateModelContext: { ...contentModalities, structuredContent: {} },
          }
        : {}),
    }
  }

  function tellCall() {
    if (!initialized()) return
    const { send: messages, told: next } = toolNotifications(told, call.phase)
    told = next
    for (const message of messages) send(message)
  }

  function tellContext() {
    if (!initialized() || !given) return
    const now = hostContext()
    const changed = changedContext(given, now)
    given = now
    if (changed) send(notify("ui/notifications/host-context-changed", changed))
  }

  function run(effect: LifecycleEffect, answering?: RequestId) {
    switch (effect.kind) {
      case "send-document":
        if (resource)
          send(
            notify(sandboxMethods.resourceReady, {
              html: appDocument(resource.html, resource.csp),
              policy: cspPolicy(resource.csp),
              allow: frameAllow(resource.permissions),
              checkWithin: deadlines.initialize,
            }),
          )
        return
      case "answer-initialize":
        given = hostContext()
        if (answering !== undefined)
          send(
            reply(answering, {
              protocolVersion,
              hostInfo: { ...ports.hostInfo },
              hostCapabilities: hostCapabilities(),
              hostContext: given,
            }),
          )
        return
      case "tell-call":
        tellContext()
        tellCall()
        return
      case "send-teardown":
        send(request(teardownId, "ui/resource-teardown", {}))
        return
      case "close-place":
        options.host.close()
        return
      case "deadline":
        cancelDeadline = ports.timers.after(deadlines[effect.for], () =>
          step({ kind: "deadline" }),
        )
        return
    }
  }

  function step(event: LifecycleEvent, answering?: RequestId) {
    const before = lifecycle
    const next = advance(lifecycle, event)
    if (next.state === before) return
    cancelDeadline?.()
    cancelDeadline = undefined
    lifecycle = next.state
    if (lifecycle.kind === "gone") {
      for (const cancel of pending.values()) cancel()
      pending.clear()
      cancelReadAgain?.()
    }
    if (
      (lifecycle.kind === "failed" || lifecycle.kind === "gone") &&
      !mount.signal.aborted
    ) {
      mount.abort()
      if (asked)
        ports.server.release(address).catch((error: unknown) => {
          console.error("An MCP App's release failed", error)
        })
    }
    show({})
    for (const effect of next.effects) run(effect, answering)
  }

  function answerServer(id: RequestId, answer: ServerAnswer) {
    switch (answer.kind) {
      case "ok":
        return send(reply(id, answer.result))
      case "refused":
        return send(refuse(id, errorCodes.refused, answer.reason))
      case "server-gone":
        if (!view.serverGone) show({ serverGone: true })
        return send(refuse(id, errorCodes.refused, "The app's server has stopped"))
      case "busy":
        return send(refuse(id, errorCodes.refused, "Too many requests at once"))
      case "failed":
        return answer.error
          ? send(relayError(id, answer.error))
          : send(refuse(id, errorCodes.internal, "The request failed"))
    }
  }

  function answerUncertain(id: RequestId, serverGone: boolean) {
    if (serverGone && !view.serverGone) show({ serverGone: true })
    return send(refuse(id, errorCodes.internal, "The request failed"))
  }

  function answerMessage(id: RequestId, answer: ConversationAnswer) {
    switch (answer.kind) {
      case "ok":
        return ok(id)
      case "invalid":
        return send(refuse(id, errorCodes.invalidParams, answer.reason))
      case "uncertain":
        return answerUncertain(id, answer.serverGone)
      case "refused":
      case "busy":
        return declined(id)
      case "server-gone":
        if (!view.serverGone) show({ serverGone: true })
        return declined(id)
      case "failed":
        return send(refuse(id, errorCodes.internal, "The request failed"))
    }
  }

  function answerContext(id: RequestId, answer: ConversationAnswer) {
    switch (answer.kind) {
      case "ok":
        return ok(id)
      case "invalid":
        return send(refuse(id, errorCodes.invalidParams, answer.reason))
      case "uncertain":
        return answerUncertain(id, answer.serverGone)
      default:
        return answerServer(id, answer)
    }
  }

  function settle<T>(
    id: RequestId,
    work: (signal: AbortSignal) => Promise<T>,
    answer: (value: T) => void,
    within: number = deadlines.request,
  ) {
    const request = new AbortController()
    const released = () => request.abort()
    mount.signal.addEventListener("abort", released, { once: true })
    const stopDeadline = ports.timers.after(within, () => {
      if (settled()) send(refuse(id, errorCodes.internal, "The request timed out"))
    })
    function settled() {
      if (!pending.has(id)) return false
      pending.get(id)?.()
      pending.delete(id)
      return true
    }
    pending.set(id, () => {
      stopDeadline()
      mount.signal.removeEventListener("abort", released)
      request.abort()
    })
    work(request.signal)
      .catch((error: unknown) => {
        console.error("An MCP App port failed", error)
        return undefined
      })
      .then((value) => {
        if (!settled()) return
        if (value === undefined)
          send(refuse(id, errorCodes.internal, "The request failed"))
        else answer(value)
      })
  }

  const ok = (id: RequestId) => send(reply(id, {}))
  const declined = (id: RequestId) => send(reply(id, { isError: true }))
  const unsupported = (id: RequestId) =>
    send(refuse(id, errorCodes.methodNotFound, "Not offered by this host"))

  function handle(id: RequestId, message: AppRequest, initialize: Initialize) {
    switch (message.method) {
      case "ui/initialize":
        return send(refuse(id, errorCodes.invalidRequest, "Already initialized"))
      case "ping":
        return ok(id)
      case "tools/call":
        return settle(
          id,
          () => toServer.callTool(message.tool, message.arguments),
          (answer) => answerServer(id, answer),
          ports.server.callWithin,
        )
      case "resources/read":
        return settle(
          id,
          () => toServer.readResource(message.uri),
          (answer) => answerServer(id, answer),
        )
      case "ui/message": {
        const conversation = ports.conversation
        if (!conversation) return unsupported(id)
        return settle(
          id,
          () => conversation.sendMessage(address, message.content),
          (answer) => answerMessage(id, answer),
          conversation.within,
        )
      }
      case "ui/update-model-context": {
        const conversation = ports.conversation
        if (!conversation) return unsupported(id)
        const update = {
          ...(message.content ? { content: message.content } : {}),
          ...(message.structuredContent
            ? { structuredContent: message.structuredContent }
            : {}),
        }
        return settle(
          id,
          (signal) => conversation.updateModelContext(address, update, signal),
          (answer) => answerContext(id, answer),
          conversation.within,
        )
      }
      case "ui/open-link": {
        const session = chatAt(message.url)
        if (session !== undefined) {
          const openSession = options.host.openSession
          if (!openSession) return unsupported(id)
          openSession(session)
          return ok(id)
        }
        const links = ports.links
        if (!links) return unsupported(id)
        const url = webUrl(message.url)
        if (url === undefined)
          return send(refuse(id, errorCodes.invalidParams, "Invalid URL"))
        return settle(
          id,
          () => links.open(url),
          (done) => (done === "done" ? ok(id) : declined(id)),
        )
      }
      case "ui/download-file": {
        const downloads = ports.downloads
        if (!downloads) return unsupported(id)
        return settle(
          id,
          () => downloads.download(message.contents),
          (done) => (done === "done" ? ok(id) : declined(id)),
        )
      }
      case "ui/request-display-mode": {
        const decision = requestMode(place, message.mode, initialize.displayModes)
        send(reply(id, { mode: decision.answer }))
        if (decision.open) options.host.open(decision.open)
        return
      }
    }
  }

  function receiveRequest(id: RequestId, message: AppRequest) {
    if (message.method === "ui/initialize" && lifecycle.kind === "loading")
      return step({ kind: "initialize", initialize: message.initialize }, id)
    if (lifecycle.kind === "live" || lifecycle.kind === "ending") {
      if (pending.has(id))
        return console.warn(`[mcp app ${options.server}] a pending id again`)
      if (pending.size >= pendingLimit)
        return send(refuse(id, errorCodes.refused, "Too many requests"))
      return handle(id, message, lifecycle.initialize)
    }
    if (message.method === "ping") return ok(id)
    if (message.method === "ui/initialize" && lifecycle.kind === "initializing")
      return send(refuse(id, errorCodes.invalidRequest, "Already initialized"))
    return send(refuse(id, errorCodes.notInitialized, "Not initialized"))
  }

  function receive(message: FromFrame) {
    if (gone()) return
    switch (message.kind) {
      case "ignored":
        return
      case "refused":
        return send(refuse(message.id, message.code, message.message))
      case "answer":
        if (message.id === teardownId) step({ kind: "teardown-answered" })
        return
      case "request":
        return receiveRequest(message.id, message.request)
      case "notification": {
        const note = message.notification
        switch (note.method) {
          case sandboxMethods.proxyReady:
            return step({ kind: "proxy-ready" })
          case sandboxMethods.appLeft:
            return step({ kind: "app-left" })
          case "ui/notifications/initialized":
            return step({ kind: "initialized" })
          case "ui/notifications/request-teardown":
            return step({ kind: "request-teardown", place })
          case "ui/notifications/size-changed":
            if (place !== "inline" || !initialized() || note.height === undefined) return
            {
              const height = Math.min(Math.ceil(note.height), inlineMaxHeight)
              return height === view.height ? undefined : show({ height })
            }
          case sandboxMethods.cspViolation: {
            if (lifecycle.kind === "reading" || lifecycle.kind === "proxy") return
            const { origin } = note
            const known =
              origin === undefined ||
              view.blocked.includes(origin) ||
              view.blocked.length >= blockedOrigins
            if (known && view.anyBlocked) return
            return show({
              anyBlocked: true,
              ...(known ? {} : { blocked: [...view.blocked, origin] }),
            })
          }
          case "notifications/message":
            if (logged++ < logLimit)
              console.info(`[mcp app ${options.server}] ${note.level}`)
            return
        }
      }
    }
  }

  options.onView(view)
  if (ports.sandbox) readResource(busyReads)
  else step({ kind: "read", outcome: "unloadable" })
  function readResource(reads: number) {
    toServer
      .readResource(call.resourceUri)
      .catch((error: unknown) => {
        console.error("An MCP App port failed", error)
        return { kind: "failed" } as const
      })
      .then((answer) => {
        if (gone()) return
        if (answer.kind === "busy" && reads > 1) {
          cancelReadAgain = ports.timers.after(deadlines.retryRead, () => {
            cancelReadAgain = undefined
            readResource(reads - 1)
          })
          return
        }
        if (answer.kind === "ok") resource = uiResource(answer.result, call.resourceUri)
        step({
          kind: "read",
          outcome:
            answer.kind === "server-gone"
              ? "server-gone"
              : resource
                ? "html"
                : "unloadable",
        })
      })
  }

  return {
    receive,
    setCall(next) {
      if (callView(next) !== callView(call))
        return console.warn(`[mcp app ${options.server}] another call for this view`)
      call = next
      tellCall()
    },
    setContext(next) {
      context = next
      tellContext()
    },
    remove() {
      step({ kind: "removed" })
    },
    view: () => view,
  }
}

function webUrl(url: string): string | undefined {
  try {
    const parsed = new URL(url)
    return parsed.protocol === "http:" || parsed.protocol === "https:"
      ? parsed.href
      : undefined
  } catch {
    return undefined
  }
}
