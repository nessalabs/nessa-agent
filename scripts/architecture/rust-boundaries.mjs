import { existsSync, lstatSync, readdirSync, readFileSync } from "node:fs"
import { dirname, join, resolve } from "node:path"

export function normalizedPath(path) {
  return path.replaceAll("\\", "/")
}

const RUST_CHAR =
  /(?:b)?'(?:\\(?:u\{[0-9a-fA-F_]+\}|x[0-9a-fA-F]{2}|[\s\S])|[^'\\\r\n])'/uy
const RUST_RAW = /(?:br|rb|r)(#*)"/y
const maskCache = new Map()
const MAX_MASK_CACHE = 16384

function blankSpan(source, start, end) {
  const slice = source.slice(start, end)
  return slice.includes("\n") || slice.includes("\r")
    ? slice.replace(/[^\r\n]/g, " ")
    : " ".repeat(end - start)
}

export function maskRustNonCode(source) {
  const cached = maskCache.get(source)
  if (cached !== undefined) return cached
  const len = source.length
  const parts = []
  let copyFrom = 0
  const pushBlank = (start, stop) => {
    if (start > copyFrom) parts.push(source.slice(copyFrom, start))
    parts.push(blankSpan(source, start, stop))
    copyFrom = stop
  }
  for (let index = 0; index < len;) {
    const ch = source.charCodeAt(index)
    if (ch === 47) {
      const next = source.charCodeAt(index + 1)
      if (next === 47) {
        const end = source.indexOf("\n", index + 2)
        const stop = end === -1 ? len : end
        pushBlank(index, stop)
        index = stop
        continue
      }
      if (next === 42) {
        const start = index
        let depth = 1
        index += 2
        while (index < len && depth > 0) {
          const c = source.charCodeAt(index)
          if (c === 47 && source.charCodeAt(index + 1) === 42) {
            depth += 1
            index += 2
          } else if (c === 42 && source.charCodeAt(index + 1) === 47) {
            depth -= 1
            index += 2
          } else index += 1
        }
        pushBlank(start, index)
        continue
      }
      index += 1
      continue
    }
    if (ch === 39 || (ch === 98 && source.charCodeAt(index + 1) === 39)) {
      RUST_CHAR.lastIndex = index
      const character = RUST_CHAR.exec(source)
      if (character) {
        const stop = index + character[0].length
        pushBlank(index, stop)
        index = stop
        continue
      }
    }
    if (ch === 114 || ch === 98) {
      RUST_RAW.lastIndex = index
      const raw = RUST_RAW.exec(source)
      if (raw) {
        const closing = `"${raw[1]}`
        const end = source.indexOf(closing, index + raw[0].length)
        const stop = end === -1 ? len : end + closing.length
        pushBlank(index, stop)
        index = stop
        continue
      }
    }
    if (ch === 34 || (ch === 98 && source.charCodeAt(index + 1) === 34)) {
      const start = index
      index += ch === 98 ? 2 : 1
      while (index < len) {
        const c = source.charCodeAt(index)
        if (c === 92) {
          index += index + 1 < len ? 2 : 1
        } else if (c === 34) {
          index += 1
          break
        } else index += 1
      }
      pushBlank(start, index)
      continue
    }
    index += 1
  }
  let result
  if (parts.length === 0) result = source
  else {
    if (copyFrom < len) parts.push(source.slice(copyFrom))
    result = parts.join("")
  }
  if (maskCache.size >= MAX_MASK_CACHE) maskCache.clear()
  maskCache.set(source, result)
  return result
}

function findTauriRoots(root) {
  const found = []
  const visit = (directory) => {
    for (const name of readdirSync(directory)) {
      if ([".git", ".claude", "node_modules", "target"].includes(name)) continue
      const path = join(directory, name)
      const entry = lstatSync(path)
      if (entry.isSymbolicLink() || !entry.isDirectory()) continue
      if (name === "src-tauri" && existsSync(join(path, "Cargo.toml"))) found.push(path)
      else visit(path)
    }
  }
  visit(root)
  return found
}

export function workspaceRustSourceRoots(root, metadata) {
  const workspace = new Set(metadata.workspace_members)
  const roots = metadata.packages
    .filter((pkg) => workspace.has(pkg.id))
    .map((pkg) => dirname(pkg.manifest_path))
  for (const tauri of findTauriRoots(root)) roots.push(tauri)
  return [...new Set(roots.map((path) => resolve(path)))]
}

const PURE_NET_VALUES = new Set([
  "IpAddr",
  "Ipv4Addr",
  "Ipv6Addr",
  "SocketAddr",
  "SocketAddrV4",
  "SocketAddrV6",
])

function pureNetSegment(segment) {
  const match =
    /^net::(?:([A-Za-z0-9_]+)(?:::[A-Za-z0-9_]+)*|\{([\s\S]*)\})(?:\s+as\s+[A-Za-z0-9_]+)?$/.exec(
      segment.trim(),
    )
  if (!match) return false
  const names = (match[1] ?? match[2])
    .split(",")
    .map((name) => name.trim().split(/\s+as\s+/)[0])
    .filter(Boolean)
  return names.length > 0 && names.every((name) => PURE_NET_VALUES.has(name))
}

function pureNetValueReference(item) {
  if (item.startsWith("std::net::")) return pureNetSegment(item.slice("std::".length))
  const grouped = /^std::\{([\s\S]*)\}$/.exec(item)
  if (!grouped) return false
  const segments = []
  let depth = 0
  let start = 0
  const body = grouped[1]
  for (let index = 0; index < body.length; index += 1) {
    const ch = body[index]
    if (ch === "{") depth += 1
    else if (ch === "}") depth -= 1
    else if (ch === "," && depth === 0) {
      segments.push(body.slice(start, index).trim())
      start = index + 1
    }
  }
  segments.push(body.slice(start).trim())
  const nonEmpty = segments.filter(Boolean)
  if (nonEmpty.length === 0) return false
  let sawNet = false
  for (const segment of nonEmpty) {
    const segNames = new Set(segment.match(/[\p{ID_Start}_][\p{ID_Continue}]*/gu))
    if (segNames.has("fs") || segNames.has("process")) return false
    if (segNames.has("net")) {
      if (!pureNetSegment(segment)) return false
      sawNet = true
    }
  }
  return sawNet
}

function loadDomainCrates() {
  const layersPath = new URL("./crate-layers.json", import.meta.url)
  if (!existsSync(layersPath)) return ["nessa-agent-domain"]
  const table = JSON.parse(readFileSync(layersPath, "utf8"))
  return Object.entries(table.crates ?? {})
    .filter(([, config]) => config.layer === "domain")
    .map(([name]) => name)
}

const DOMAIN_CRATES = loadDomainCrates()
const APPLICATION_CRATES = ["nessa-agent-engine", "nessa-agent-ports"]
// Wire/protocol contract crates in the domain layer that intentionally derive/use serde,
// plus pre-existing domain-layer serde usage tracked for burn-down.
// Runtime/transport/fs/net/process checks remain enforced on all of these crates.
const DOMAIN_SERDE_EXEMPTIONS = new Set([
  "nessa-contract-cloud",
  "nessa-contract-desk",
  "nessa-contract-machines",
  "nessa-contract-people",
  "nessa-contract-sessions",
  "nessa-contract-work",
  "nessa-host-release",
  "nessa-mcp-protocol",
  "nessa-product-values",
  // TODO: pre-existing domain-layer violation in nessa-session-view (uses serde_json and
  // nessa_sync::replication::catalogue outside src/domain/); remove once cleaned up or
  // reclassified to the ports layer.
  "nessa-session-view",
])
// TODO: pre-existing domain-layer violation in nessa-session-view (imports
// nessa_sync::replication::catalogue in read_scope.rs and catalogue_payload.rs); remove
// once cleaned up or reclassified to the ports layer.
const DOMAIN_SYNC_EXEMPTIONS = new Set(["nessa-session-view"])
const crateOf = (path) => /(?:^|\/)crates\/([^/]+)\/src\//.exec(path)?.[1] ?? null
const inCrate = (path, names) => {
  const crate = crateOf(path)
  return crate !== null && names.includes(crate)
}
const crateNames = (names) => names.map((name) => name.replaceAll("-", "_"))
const OUTER_NAMES = [
  "infrastructure",
  "composition",
  "product",
  "adapters",
  "presentation",
  "nessa_acp",
  "nessa_mcp_client",
  "nessa_session_records",
  "nessa_session_store",
]

export function rustBoundaryViolations(path, source) {
  path = normalizedPath(path)
  const crate = crateOf(path)
  const inDomainModule = /(?:\/domain\/|\/domain\.rs$)/.test(path)
  const domain = inDomainModule || inCrate(path, DOMAIN_CRATES)
  const application =
    /(?:\/application\/|\/application\.rs$)/.test(path) ||
    inCrate(path, APPLICATION_CRATES)
  if (!domain && !application) return []
  const code = maskRustNonCode(source)
  const imports = [...code.matchAll(/\buse\s+([^;]+);/g)].map((match) => match[1])
  const qualified = [
    ...code
      .replace(/\buse\s+[^;]+;/g, " ")
      .matchAll(
        /(?<![\p{ID_Continue}])(?:r#)?[\p{ID_Start}_][\p{ID_Continue}]*(?:\s*::\s*(?:r#)?[\p{ID_Start}_][\p{ID_Continue}]*)+/gu,
      ),
  ].map((match) => match[0])
  const references = [
    ...imports.map((item) => ({ item, isImport: true })),
    ...qualified.map((item) => ({ item, isImport: false })),
  ].map(({ item, isImport }) => ({
    item: item
      .trim()
      .replace(/\s*::\s*/g, "::")
      .replace(/\br#/g, "")
      .replace(/^::/, ""),
    isImport,
  }))
  const allowSerde = !inDomainModule && crate !== null && DOMAIN_SERDE_EXEMPTIONS.has(crate)
  const allowSync = !inDomainModule && crate !== null && DOMAIN_SYNC_EXEMPTIONS.has(crate)
  const failures = new Set()
  for (const { item, isImport } of references) {
    const dependency = isImport ? item : item.slice(0, item.lastIndexOf("::"))
    const names = new Set(dependency.match(/[\p{ID_Start}_][\p{ID_Continue}]*/gu))
    if (OUTER_NAMES.some((name) => names.has(name)))
      failures.add(
        "domain/application references must point inward, through application-owned ports",
      )
    if (
      domain &&
      ["application", ...crateNames(APPLICATION_CRATES)].some((name) => names.has(name))
    )
      failures.add("domain must not reference application DTOs or orchestration")
    if (
      domain &&
      (["tokio", "tauri", "reqwest", "axum", "shepherd"].some((name) => names.has(name)) ||
        (!allowSerde && ["serde", "serde_json"].some((name) => names.has(name))))
    )
      failures.add(
        "domain must not reference runtime, transport, or serialization libraries",
      )
    if (
      domain &&
      !allowSync &&
      names.has("nessa_sync") &&
      !/^nessa_sync::(replication|publishing|shared_log)::domain(::|$)/.test(item)
    )
      failures.add("domain must not reference the sync engine beyond its domain values")
    if (
      domain &&
      names.has("std") &&
      ["fs", "net", "process"].some((name) => names.has(name)) &&
      !pureNetValueReference(item)
    )
      failures.add("domain must not reference filesystem, network, or process effects")
  }
  return [...failures]
}
