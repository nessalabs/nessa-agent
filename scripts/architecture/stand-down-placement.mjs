import { normalizedPath } from "./rust-boundaries.mjs"

const DEV_AGENT_CONFIG = "scripts/dev-agent-config.mjs"

export function standDownPlacementViolations(path, source) {
  if (normalizedPath(path) !== DEV_AGENT_CONFIG) return []

  const guard = source.search(/^if \(.*\bimport\.meta\.url\b.*\) \{$/m)
  const body = guard === -1 ? source : source.slice(0, guard)

  const failures = []
  if (guard === -1) {
    failures.push(
      "this script must keep its one process-ending block behind an import.meta.url guard, so importing it runs nothing",
    )
  }
  if (/\bprocess\.exit\b/.test(body)) {
    failures.push(
      "process.exit belongs only in this script's entry point; below it, a stand-down ends the node --test run that called it and its remaining tests are reported as passing",
    )
  }
  return failures
}
