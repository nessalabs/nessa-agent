import { gatewayHttpOrigin } from "./gateway-http.js"

export function mcpResourceUrl(sessionUrl: string): string {
  return `${gatewayHttpOrigin(sessionUrl)}/mcp-resources`
}
