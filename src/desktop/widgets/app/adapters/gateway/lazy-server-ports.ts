import { mcpAppDeadlines, type McpAppsApi } from "@nessa/client/internal"
import type { McpAppConversation, McpAppServer, Timers } from "../../application/ports"
import { serverPortsCode } from "./server-ports-code"

export function lazyServerPorts(
  mcpApps: McpAppsApi,
  timers: Timers,
  newId: () => string,
): { readonly server: McpAppServer; readonly conversation: McpAppConversation } {
  let loaded:
    Promise<{ server: McpAppServer; conversation: McpAppConversation }> | undefined
  const ports = () =>
    (loaded ??= serverPortsCode.request().then((module) => ({
      server: module.gatewayAppServer(mcpApps, timers.after, newId),
      conversation: module.gatewayAppConversation(mcpApps),
    })))
  return {
    server: {
      callWithin: mcpAppDeadlines.callToolMs,
      callTool: async (address, tool, args) =>
        (await ports()).server.callTool(address, tool, args),
      readResource: async (address, uri, signal) =>
        (await ports()).server.readResource(address, uri, signal),
      release: async (address) => (await ports()).server.release(address),
    },
    conversation: {
      within: mcpAppDeadlines.callToolMs,
      sendMessage: async (address, content) =>
        (await ports()).conversation.sendMessage(address, content),
      updateModelContext: async (address, context, signal) =>
        (await ports()).conversation.updateModelContext(address, context, signal),
    },
  }
}
