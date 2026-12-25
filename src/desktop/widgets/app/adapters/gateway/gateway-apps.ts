import type { DesktopWidgetRegistry } from "../../../ui/plugin"
import type { McpAppPorts } from "../../application/ports"
import { appPluginId } from "../../model/app-ref"
import { appPlugin } from "../../ui/app-plugin"
import type { AppGateway } from "./app-gateway"
import { gatewayAppCalls, type AppCallsView } from "./app-calls"
import { lazyServerPorts } from "./lazy-server-ports"

/**
 * What every server's app shares: everything in its ports but its calls, its
 * server and its conversation, which are the gateway's.
 */
export type SharedAppPorts = Omit<McpAppPorts, "calls" | "server" | "conversation">

export interface GatewayApps {
  /** What a conversation's view now says of its tools (`GatewayAppCalls.observe`). */
  observe(view: AppCallsView): void
  /** The conversation was deleted: its apps' calls with it (`GatewayAppCalls.forget`). */
  forget(conversationId: string): void
}

export function gatewayApps(options: {
  readonly registry: DesktopWidgetRegistry
  readonly gateway: AppGateway
  readonly ports: SharedAppPorts
}): GatewayApps {
  const calls = gatewayAppCalls()
  const { server, conversation } = lazyServerPorts(
    options.gateway,
    options.ports.timers,
    options.ports.newId,
  )
  return {
    observe(view) {
      for (const name of calls.observe(view)) {
        // A server's app is registered once (C8); a plugin already under its
        // id — this one, or composition's — is left as it is.
        if (options.registry.plugin(appPluginId(name))) continue
        options.registry.register(
          appPlugin({
            server: name,
            name,
            ports: {
              ...options.ports,
              server,
              conversation,
              calls: calls.forServer(name),
            },
          }),
        )
      }
    },
    forget: (conversationId) => calls.forget(conversationId),
  }
}
