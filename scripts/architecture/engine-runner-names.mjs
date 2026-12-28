import { isRustProduct, namesRustPath } from "./rust-names.mjs"
import { withoutRustCommentsAndStrings } from "./without-comments.mjs"

const ENGINE = [
  "crates/nessa-agent-domain/",
  "crates/nessa-agent-engine/",
  "crates/nessa-agent-ports/",
]
const HOLDERS = ["nessa_agent_domain", "nessa_agent_ports"]

export function namesEngineRunner(path, text, inTests = false) {
  if (inTests || !isRustProduct(path)) return false
  if (ENGINE.some((crate) => path.startsWith(crate))) return false
  if (!text.includes("nessa_agent_domain") && !text.includes("nessa_agent_ports"))
    return false
  const code = withoutRustCommentsAndStrings(text)
  return HOLDERS.some((crate) => namesRustPath(code, crate, ["runner"]))
}

export function engineRunnerNameFailures(paths) {
  return paths.map(
    (path) =>
      `${path}: names a \`runner\` module; what it makes states that the engine did something, so only nessa-agent-engine and tests may use it`,
  )
}
