import { normalizedPath } from "./rust-boundaries.mjs"

const BROWSER_COMPOSITION = "src/composition/browser.tsx"

export function setupGatePlacementViolations(path, source) {
  if (normalizedPath(path) !== BROWSER_COMPOSITION) return []

  const open = source.match(/<BrowserSetupGate\b[^>]*>/)
  if (!open) {
    return [
      "the browser composition must render <BrowserSetupGate>; without it the agent chosen during setup reaches nothing",
    ]
  }
  const from = source.indexOf(open[0]) + open[0].length
  const to = source.indexOf("</BrowserSetupGate>", from)
  if (to === -1) {
    return ["<BrowserSetupGate> is opened here and never closed"]
  }

  const failures = []
  const inside = source.slice(from, to)
  if (!/<App\b/.test(inside)) {
    failures.push(
      "the panel must be rendered inside <BrowserSetupGate>, so setup is answered before a conversation can be created",
    )
  }
  if (!/\bonHandOver\b|dependencies=/.test(open[0])) {
    failures.push(
      "<BrowserSetupGate> must be given the dependencies that keep the chosen agent; without them the picker decides nothing",
    )
  }
  return failures
}
