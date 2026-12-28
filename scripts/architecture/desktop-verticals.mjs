import { posix } from "node:path"

export const desktopVerticals = ["widgets", "workspace", "subagents", "experiments"]

const desktop = "src/desktop"

function verticalOf(path) {
  if (!path.startsWith(`${desktop}/`)) return null
  const name = path.slice(desktop.length + 1).split("/")[0]
  return desktopVerticals.includes(name) ? name : null
}

function resolved(path, specifier) {
  if (!specifier.startsWith(".")) return null
  return posix.normalize(posix.join(posix.dirname(path), specifier))
}

export function desktopVerticalViolations(path, specifiers) {
  const from = verticalOf(path)
  if (from === null) return []
  const violations = []
  for (const specifier of specifiers) {
    const target = resolved(path, specifier)
    const to = target === null ? null : verticalOf(target)
    if (to === null || to === from) continue
    if (desktopVerticals.indexOf(to) > desktopVerticals.indexOf(from))
      violations.push(
        `${from} imports no ${to}: the desktop's verticals depend widgets ← workspace ← subagents ← experiments, not ${specifier} (ADR 326)`,
      )
  }
  return violations
}
