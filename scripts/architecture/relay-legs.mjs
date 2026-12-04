import { withoutTestItems } from "./policy-engine.mjs"
import { maskRustNonCode, normalizedPath } from "./rust-boundaries.mjs"

const JOINERS = new Set([
  "crates/nessa-protocol/src/relay.rs",
  "crates/nessa-protocol/src/relay/wire.rs",
])

const WRITES_CONNECT = /RelayFrame\s*::\s*Connect\s*\{[^}]*\}\s*[),]/

export function relayLegViolations(path, source, test = false) {
  const file = normalizedPath(path)
  if (test || JOINERS.has(file) || !file.startsWith("crates/")) return []
  if (!WRITES_CONNECT.test(withoutTestItems(maskRustNonCode(source)))) return []
  return [
    "a reader joins a relay only through nessa_protocol::relay::join_blocking or relay::wire::join, which own the Connect, Challenge, Credential and Proof order",
  ]
}
