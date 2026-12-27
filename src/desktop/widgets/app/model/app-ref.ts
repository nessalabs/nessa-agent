import type { WidgetRef } from "../../model/widget-ref"

export function appPluginId(server: string): string {
  return `mcp:${server}`
}

export function isAppPluginId(plugin: string): boolean {
  return plugin.startsWith("mcp:")
}

export function appWidget(
  server: string,
  sessionId: string,
  executionId: string,
  toolId: string,
): WidgetRef {
  return {
    plugin: appPluginId(server),
    id: JSON.stringify([sessionId, executionId, toolId]),
  }
}
