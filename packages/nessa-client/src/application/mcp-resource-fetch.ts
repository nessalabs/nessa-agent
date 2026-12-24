import { gatewayHttpOrigin } from "./gateway-http.js"

/** Where held resources are served for a session: `/mcp-resources` on the gateway's own HTTP origin. */
export function mcpResourceUrl(sessionUrl: string): string {
  return `${gatewayHttpOrigin(sessionUrl)}/mcp-resources`
}
