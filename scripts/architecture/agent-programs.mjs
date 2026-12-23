import { normalizedPath } from "./rust-boundaries.mjs"
import { withoutComments } from "./without-comments.mjs"

const MAY_NAME_IT = ["crates/nessa-acp/", "crates/nessa-sdk/", "crates/nessa-server/"]

const ADAPTER = /\bnessa_acp\s*::|\bnessa_sdk\s*::[^;]*?\b(?:acp|harness_process)\b/

export function agentProgramViolations(path, source) {
  const file = normalizedPath(path)
  if (!/^crates\/[^/]+\/src\//.test(file)) return []
  if (MAY_NAME_IT.some((crate) => file.startsWith(crate))) return []
  return ADAPTER.test(withoutComments(source, "rust"))
    ? [
        "only nessa-server wires the agent program adapter; ask a port for what you need from it (design/features/agents/agent-programs.md, PROGRAM-002)",
      ]
    : []
}
