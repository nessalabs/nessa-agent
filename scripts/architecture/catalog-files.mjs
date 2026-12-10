import { withoutRustComments } from "./without-comments.mjs"

export const CATALOG_DIRECTORY = "catalog/"
export const CATALOG_REVISION = "catalog/revision.json"
export const CATALOG_OWNER = "crates/nessa-catalog/"
export const CATALOG_FILE =
  /\bmodels\.json\b|\bmodel-prices\.json\b|\bruntimes\.json\b|\bfixture-agent\.json\b/

const PRODUCT = [
  /^crates\/[^/]+\/src\//,
  /^crates\/[^/]+\/examples\//,
  /^src-tauri\/src\//,
  /^scripts\//,
]

const NOT_PRODUCT = [
  /\.test\.(mjs|ts)$/,
  /^scripts\/fixtures\//,
  /\/tests?\//,
  /_tests?\.rs$/,
]

export function readsCatalogFile(path, text) {
  if (path.startsWith(CATALOG_OWNER)) return false
  if (!PRODUCT.some((pattern) => pattern.test(path))) return false
  if (NOT_PRODUCT.some((pattern) => pattern.test(path))) return false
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

export function catalogRevisionFailures({ base, head }) {
  if (base === null) return []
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
