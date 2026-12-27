import type { SessionTool, SessionView } from "@nessa/client/internal"
import type { CallRead, McpAppCalls } from "../../application/ports"
import { appWidget } from "../../model/app-ref"
import { isObject, type Json, type JsonObject } from "../../model/json-rpc"
import type { AppCall, CallPhase } from "../../model/tool-call"

export interface GatewayAppCalls {
  observe(view: AppCallsView): readonly string[]
  forget(conversationId: string): void
  forServer(server: string): McpAppCalls
}

export type AppCallsView = Pick<SessionView, "sessionId" | "tools">

const missing: CallRead = { kind: "missing" }

function jsonObject(text: string | undefined): JsonObject | undefined {
  if (!text) return undefined
  try {
    const value = JSON.parse(text) as Json
    return isObject(value) ? value : undefined
  } catch {
    return undefined
  }
}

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
  interface Known {
    readonly call: AppCall
    readonly read: CallRead
  }
  const conversations = new Map<string, Map<string, Known>>()
  const forgotten = new Set<string>()
  const listeners = new Map<string, Set<() => void>>()
  const keyOf = (server: string, widgetId: string) => JSON.stringify([server, widgetId])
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
