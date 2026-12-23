import { isRustProduct, namesRustPath } from "./rust-names.mjs"
import { withoutRustCommentsAndStrings } from "./without-comments.mjs"

const COMPOSITION = [
  "crates/nessa-mcp-client/",
  "crates/nessa-sdk/",
  "crates/nessa-server/",
]
const CLIENT = /\bnessa_mcp_client\b/

export function namesMcpClient(path, text, inTests = false) {
  if (inTests || !isRustProduct(path)) return false
  if (COMPOSITION.some((crate) => path.startsWith(crate))) return false
  const code = withoutRustCommentsAndStrings(text)
  return CLIENT.test(code) || namesRustPath(code, "nessa_sdk", ["infrastructure", "mcp"])
}

export function mcpClientNameFailures(paths) {
  return paths.map(
    (path) =>
      `${path}: names the MCP client; take a port from nessa_agent_ports::agent_execution::mcp_servers and wire the client in nessa-server (MCPPORT-009)`,
  )
}
