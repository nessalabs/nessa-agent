import { dirname, posix } from "node:path"
import { maskRustNonCode, normalizedPath } from "./rust-boundaries.mjs"

export const VENDOR_CRATES = [
  "rusqlite",
  "tokio_postgres",
  "postgres",
  "sqlx",
  "deadpool",
  "deadpool_postgres",
  "aws_\\w+",
  "workos",
  "cloudflare",
  "e2b",
]

export const ADAPTER_CRATES = ["nessa-local-database"]

export const ADAPTER_CRATE_ALIASES = ["nessa_local_database"]

export const EVENT_STREAM_TABLES = /\bevent_(?:records|streams|stream_names)\b/

export const ALLOWLIST = [
  {
    path: "crates/nessa-gateway/src/core/error.rs",
    rule: "vendor",
    phase: "P2-3",
    since: "2026-12-03",
  },
  {
    path: "crates/nessa-gateway/src/github_relay/application/ports.rs",
    rule: "vendor",
    phase: "P2-3",
    since: "2026-12-03",
  },
  {
    path: "crates/nessa-sdk/src/infrastructure/session_storage/creation.rs",
    rule: "event-stream-tables",
    phase: "P2-2",
    since: "2026-12-03",
  },
  {
    path: "crates/nessa-sdk/src/infrastructure/session_storage/record.rs",
    rule: "event-stream-tables",
    phase: "P2-2",
    since: "2026-12-03",
  },
  {
    path: "crates/nessa-backup/src/infrastructure/snapshot.rs",
    rule: "event-stream-tables",
    phase: "P2-3",
    since: "2026-12-03",
  },
  {
    path: "crates/nessa-backup/src/infrastructure/quarantine.rs",
    rule: "event-stream-tables",
    phase: "P2-3",
    since: "2026-12-03",
  },
  {
    path: "crates/nessa-server/src/composition/serving_restore.rs",
    rule: "event-stream-tables",
    phase: "P2-3",
    since: "2026-12-03",
  },
  {
    path: "crates/nessa-server/src/composition/serving_restore.rs",
    rule: "foreign-schema",
    phase: "P2-3",
    since: "2026-12-03",
  },
  {
    path: "crates/nessa-server/src/composition/stress_restore.rs",
    rule: "foreign-schema",
    phase: "P2-3",
    since: "2026-12-03",
  },
]

const PHASES = new Set(["P2-1", "P2-2", "P2-3", "P2-4", "P2-5", "P2-6", "P2-H"])

function crateRoot(path) {
  const match = /^(crates\/[^/]+|src-tauri)\//.exec(path)
  return match ? match[1] : null
}

export function adapterPath(path) {
  path = normalizedPath(path)
  const root = crateRoot(path)
  if (root && ADAPTER_CRATES.includes(root.replace(/^crates\//, ""))) return true
  if (path.startsWith("crates/nessa-server/src/composition/")) return true
  if (/\/(?:domain|application)(?:\/|\.rs$)/.test(path)) return false
  return /\/(?:adapters|infrastructure)(?:\/|\.rs$)/.test(path)
}

const vendorNames = [...VENDOR_CRATES, ...ADAPTER_CRATE_ALIASES].join("|")
const vendorUse = new RegExp(
  `(?:^|[^A-Za-z0-9_:])(?:::)?(${vendorNames})\\s*::|\\buse\\s+(?:::)?(${vendorNames})\\b|\\bextern\\s+crate\\s+(${vendorNames})\\b`,
  "gm",
)
const sqlInclude =
  /include_(?:str|bytes)!\s*[([{]\s*(?:"([^"]+\.sql)"|r(#*)"([^"]+\.sql)"\2)\s*[)\]}]/g

function lineOf(source, index) {
  return source.slice(0, index).split("\n").length
}

export function vendorPlacementViolations(path, source) {
  path = normalizedPath(path)
  const violations = []
  if (!adapterPath(path)) {
    const masked = maskRustNonCode(source)
    for (const match of masked.matchAll(vendorUse)) {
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

const vendorPackage = new RegExp(`^(?:${vendorNames})$`)

export function cargoRenameViolations(path, manifest) {
  path = normalizedPath(path)
  const root = crateRoot(path)
  if (root && ADAPTER_CRATES.includes(root.replace(/^crates\//, ""))) return []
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
    if (!PHASES.has(entry.phase))
      failures.push(`${entry.path}: allowlist entry must name the phase that removes it`)
    if (!/^\d{4}-\d{2}-\d{2}$/.test(entry.since ?? "") || entry.since > today)
      failures.push(`${entry.path}: allowlist entry needs the date it was added`)
  }
  return failures
}

export function vendorPlacementFailures(files, allowlist, today, manifests = new Map()) {
  const failures = allowlistViolations(allowlist, today)
  const allowed = new Map(
    allowlist.map((entry) => [`${entry.path} ${entry.rule}`, entry]),
  )
  const used = new Set()
  for (const [path, source] of files) {
    for (const violation of vendorPlacementViolations(path, source)) {
      const key = `${violation.path} ${violation.rule}`
      if (allowed.has(key)) {
        used.add(key)
        continue
      }
      failures.push(`${violation.path}:${violation.line}: ${violation.message}`)
    }
  }
  for (const [path, manifest] of manifests)
    for (const violation of cargoRenameViolations(path, manifest))
      failures.push(`${violation.path}:${violation.line}: ${violation.message}`)
  for (const [key, entry] of allowed)
    if (!used.has(key))
      failures.push(
        `${entry.path}: the ${entry.rule} allowlist entry (${entry.phase}) no longer matches; remove it`,
      )
  return failures
}
