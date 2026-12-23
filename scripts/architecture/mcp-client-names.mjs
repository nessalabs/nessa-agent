import { withoutRustCommentsAndStrings } from "./without-comments.mjs"

const COMPOSITION = [
  "crates/nessa-mcp-client/",
  "crates/nessa-sdk/",
  "crates/nessa-server/",
]
const PRODUCT = [
  /^crates\/[^/]+\/(src|examples|benches)\//,
  /^crates\/[^/]+\/build\.rs$/,
  /^src-tauri\/src\//,
]
const CLIENT = /\bnessa_mcp_client\b/
const SDK = /\bnessa_sdk\b/g

function entries(text) {
  if (!text.startsWith("{")) return [text]
  const found = []
  let depth = 0
  let start = 1
  for (let i = 0; i < text.length; i++) {
    if (text[i] === "{") depth++
    else if (text[i] === "}") depth--
    if (depth === 0 || (depth === 1 && text[i] === ",")) {
      found.push(text.slice(start, i))
      start = i + 1
    }
    if (depth === 0) break
  }
  return found.map((entry) => entry.trim())
}

function reaches(rest, [name, ...inward]) {
  const below = /^\s*::\s*/.exec(rest)
  if (!below) return /^\s*(?:as\b|[,;}]|$)/.test(rest)
  return entries(rest.slice(below[0].length)).some((entry) => {
    if (/^(?:\*|self\b)/.test(entry)) return true
    const named = /^\w+/.exec(entry)?.[0]
    if (named !== name) return false
    return inward.length === 0 || reaches(entry.slice(named.length), inward)
  })
}

export function namesMcpClient(path, text, inTests = false) {
  if (inTests || !path.endsWith(".rs")) return false
  if (!PRODUCT.some((pattern) => pattern.test(path))) return false
  if (COMPOSITION.some((crate) => path.startsWith(crate))) return false
  const code = withoutRustCommentsAndStrings(text)
  return (
    CLIENT.test(code) ||
    [...code.matchAll(SDK)].some((match) =>
      reaches(code.slice(match.index + match[0].length), ["infrastructure", "mcp"]),
    )
  )
}

export function mcpClientNameFailures(paths) {
  return paths.map(
    (path) =>
      `${path}: names the MCP client; take a port from nessa_agent_engine::agent_execution::mcp_servers and wire the client in nessa-server (MCPPORT-009)`,
  )
}
