import { withoutTestItems } from "./policy-engine.mjs"
import { maskRustNonCode, normalizedPath } from "./rust-boundaries.mjs"

const JOINERS = new Set([
  "crates/nessa-protocol/src/relay.rs",
  "crates/nessa-protocol/src/relay/wire.rs",
])

const READER_FRAME = /RelayFrame\s*::\s*Connect\b\s*(?:\{[^}]*\})?/g
const PATTERN_END = /^\s*(?:=>|\||=(?!=)|\.\s*encode\s*\(\s*\)\s*\.\s*len\b)/
const IMPORTED = /\buse\s[^;]*RelayFrame\s*::\s*(?:\{[^;]*)?\bConnect\b/

function builds(code) {
  for (const match of code.matchAll(READER_FRAME)) {
    const after = code.slice(match.index + match[0].length)
    if (!PATTERN_END.test(after)) return true
  }
  return false
}

export function relayLegViolations(path, source, test = false) {
  const file = normalizedPath(path)
  if (test || JOINERS.has(file) || !file.startsWith("crates/")) return []
  if (!source.includes("RelayFrame")) return []
  const code = withoutTestItems(maskRustNonCode(source))
  if (!builds(code) && !IMPORTED.test(code)) return []
  return [
    "a reader joins a relay only through nessa_protocol::relay::join_blocking or relay::wire::join, which own the order from Connect to Joined, a guest's Credential and Proof included",
  ]
}
