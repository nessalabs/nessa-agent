import { normalizedPath } from "./rust-boundaries.mjs"
import { withoutComments } from "./without-comments.mjs"

const MAY_NAME_IT = ["crates/nessa-acp/", "crates/nessa-sdk/", "crates/nessa-server/"]

const ITS_MODULES = "acp|harness_process|workspace_paths"

const WHOLE_MODULE = new RegExp(
  [
    String.raw`\bnessa_acp\s*(?:::|\bas\b|;)`,
    String.raw`\bnessa_sdk\s*(?:::\s*\{\s*self\s*)?(?:\bas\b|;|::\s*\*)`,
    String.raw`\bextern\s+crate\s+nessa_(?:sdk|acp)\b`,
  ].join("|"),
)

const SDK_INFRASTRUCTURE = /\bnessa_sdk\s*::[^;]*?\binfrastructure\b(?<rest>[^;]*)/g

const NAMES_A_MODULE = new RegExp(String.raw`\b(?:${ITS_MODULES})\b`)
const HOLDS_THE_MODULE = /^\s*(?:$|[,}]|as\b|::\s*(?:\*|\{[^;]*?(?:\bself\b|\*)))/

function namesTheAdapter(code) {
  if (WHOLE_MODULE.test(code)) return true
  return [...code.matchAll(SDK_INFRASTRUCTURE)].some(
    ({ groups }) =>
      HOLDS_THE_MODULE.test(groups.rest) || NAMES_A_MODULE.test(groups.rest),
  )
}

export function agentProgramViolations(path, source) {
  const file = normalizedPath(path)
  if (!/^crates\/[^/]+\/src\//.test(file)) return []
  if (MAY_NAME_IT.some((crate) => file.startsWith(crate))) return []
  return namesTheAdapter(withoutComments(source))
    ? [
        "only nessa-server wires the agent program adapter; ask a port for what you need from it, and import what you use from nessa_sdk::infrastructure by name (design/features/agents/agent-programs.md, PROGRAM-002)",
      ]
    : []
}
