import { posix } from "node:path"

const module = "src/desktop/split-panes"
const shared = new Set([
  "src/desktop/adapters/hold-still",
  "src/desktop/adapters/motion",
  "src/desktop/adapters/motion-preference",
  "src/desktop/ui/resize-edge",
])

function resolved(path, specifier) {
  if (!specifier.startsWith(".")) return null
  return posix
    .normalize(posix.join(posix.dirname(path), specifier))
    .replace(/\.(?:tsx?|mjs|js)$/, "")
}

const inside = (target) => target === module || target.startsWith(`${module}/`)

function publishedEntry(target) {
  const rest = target.slice(module.length)
  return (
    rest === "" ||
    rest === "/index" ||
    rest === "/testing" ||
    /^\/model\/[^/]+$/.test(rest)
  )
}

export function splitPanesBoundaryViolations(path, specifiers) {
  const ownFile = inside(path.replace(/\.[^./]+$/, ""))
  const violations = []
  for (const specifier of specifiers) {
    const target = resolved(path, specifier)
    if (target === null) continue
    if (!ownFile && inside(target) && !publishedEntry(target))
      violations.push(
        `other modules import the split-panes barrel, its model or its testing entry, not ${specifier} (ADR 253)`,
      )
    if (ownFile && !inside(target) && !shared.has(target))
      violations.push(
        `split panes import no host, only the desktop's shared parts they name: not ${specifier} (ADR 253)`,
      )
  }
  return violations
}
