import { normalizedPath } from "./rust-boundaries.mjs"
import {
  withoutRustComments,
  withoutRustCommentsAndStrings,
} from "./without-comments.mjs"

const MAY_NAME_IT = ["crates/nessa-acp/", "crates/nessa-sdk/"]

function namesTheAdapter(source) {
  if (!source.includes("nessa_acp")) return false
  return /\bnessa_acp\b/.test(withoutRustCommentsAndStrings(source))
}

const REGISTRY = "crates/nessa-acp/src/vendors/mod.rs"
const NOT_A_PROGRAM = new Set(["discovery", "standard"])

function registryViolations(source) {
  const code = withoutRustComments(source)
  const programs = [...code.matchAll(/\bmod\s+(\w+)\s*[;{]/g)]
    .map(([, name]) => name)
    .filter((name) => !NOT_A_PROGRAM.has(name) && name !== "tests")
  return programs
    .filter((name) => {
      const named = code.match(new RegExp(String.raw`\b${name}\b`, "g")).length
      return named !== 2 || !new RegExp(String.raw`\b${name}::VENDOR\s*[,\]]`).test(code)
    })
    .map(
      (name) =>
        `${name} is one line in VENDORS and nothing else here; keep what it needs in its own module (design/features/agents/agent-programs.md, PROGRAM-003)`,
    )
}

function sharedAdapterViolations(source) {
  const [shipped] = withoutRustComments(source).split("#[cfg(test)]")
  return /\b(?:crate|super)\s*::\s*(?:\{[^;]*)?\bvendors\b|\bAgentId\s*::\s*[A-Z]{2}/.test(
    shipped,
  )
    ? [
        "shared adapter code names no agent program; ask the profile it is given (design/features/agents/agent-programs.md, PROGRAM-003)",
      ]
    : []
}

export function agentProgramViolations(path, source) {
  const file = normalizedPath(path)
  if (file === REGISTRY) return registryViolations(source)
  if (/^crates\/nessa-acp\/src\/(?!vendors\/)/.test(file))
    return sharedAdapterViolations(source)
  if (!/^crates\/[^/]+\/src\//.test(file)) return []
  if (MAY_NAME_IT.some((crate) => file.startsWith(crate))) return []
  return namesTheAdapter(source)
    ? [
        "only nessa-server wires the agent program adapter; ask a port in nessa_agent_ports for what you need from it (design/features/agents/agent-programs.md, PROGRAM-002)",
      ]
    : []
}
