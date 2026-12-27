import { dirname, posix } from "node:path"
import { withoutTestItems } from "./policy-engine.mjs"
import { maskRustNonCode, normalizedPath } from "./rust-boundaries.mjs"

export const VENDOR_CRATES = [
  "rusqlite",
  "tokio_postgres",
  "postgres",
  "sqlx",
  "deadpool",
  "deadpool_postgres",
  "aws_\\w+",
  "azure_\\w+",
  "google_cloud_\\w+",
  "openidconnect",
  "jsonwebtoken",
  "async_openai",
  "kube",
  "k8s_openapi",
  "bollard",
  "s3",
  "object_store",
  "workos",
  "cloudflare",
  "e2b",
]

export const ADAPTER_METADATA =
  /^\[package\.metadata\.nessa\][^[]*^\s*adapter\s*=\s*true\s*$/m

export function adapterCrates(manifests) {
  const crates = []
  for (const [path, manifest] of manifests) {
    const root = crateRoot(normalizedPath(path))
    if (root && ADAPTER_METADATA.test(manifest)) crates.push(root)
  }
  return crates.sort()
}

export const EVENT_STREAM_TABLES = /\bevent_(?:records|streams|stream_names)\b/

function crateRoot(path) {
  const match = /^(crates\/[^/]+|src-tauri)\//.exec(path)
  return match ? match[1] : null
}

export function adapterPath(path, adapters = []) {
  path = normalizedPath(path)
  const root = crateRoot(path)
  if (root && adapters.includes(root)) return true
  if (path.startsWith("crates/nessa-server/src/composition/")) return true
  if (/\/(?:domain|application)(?:\/|\.rs$)/.test(path)) return false
  return /\/(?:adapters|infrastructure)(?:\/|\.rs$)/.test(path)
}

const FRONT = "crates/nessa-sdk/src/lib.rs"

const aliases = (adapters) =>
  adapters.map((root) => root.replace(/^crates\//, "").replaceAll("-", "_"))
const vendorNames = (adapters) => [...VENDOR_CRATES, ...aliases(adapters)].join("|")
const vendorUse = (adapters) =>
  new RegExp(
    `(?:^|[^A-Za-z0-9_:])(?:::)?(${vendorNames(adapters)})\\s*::|\\buse\\s+(?:::)?(${vendorNames(adapters)})\\b|\\bextern\\s+crate\\s+(${vendorNames(adapters)})\\b`,
    "gm",
  )
const sqlInclude =
  /include_(?:str|bytes)!\s*[([{]\s*(?:"([^"]+\.sql)"|r(#*)"([^"]+\.sql)"\2)\s*[)\]}]/g

function lineOf(source, index) {
  return source.slice(0, index).split("\n").length
}

export function vendorPlacementViolations(path, source, adapters = [], test = false) {
  path = normalizedPath(path)
  const violations = []
  if (!test && !adapterPath(path, adapters)) {
    const masked = withoutTestItems(maskRustNonCode(source))
    for (const match of masked.matchAll(vendorUse(path === FRONT ? [] : adapters))) {
      const name = match[1] ?? match[2] ?? match[3]
      violations.push({
        path,
        line: lineOf(masked, match.index),
        rule: "vendor",
        message: `${name} is a vendor or adapter crate; name it only in an adapter crate, an adapters/ or infrastructure/ module, or crates/nessa-server/src/composition/ (ADR 1705)`,
      })
    }
  }
  const tables = EVENT_STREAM_TABLES.exec(source)
  if (tables) {
    violations.push({
      path,
      line: lineOf(source, tables.index),
      rule: "event-stream-tables",
      message: `${tables[0]} is the event-stream crate's private table; read records through EventStore, never its tables (ADR 1705)`,
    })
  }
  const root = crateRoot(path)
  const code = maskRustNonCode(source)
  for (const match of source.matchAll(sqlInclude)) {
    if (!code.startsWith("include_", match.index)) continue
    const target = posix.normalize(posix.join(dirname(path), match[1] ?? match[3]))
    if (root && target.startsWith(`${root}/`)) continue
    violations.push({
      path,
      line: lineOf(source, match.index),
      rule: "foreign-schema",
      message: `${target} belongs to another crate; an adapter reads only its own crate's schema (ADR 1705)`,
    })
  }
  return violations
}

export function cargoRenameViolations(path, manifest, adapters = []) {
  path = normalizedPath(path)
  const root = crateRoot(path)
  if (root && adapters.includes(root)) return []
  const vendorPackage = new RegExp(`^(?:${vendorNames(adapters)})$`)
  const violations = []
  for (const match of manifest.matchAll(/\bpackage\s*=\s*["']([^"']+)["']/g)) {
    const name = match[1].replaceAll("-", "_")
    if (!vendorPackage.test(name)) continue
    violations.push({
      path,
      line: lineOf(manifest, match.index),
      rule: "vendor-rename",
      message: `${match[1]} is renamed, which hides it from the vendor check; depend on it under its own name (ADR 1705)`,
    })
  }
  return violations
}

export function allowlistViolations(allowlist, today) {
  const failures = []
  const seen = new Set()
  for (const entry of allowlist) {
    const key = `${entry.path} ${entry.rule}`
    if (seen.has(key)) failures.push(`${entry.path}: allowlist lists ${entry.rule} twice`)
    seen.add(key)
    if (!/^P2-[1-6H]$/.test(entry.phase ?? ""))
      failures.push(
        `${entry.path}: allowlist entry must sit in the file of the phase that removes it`,
      )
    if (!Number.isInteger(entry.count) || entry.count < 1)
      failures.push(`${entry.path}: allowlist entry needs the number of breaks it allows`)
    if (!/^\d{4}-\d{2}-\d{2}$/.test(entry.since ?? "") || entry.since > today)
      failures.push(`${entry.path}: allowlist entry needs the date it was added`)
  }
  return failures
}

export function addedAllowlistEntries(before, after, renamedFrom = new Map()) {
  const key = (path, rule) => `${path} ${rule}`
  const counts = new Map(
    before.map(({ path, rule, count = 1 }) => [key(path, rule), count]),
  )
  const kept = new Set(after.map(({ path, rule }) => key(path, rule)))
  const allowed = ({ path, rule }) => {
    const old = key(renamedFrom.get(path), rule)
    return counts.get(key(path, rule)) ?? (kept.has(old) ? 0 : (counts.get(old) ?? 0))
  }
  return after
    .filter((entry) => (entry.count ?? 1) > allowed(entry))
    .map(
      (entry) =>
        `${entry.path}: a ${entry.rule} allowlist entry was added or raised; the allowlist only shrinks (ADR 1705)`,
    )
}

function testSupportFiles(files) {
  const gated = new Set()
  const pattern =
    /#\[\s*cfg\s*\(\s*(?:feature\s*=\s*"(?:test-support|contract-tests)"|any\s*\(\s*test\s*,\s*feature\s*=\s*"(?:test-support|contract-tests)"\s*\))\s*\)\s*\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;/g
  for (const [path, source] of files) {
    const dir = posix.dirname(normalizedPath(path))
    for (const match of source.matchAll(pattern)) {
      const name = match[1]
      gated.add(posix.join(dir, `${name}.rs`))
      gated.add(posix.join(dir, name, "mod.rs"))
    }
  }
  return gated
}

export function vendorPlacementFailures(
  files,
  allowlist,
  today,
  manifests = new Map(),
  tests = new Set(),
) {
  const adapters = adapterCrates(manifests)
  const testSupport = testSupportFiles(files)
  const failures = allowlistViolations(allowlist, today)
  for (const root of adapters) {
    const layered = [...files.keys()].find(
      (path) =>
        normalizedPath(path).startsWith(`${root}/`) &&
        /\/(?:domain|application)(?:\/|\.rs$)/.test(normalizedPath(path)),
    )
    if (layered)
      failures.push(
        `${layered}: ${root} says it is an adapter crate, and an adapter crate has no domain or application layer (ADR 1705)`,
      )
  }
  const allowed = new Map(
    allowlist.map((entry) => [`${entry.path} ${entry.rule}`, entry]),
  )
  const used = new Map()
  for (const [path, source] of files) {
    const normalized = normalizedPath(path)
    const isTest = tests.has(normalized) || testSupport.has(normalized)
    for (const violation of vendorPlacementViolations(path, source, adapters, isTest)) {
      const key = `${violation.path} ${violation.rule}`
      const entry = allowed.get(key)
      const seen = (used.get(key) ?? 0) + 1
      used.set(key, seen)
      if (entry && seen <= (entry.count ?? 1)) continue
      failures.push(`${violation.path}:${violation.line}: ${violation.message}`)
    }
  }
  for (const [path, manifest] of manifests)
    for (const violation of cargoRenameViolations(path, manifest, adapters))
      failures.push(`${violation.path}:${violation.line}: ${violation.message}`)
  for (const [key, entry] of allowed)
    if ((used.get(key) ?? 0) < (entry.count ?? 1))
      failures.push(
        `${entry.path}: the ${entry.rule} allowlist entry (${entry.phase}) matches fewer breaks than its count; lower it or remove it`,
      )
  return failures
}
