import { mcpAppDeadlines } from "@nessa/client/internal"
import type { McpAppConversation, McpAppServer, Timers } from "../../application/ports"
import type { AppGateway } from "./app-gateway"
import { serverPortsCode } from "./server-ports-code"

export function lazyServerPorts(
  gateway: AppGateway,
  timers: Timers,
  newId: () => string,
): { readonly server: McpAppServer; readonly conversation: McpAppConversation } {
  let loaded:
    Promise<{ server: McpAppServer; conversation: McpAppConversation }> | undefined
  const ports = () =>
    (loaded ??= serverPortsCode.request().then((module) => ({
      server: module.gatewayAppServer(gateway, timers.after, newId),
      conversation: module.gatewayAppConversation(gateway),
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
