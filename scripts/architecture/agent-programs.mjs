import { normalizedPath } from "./rust-boundaries.mjs"
import { withoutRustComments } from "./without-comments.mjs"

const MAY_NAME_IT = ["crates/nessa-acp/", "crates/nessa-sdk/", "crates/nessa-server/"]

const ITS_MODULES = new Set(["acp", "harness_process", "workspace_paths"])

function readPaths(tokens, at, before) {
  if (tokens[at] === "{") {
    const paths = []
    at += 1
    while (at < tokens.length && tokens[at] !== "}") {
      if (tokens[at] === ",") {
        at += 1
        continue
      }
      const read = readPaths(tokens, at, before)
      paths.push(...read.paths)
      at = Math.max(read.at, at + 1)
    }
    return { paths, at: at + 1 }
  }
  const path = tokens[at] === "self" ? before : [...before, tokens[at]]
  at += 1
  if (tokens[at] === "::" && /^(?:[\w{*])/.test(tokens[at + 1] ?? ""))
    return readPaths(tokens, at + 1, path)
  if (tokens[at] === "as") at += 2
  return { paths: [path], at }
}

function holdsTheAdapter([, layer, module]) {
  if (layer === undefined || layer === "*") return true
  if (layer !== "infrastructure") return false
  return module === undefined || module === "*" || ITS_MODULES.has(module)
}

function namesTheAdapter(source) {
  const code = withoutRustComments(source)
  if (!/\bnessa_(?:acp|sdk)\b/.test(code)) return false
  const tokens = code.match(
    /r(#*)"[\s\S]*?"\1|"(?:\\[\s\S]|[^"\\])*"|'(?:\\.[^']*|[^\\'])'|\w+|::|\S/g,
  )
  return tokens.some((token, at) => {
    if (token === "nessa_acp") return true
    if (token !== "nessa_sdk") return false
    return readPaths(tokens, at, []).paths.some(holdsTheAdapter)
  })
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
        "only nessa-server wires the agent program adapter; ask a port for what you need from it, and import what you use from nessa_sdk::infrastructure by name (design/features/agents/agent-programs.md, PROGRAM-002)",
      ]
    : []
}
