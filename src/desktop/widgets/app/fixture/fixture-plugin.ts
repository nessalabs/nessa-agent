import type { JsonObject } from "../model/json-rpc"
import type { AppCall } from "../model/tool-call"
import type { AppWidgetPlugin } from "../../ui/plugin"
import type {
  CallRead,
  McpAppConversation,
  McpAppPorts,
  McpAppServer,
  SandboxOrigin,
  Timers,
} from "../application/ports"
import type { PageContext } from "../model/host-context"
import { appMessageText } from "../application/app-message"
import { deadlines } from "../application/bridge"
import { appMimeType } from "../model/resource"
import { appPlugin } from "../ui/app-plugin"
import { fixtureAppHtml } from "./fixture-app"
import {
  fixtureCallIdentity,
  fixtureResourceUri,
  fixtureServer,
  fixtureWidget,
} from "./fixture-widgets"

export const fixtureTools = {
  allowed: "fixture_refresh",
  hidden: "fixture_secret",
} as const

export function fixtureServerPort(html = fixtureAppHtml): McpAppServer {
  return {
    readResource: async (_address, uri) =>
      uri === fixtureResourceUri
        ? {
            kind: "ok",
            result: {
              contents: [{ uri, mimeType: appMimeType, text: html, _meta: { ui: {} } }],
            },
          }
        : { kind: "failed" },
    callTool: async (_address, tool, args) => {
      if (tool === fixtureTools.allowed)
        return {
          kind: "ok",
          result: {
            content: [{ type: "text", text: "Refreshed" }],
            structuredContent: { refreshed: args },
          },
        }
      return { kind: "refused", reason: `${tool} is not available to apps` }
    },
    release: async () => {},
    callWithin: deadlines.request,
  }
}

export const noModelForContext = "The sample has no model to give context to"

export function fixtureConversation(
  write: (
    sessionId: string,
    app: { readonly server: string; readonly tool: string },
    text: string,
  ) => Promise<void>,
): McpAppConversation {
  return {
    within: deadlines.request,
    sendMessage: async (address, content) => {
      const message = appMessageText(content)
      if (message.kind === "invalid") return message
      return write(
        address.sessionId,
        { server: address.server, tool: fixtureCall(address.sessionId).tool },
        message.text,
      ).then(
        () => ({ kind: "ok", result: {} }) as const,
        () =>
          ({ kind: "refused", reason: "The sample did not take the message" }) as const,
      )
    },
    updateModelContext: async () => ({ kind: "refused", reason: noModelForContext }),
  }
}

export function fixtureCall(sessionId: string): AppCall {
  const result: JsonObject = {
    content: [{ type: "text", text: "Three rows" }],
    structuredContent: { rows: 3 },
  }
  return {
    sessionId,
    ...fixtureCallIdentity,
    tool: "show_fixture",
    definition: { name: "show_fixture", inputSchema: { type: "object" } },
    resourceUri: fixtureResourceUri,
    phase: { kind: "done", arguments: { title: "Fixture" }, result },
  }
}

export function fixtureAppPlugin(options: {
  readonly sessionId: string
  readonly sandbox: SandboxOrigin | undefined
  readonly timers: Timers
  readonly newId: () => string
  readonly page: () => PageContext
  readonly conversation?: McpAppConversation
}): AppWidgetPlugin {
  const known: CallRead = { kind: "known", call: fixtureCall(options.sessionId) }
  const missing: CallRead = { kind: "missing" }
  const ports: McpAppPorts = {
    server: fixtureServerPort(),
    calls: {
      read: (id) => (id === fixtureWidget(options.sessionId).id ? known : missing),
      subscribe: () => () => {},
    },
    timers: options.timers,
    newId: options.newId,
    ...(options.sandbox ? { sandbox: options.sandbox } : {}),
    hostInfo: { name: "Nessa", version: "fixture" },
    page: options.page,
    ...(options.conversation ? { conversation: options.conversation } : {}),
  }
  return appPlugin({ server: fixtureServer, name: "Fixture", ports })
}
