import { posix, relative } from "node:path"
import { maskRustNonCode, normalizedPath } from "./rust-boundaries.mjs"

export const LEGACY_CORE_EXEMPTIONS = new Map([
  [
    "nessa-client-core",
    "pre-existing stateful client library with I/O dependencies; shrinking legacy exemption",
  ],
])

const CORE_CRATE = /^nessa-.+-core$/
const CORE_PROOF_FILE = /^crates\/(nessa-[^/]+-core)\/src\/.*_proofs\.rs$/
const ATTRIBUTES = String.raw`((?:#\[[^\]]*\]\s*)*)`
const MOD = String.raw`(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*`
const DECLARATION = new RegExp(`${ATTRIBUTES}${MOD};`, "g")

export function isCoreCrate(name) {
  return CORE_CRATE.test(name)
}

function kaniOnlyCfg(predicate) {
  const text = predicate.trim()
  if (text === "kani") return true
  const all = /^all\s*\(([\s\S]*)\)$/.exec(text)
  if (!all) return false
  const operands = []
  let depth = 0
  let start = 0
  for (let index = 0; index < all[1].length; index += 1) {
    const char = all[1][index]
    if (char === "(") depth += 1
    else if (char === ")") depth -= 1
    else if (char === "," && depth === 0) {
      operands.push(all[1].slice(start, index))
      start = index + 1
    }
  }
  operands.push(all[1].slice(start))
  return operands.some(kaniOnlyCfg)
}

function hasKaniCfg(attributes) {
  for (const [, predicate] of attributes.matchAll(/#\[\s*cfg\s*\(([^\]]*)\)\s*\]/g))
    if (kaniOnlyCfg(predicate)) return true
  return false
}

function braceDepths(text) {
  const depths = new Array(text.length)
  let depth = 0
  for (let index = 0; index < text.length; index += 1) {
    if (text[index] === "}") depth = Math.max(0, depth - 1)
    depths[index] = depth
    if (text[index] === "{") depth += 1
  }
  return depths
}

function moduleDeclarations(path, source, { ownsDirectory = false } = {}) {
  const file = normalizedPath(path)
  const masked = maskRustNonCode(source)
  const dir = posix.dirname(file)
  const stem = posix.basename(file, ".rs")
  const owns =
    ownsDirectory || ["mod", "lib", "main"].includes(stem) ? dir : posix.join(dir, stem)
  const depth = braceDepths(masked)
  const modules = []
  for (const match of masked.matchAll(DECLARATION)) {
    const at = match.index + match[0].search(/\S/)
    if (depth[at] !== 0) continue
    const kani = hasKaniCfg(match[1])
    const rawAttributes = source.slice(match.index, match.index + match[1].length)
    const pathAttribute = /#\[path\s*=\s*"([^"]+)"\s*\]/.exec(rawAttributes)
    modules.push(
      pathAttribute
        ? [
            {
              path: posix.normalize(posix.join(dir, pathAttribute[1])),
              byPath: true,
              kani,
            },
          ]
        : [
            { path: posix.join(owns, `${match[2]}.rs`), byPath: false, kani },
            { path: posix.join(owns, match[2], "mod.rs"), byPath: false, kani },
          ],
    )
  }
  return modules
}

function manifestPath(pkg, root) {
  if (!pkg.manifest_path) return `crates/${pkg.name}/Cargo.toml`
  return root
    ? normalizedPath(relative(root, pkg.manifest_path))
    : normalizedPath(pkg.manifest_path)
}

export function coreCrateDependencyViolations(packages, root) {
  const violations = []
  for (const pkg of packages) {
    if (!isCoreCrate(pkg.name) || LEGACY_CORE_EXEMPTIONS.has(pkg.name)) continue
    const normalDeps = (pkg.dependencies ?? [])
      .filter((dep) => dep.kind == null)
      .map((dep) => dep.name)
      .sort()
    if (normalDeps.length > 0) {
      violations.push(
        `${manifestPath(pkg, root)}: nessa-*-core crate ${pkg.name} must have zero normal [dependencies] for Kani-readiness and bounded-context isolation (found: ${normalDeps.join(", ")})`,
      )
    }
  }
  return violations
}

export function coreProofGatingViolations(rustSources) {
  const normalized = new Map(
    [...rustSources].map(([path, source]) => [normalizedPath(path), source]),
  )
  const proofFiles = [...normalized.keys()].filter((path) => CORE_PROOF_FILE.test(path))
  if (proofFiles.length === 0) return []

  const byPath = new Set()
  for (const [path, source] of normalized) {
    if (!path.startsWith("crates/")) continue
    for (const candidates of moduleDeclarations(path, source))
      for (const candidate of candidates) if (candidate.byPath) byPath.add(candidate.path)
  }

  const gatedBy = new Map(proofFiles.map((file) => [file, []]))
  const ungatedBy = new Map(proofFiles.map((file) => [file, []]))

  for (const [path, source] of normalized) {
    if (!/^crates\/nessa-[^/]+-core\/src\//.test(path)) continue
    const candidates = moduleDeclarations(path, source, {
      ownsDirectory: byPath.has(path),
    }).flat()
    for (const candidate of candidates) {
      if (!gatedBy.has(candidate.path)) continue
      if (candidate.kani) gatedBy.get(candidate.path).push(path)
      else ungatedBy.get(candidate.path).push(path)
    }
  }

  const violations = []
  for (const proofFile of proofFiles.sort()) {
    const ungated = ungatedBy.get(proofFile)
    if (ungated.length > 0) {
      for (const declarer of ungated.sort()) {
        violations.push(
          `${declarer}: proof module ${proofFile} must be gated behind #[cfg(kani)]`,
        )
      }
      continue
    }
    if (gatedBy.get(proofFile).length === 0) {
      violations.push(
        `${proofFile}: proof file in a nessa-*-core crate must be declared behind #[cfg(kani)]`,
      )
    }
  }
  return violations
}

export function coreCrateViolations(packages, rustSources = new Map(), root = undefined) {
  return [
    ...coreCrateDependencyViolations(packages, root),
    ...coreProofGatingViolations(rustSources),
  ]
}
