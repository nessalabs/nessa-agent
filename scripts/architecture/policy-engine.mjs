import { posix } from "node:path"
import {
  hasTestCfg,
  maskRustNonCode,
  normalizedPath,
  withoutTestItems,
} from "./rust-boundaries.mjs"

export { withoutTestItems }

const ADAPTER = /(?:^|\/)cedar\//

const ENGINE = /\b(?:cedar_policy|nessa_cedar)\b/

const IMPLEMENTS =
  /\bimpl\s*(?:<[^{;]*?>\s*)?(?:(?:\w+\s*)?::\s*)*\w*PolicyEvaluator(?:\s*<[^{;]*?>)?\s*\bfor\b/

const RENAMED = /\b\w*PolicyEvaluator\s+as\s+(?!_\b)\w+/

const ATTRIBUTES = String.raw`((?:#\[[^\]]*\]\s*)*)`

const MOD = String.raw`(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*`

const DECLARATION = new RegExp(`${ATTRIBUTES}${MOD};`, "g")

export function moduleDeclarations(
  path,
  source,
  { ownsDirectory = false, testOnly = false, isTestCfg = hasTestCfg } = {},
) {
  if (!source.includes("mod")) return []
  const file = normalizedPath(path)
  const masked = maskRustNonCode(source)
  const dir = posix.dirname(file)
  const stem = posix.basename(file, ".rs")
  const owns =
    ownsDirectory || ["mod", "lib", "main"].includes(stem) ? dir : posix.join(dir, stem)
  let scanIndex = 0
  let depth = 0
  const depthAt = (target) => {
    while (scanIndex < target) {
      const c = masked.charCodeAt(scanIndex)
      if (c === 123) depth += 1
      else if (c === 125) depth = Math.max(0, depth - 1)
      scanIndex += 1
    }
    return masked.charCodeAt(target) === 125 ? Math.max(0, depth - 1) : depth
  }
  const modules = []
  for (const match of source.matchAll(DECLARATION)) {
    const at = match.index + match[0].search(/\S/)
    if (masked[at] !== source[at] || depthAt(at) !== 0) continue
    const test = isTestCfg(match[1])
    if (testOnly && !test) continue
    const pathAttribute = /#\[path\s*=\s*"([^"]+)"\s*\]/.exec(match[1])
    modules.push(
      pathAttribute
        ? [
            {
              path: posix.normalize(posix.join(dir, pathAttribute[1])),
              byPath: true,
              test,
            },
          ]
        : [
            { path: posix.join(owns, `${match[2]}.rs`), byPath: false, test },
            { path: posix.join(owns, match[2], "mod.rs"), byPath: false, test },
          ],
    )
  }
  return modules
}

export function testCodeFiles(sources, roots = [], { isTestCfg = hasTestCfg } = {}) {
  const byPath = new Set()
  for (const [path, source] of sources) {
    if (!source.includes("path")) continue
    for (const candidates of moduleDeclarations(path, source, { isTestCfg }))
      for (const candidate of candidates) if (candidate.byPath) byPath.add(candidate.path)
  }
  const declarations = new Map(
    [...sources].map(([path, source]) => [
      path,
      moduleDeclarations(path, source, {
        ownsDirectory: byPath.has(path),
        isTestCfg,
      }).flat(),
    ]),
  )
  const declared = new Set(
    [...declarations.values()].flat().map((candidate) => candidate.path),
  )
  const product = new Set()
  const queue = [
    ...new Set([
      ...roots.filter((path) => sources.has(path)),
      ...[...sources.keys()].filter((path) => !declared.has(path)),
    ]),
  ]
  for (const root of queue) product.add(root)
  while (queue.length)
    for (const candidate of declarations.get(queue.shift()))
      if (
        !candidate.test &&
        sources.has(candidate.path) &&
        !product.has(candidate.path)
      ) {
        product.add(candidate.path)
        queue.push(candidate.path)
      }
  return new Set([...sources.keys()].filter((path) => !product.has(path)))
}

export function policyEngineViolations(path, source, test = false) {
  const file = normalizedPath(path)
  if (ADAPTER.test(file)) return []
  if (
    !source.includes("cedar_policy") &&
    !source.includes("nessa_cedar") &&
    !source.includes("PolicyEvaluator")
  )
    return []
  const text = maskRustNonCode(source)
  const violations = []
  if (ENGINE.test(text))
    violations.push(
      "the cedar_policy and nessa_cedar crates are named only inside a `cedar` adapter directory; the rest of the code asks its policy port (CODING_STANDARDS.md#policy-goes-through-cedar)",
    )
  if (RENAMED.test(text))
    violations.push(
      "a policy port keeps its name: renamed, it could be implemented where this check cannot see (CODING_STANDARDS.md#policy-goes-through-cedar)",
    )
  if (!test && IMPLEMENTS.test(withoutTestItems(text)))
    violations.push(
      "a policy port is implemented by a Cedar adapter in a `cedar` directory, not by hand-written Rust (CODING_STANDARDS.md#policy-goes-through-cedar)",
    )
  return violations
}

export function policyEngineDependencyViolations(dependencies) {
  return dependencies
    .filter(
      (dependency) =>
        (dependency.name === "cedar-policy" || dependency.name === "nessa-cedar") &&
        dependency.rename,
    )
    .map(
      (dependency) =>
        `the ${dependency.name} dependency is not renamed (here \`${dependency.rename}\`), so the engine is always findable by name (CODING_STANDARDS.md#policy-goes-through-cedar)`,
    )
}
