import { posix } from "node:path"

const desktop = "src/desktop/"

const composition = new Set([
  "src/desktop/sample-workspace.ts",
  "src/desktop/seeded-window.ts",
])

function isSample(path) {
  return (
    /\/adapters\/in-memory\//.test(path) ||
    /\/fixture\//.test(path) ||
    /^src\/desktop\/[^/]+\/sample(?:\.tsx?)?$/.test(path)
  )
}

function isTest(path) {
  return /\.test\.tsx?$/.test(path) || /(^|\/)testing(\.tsx?|\/)/.test(path)
}

function resolved(path, specifier) {
  if (!specifier.startsWith(".")) return null
  return posix.normalize(posix.join(posix.dirname(path), specifier))
}

export function sampleBoundaryViolations(path, specifiers) {
  if (
    !path.startsWith(desktop) ||
    isTest(path) ||
    isSample(path) ||
    composition.has(path)
  )
    return []
  const violations = []
  for (const specifier of specifiers) {
    const target = resolved(path, specifier)
    if (target === null || !isSample(target)) continue
    violations.push(
      `production code imports no sample code, not ${specifier}: it would put the sample back in the startup bundle (docs/design/startup-bundle.md)`,
    )
  }
  return violations
}
