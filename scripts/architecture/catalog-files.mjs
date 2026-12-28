import { baseRef, comparesBase } from "./eval-old-places.mjs"
import { withoutRustComments } from "./without-comments.mjs"

export const CATALOG_DIRECTORY = "catalog/"
export const CATALOG_REVISION = "catalog/revision.json"
export const CATALOG_OWNER = "crates/nessa-catalog/"
export const CATALOG_FILE = /\bmodels\.json\b|\bmodel-prices\.json\b|\bruntimes\.json\b/

const PRODUCT = [
  /^crates\/[^/]+\/src\//,
  /^crates\/[^/]+\/examples\//,
  /^crates\/[^/]+\/build\.rs$/,
  /^src-tauri\/src\//,
  /^src\//,
  /^scripts\//,
]

const NOT_PRODUCT = [
  /\.test\.(mjs|js|ts|tsx)$/,
  /^scripts\/fixtures\//,
  /\/tests?\//,
  /_tests?\.rs$/,
]

export function readsCatalogFile(path, text) {
  if (path.startsWith(CATALOG_OWNER)) return false
  if (!PRODUCT.some((pattern) => pattern.test(path))) return false
  if (NOT_PRODUCT.some((pattern) => pattern.test(path))) return false
  if (!CATALOG_FILE.test(text)) return false
  const code = path.endsWith(".rs") ? withoutRustComments(text) : text
  return CATALOG_FILE.test(code)
}

export function catalogFileFailures(sources) {
  return Object.entries(sources)
    .filter(([path, text]) => readsCatalogFile(path, text))
    .map(
      ([path]) =>
        `${path}: names a catalog file; only ${CATALOG_OWNER} reads ${CATALOG_DIRECTORY} (CATALOG-001), every other reader takes the gateway's snapshot`,
    )
}

export function catalogRevisionBase(variables, show) {
  if (!comparesBase(variables)) return null
  const ref = baseRef(variables)
  if (show(["rev-parse", "--verify", "--quiet", `${ref}^{commit}`]) === undefined)
    return variables.GITHUB_ACTIONS ? { ref, missing: true } : null
  const fork = show(["merge-base", ref, "HEAD"])?.trim() || ref
  const paths = (
    show(["ls-tree", "-r", "--name-only", fork, "--", CATALOG_DIRECTORY]) ?? ""
  )
    .split("\n")
    .filter(Boolean)
  return {
    ref,
    revision: show(["show", `${fork}:${CATALOG_REVISION}`]),
    members: catalogMembers(paths, (path) => show(["show", `${fork}:${path}`])),
  }
}

export function catalogRevisionFailures({ base, head }) {
  if (base === null) return []
  if (base.missing)
    return [
      `${CATALOG_REVISION}: ${base.ref} is not fetched, so the catalog revision cannot be compared with it; fetch the base branch before this check`,
    ]
  const changed = Object.keys({ ...base.members, ...head.members })
    .filter((path) => base.members[path] !== head.members[path])
    .sort()
  if (changed.length === 0) return []
  const revision = (text) => {
    if (text === undefined) return 0
    const value = JSON.parse(text).revision
    return Number.isSafeInteger(value) ? value : Number.NaN
  }
  const before = revision(base.revision)
  const after = revision(head.revision)
  if (after > before) return []
  return [
    `${CATALOG_REVISION}: ${changed.join(", ")} changed since ${base.ref}, so the revision must rise above ${before} (it is ${after})`,
  ]
}

export function catalogMembers(paths, read) {
  const members = {}
  for (const path of paths) {
    if (!path.startsWith(CATALOG_DIRECTORY) || path === CATALOG_REVISION) continue
    if (!path.endsWith(".json")) continue
    const text = read(path)
    if (text !== undefined) members[path] = text
  }
  return members
}
