import type { SessionTool, SessionView } from "@nessa/client/internal"
import type { CallRead, McpAppCalls } from "../../application/ports"
import { appWidget } from "../../model/app-ref"
import { isObject, type Json, type JsonObject } from "../../model/json-rpc"
import type { AppCall, CallPhase } from "../../model/tool-call"

/** The calls the window has seen, by server, and what each plugin reads of them. */
export interface GatewayAppCalls {
  /**
   * What a conversation's view now says of its tools. A call that declared a
   * UI is known from here on, under its server; one unchanged since the last
   * view keeps its value, and its readers are not told (C7); one the view no
   * longer reports keeps its last state (C11). Returns the servers of the app
   * calls in `tools`, so a plugin can be registered for each.
   */
  observe(view: AppCallsView): readonly string[]
  /**
   * The conversation was deleted: its calls are forgotten, their readers told,
   * and any later view of it is ignored (C11). Only for a deletion: a deleted
   * conversation's id is never used again, while a closed one reopens under
   * the same id.
   */
  forget(conversationId: string): void
  /** The calls port of `server`'s app plugin. */
  forServer(server: string): McpAppCalls
}

/** What of a conversation's view the calls are read from: its own id, and its tools. */
export type AppCallsView = Pick<SessionView, "sessionId" | "tools">

const missing: CallRead = { kind: "missing" }

/** A JSON object read from `text`, or `undefined` for anything else. */
function jsonObject(text: string | undefined): JsonObject | undefined {
  if (!text) return undefined
  try {
    const value = JSON.parse(text) as Json
    return isObject(value) ? value : undefined
  } catch {
    return undefined
  }
}

/**
 * The arguments the app is told, when they are known. The connection's
 * encoding wins over a permission review's `input`. Either missing, or not
 * one JSON object, is not yet known.
 */
function argumentsOf(tool: SessionTool): JsonObject | undefined {
  const carried = tool.mcp?.argumentsJson
  if (carried !== undefined) return jsonObject(carried)
  return jsonObject(tool.input)
}

function phaseOf(tool: SessionTool): CallPhase {
  const args = argumentsOf(tool)
  if (tool.status !== "completed" && tool.status !== "failed")
    return args === undefined ? { kind: "running" } : { kind: "running", arguments: args }
  const structuredContent = jsonObject(tool.structuredContent)
  const result: JsonObject = {
    content: tool.details ? [{ type: "text", text: tool.details }] : [],
    ...(structuredContent ? { structuredContent } : {}),
    ...(tool.status === "failed" ? { isError: true } : {}),
  }
  return { kind: "done", arguments: args ?? {}, result }
}

export function gatewayAppCall(
  conversationId: string,
  tool: SessionTool,
): { readonly server: string; readonly widgetId: string; readonly call: AppCall } | null {
  const mcp = tool.mcp
  if (!mcp?.resourceUri) return null
  return {
    server: mcp.server,
    widgetId: appWidget(mcp.server, conversationId, tool.turnId, tool.toolId).id,
    call: {
      sessionId: conversationId,
      executionId: tool.turnId,
      toolId: tool.toolId,
      tool: mcp.tool,
      resourceUri: mcp.resourceUri,
      phase: phaseOf(tool),
    },
  }
}

export function gatewayAppCalls(): GatewayAppCalls {
  /** One call as it was last read. */
  interface Known {
    readonly call: AppCall
    readonly read: CallRead
  }
  // Each conversation's calls, by server and widget id (`keyOf`).
  const conversations = new Map<string, Map<string, Known>>()
  const forgotten = new Set<string>()
  const listeners = new Map<string, Set<() => void>>()
  const keyOf = (server: string, widgetId: string) => JSON.stringify([server, widgetId])
  // Where a server's widget id is read. The conversation is the widget id's
  // own first identity, so each key lives in at most one conversation.
  const index = new Map<string, Known>()
  const tell = (keys: readonly string[]) => {
    for (const key of keys)
      for (const listener of [...(listeners.get(key) ?? [])]) listener()
  }

  return {
    observe({ sessionId: conversationId, tools }) {
      if (forgotten.has(conversationId)) return []
      let calls = conversations.get(conversationId)
      const servers = new Set<string>()
      const changed: string[] = []
      for (const tool of tools) {
        const app = gatewayAppCall(conversationId, tool)
        if (!app) continue
        servers.add(app.server)
        const key = keyOf(app.server, app.widgetId)
        const before = calls?.get(key)?.call
        // A repeat changes nothing, and tells no one (C7).
        if (before && JSON.stringify(before) === JSON.stringify(app.call)) continue
        if (!calls) conversations.set(conversationId, (calls = new Map()))
        const known: Known = { call: app.call, read: { kind: "known", call: app.call } }
        calls.set(key, known)
        index.set(key, known)
        changed.push(key)
      }
      tell(changed)
      return [...servers]
    },
    forget(conversationId) {
      forgotten.add(conversationId)
      const calls = conversations.get(conversationId)
      if (!calls) return
      conversations.delete(conversationId)
      for (const key of calls.keys()) index.delete(key)
      tell([...calls.keys()])
    },
    forServer(server) {
      return {
        read: (widgetId) => index.get(keyOf(server, widgetId))?.read ?? missing,
        subscribe: (widgetId, listener) => {
          const key = keyOf(server, widgetId)
          let set = listeners.get(key)
          if (!set) listeners.set(key, (set = new Set()))
          set.add(listener)
          return () => {
            set.delete(listener)
            if (set.size === 0) listeners.delete(key)
          }
        },
      }
    },
  }
}
