import { isRustProduct } from "./rust-names.mjs"
import { withoutRustCommentsAndStrings } from "./without-comments.mjs"

const ITS_OWN = ["crates/nessa-mcp-client/", "crates/nessa-sdk/"]
const CLIENT = /\bnessa_mcp_client\b/

export function namesMcpClient(path, text, inTests = false) {
  if (inTests || !isRustProduct(path)) return false
  if (ITS_OWN.some((crate) => path.startsWith(crate))) return false
  if (!text.includes("nessa_mcp_client")) return false
  return CLIENT.test(withoutRustCommentsAndStrings(text))
}

export function mcpClientNameFailures(paths) {
  return paths.map(
    (path) =>
      `${path}: names the MCP client; take a port from nessa_agent_ports::agent_execution::mcp_servers and wire the client in nessa-server (MCPPORT-009)`,
  )
}
