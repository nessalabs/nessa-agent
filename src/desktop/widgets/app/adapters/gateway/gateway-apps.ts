import type { DesktopWidgetRegistry } from "../../../ui/plugin"
import type { McpAppPorts } from "../../application/ports"
import { appPluginId } from "../../model/app-ref"
import { appPlugin } from "../../ui/app-plugin"
import type { AppGateway } from "./app-gateway"
import { gatewayAppCalls, type AppCallsView } from "./app-calls"
import { lazyServerPorts } from "./lazy-server-ports"

export type SharedAppPorts = Omit<McpAppPorts, "calls" | "server" | "conversation">

export interface GatewayApps {
  observe(view: AppCallsView): void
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
