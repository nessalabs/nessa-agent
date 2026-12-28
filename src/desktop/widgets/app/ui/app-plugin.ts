import type { AppWidgetPlugin } from "../../ui/plugin"
import type { McpAppPorts } from "../application/ports"
import { appPluginId } from "../model/app-ref"

export function appPlugin(options: {
  readonly server: string
  readonly name: string
  readonly ports: McpAppPorts
}): AppWidgetPlugin {
  return {
    kind: "app",
    id: appPluginId(options.server),
    name: options.name,
    server: options.server,
    ports: options.ports,
  }
}
