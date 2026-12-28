#!/usr/bin/env node
import { execFileSync } from "node:child_process"
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { dirname, join, relative } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

import { crateSizes, rebuildCosts } from "./rebuild-cost.mjs"

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..")

const KEY_CRATES = [
  "nessa-eval-control",
  "nessa-data",
  "nessa-postgres",
  "nessa-auth",
  "nessa-conversation",
]

function walkFiles(dir, predicate, out = []) {
  if (!existsSync(dir)) return out
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (
      entry.name === "node_modules" ||
      entry.name === "target" ||
      entry.name === ".git" ||
      entry.name === "dist"
    ) {
      continue
    }
    const full = join(dir, entry.name)
    if (entry.isDirectory()) {
      walkFiles(full, predicate, out)
    } else if (predicate(entry.name, full)) {
      out.push(full)
    }
  }
  return out
}

export function percentile(sorted, p) {
  if (sorted.length === 0) return 0
  const idx = Math.min(sorted.length - 1, Math.floor((sorted.length - 1) * p))
  return sorted[idx]
}

export function analyzeCommitHistory(commitFileLists) {
  const valid = commitFileLists.filter((files) => files.length > 0)
  if (valid.length === 0) {
    return {
      commits: 0,
      top10HotspotCollisionRatePct: 0,
      medianFilesPerCommit: 0,
      p90FilesPerCommit: 0,
      topHotspots: [],
    }
  }

  const freq = new Map()
  const counts = []
  for (const files of valid) {
    const unique = new Set(files)
    counts.push(unique.size)
    for (const file of unique) {
      freq.set(file, (freq.get(file) ?? 0) + 1)
    }
  }
  counts.sort((a, b) => a - b)

  const ranked = [...freq.entries()].sort(
    (a, b) => b[1] - a[1] || a[0].localeCompare(b[0]),
  )
  const top10 = new Set(ranked.slice(0, 10).map(([file]) => file))
  let collisions = 0
  for (const files of valid) {
    if (files.some((file) => top10.has(file))) collisions += 1
  }

  return {
    commits: valid.length,
    top10HotspotCollisionRatePct: Number(((collisions / valid.length) * 100).toFixed(1)),
    medianFilesPerCommit: percentile(counts, 0.5),
    p90FilesPerCommit: percentile(counts, 0.9),
    topHotspots: ranked.slice(0, 5).map(([file, hits]) => ({
      file,
      hits,
      pct: Number(((hits / valid.length) * 100).toFixed(1)),
    })),
  }
}

function readGitCommitFiles(repoRoot, limit) {
  const raw = execFileSync(
    "git",
    [
      "-C",
      repoRoot,
      "log",
      `-${limit}`,
      "--no-merges",
      "--pretty=format:__COMMIT__",
      "--name-only",
    ],
    { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 },
  )
  const commits = []
  let current = null
  for (const line of raw.split("\n")) {
    const trimmed = line.trim()
    if (trimmed === "__COMMIT__") {
      if (current !== null) commits.push(current)
      current = []
    } else if (trimmed && current !== null) {
      current.push(trimmed)
    }
  }
  if (current !== null) commits.push(current)
  return commits
}

function skipRustNonCode(source, i) {
  const n = source.length
  const ch = source[i]
  const next = source[i + 1]
  if (ch === "/" && next === "/") {
    let j = i + 2
    while (j < n && source[j] !== "\n") j += 1
    return j
  }
  if (ch === "/" && next === "*") {
    let j = i + 2
    let depth = 1
    while (j < n && depth > 0) {
      if (source[j] === "/" && source[j + 1] === "*") {
        depth += 1
        j += 2
      } else if (source[j] === "*" && source[j + 1] === "/") {
        depth -= 1
        j += 2
      } else {
        j += 1
      }
    }
    return j
  }
  if (ch === '"') {
    let j = i + 1
    while (j < n) {
      if (source[j] === "\\") {
        j += 2
      } else if (source[j] === '"') {
        return j + 1
      } else {
        j += 1
      }
    }
    return n
  }
  if (ch === "r" && (next === '"' || next === "#")) {
    let hashes = 0
    let j = i + 1
    while (j < n && source[j] === "#") {
      hashes += 1
      j += 1
    }
    if (source[j] === '"') {
      j += 1
      const closing = '"' + "#".repeat(hashes)
      const end = source.indexOf(closing, j)
      return end === -1 ? n : end + closing.length
    }
  }
  if (ch === "'") {
    if (source[i + 1] === "\\") {
      const end = source.indexOf("'", i + 2)
      if (end !== -1 && end - i <= 10) return end + 1
    } else if (source[i + 2] === "'") {
      return i + 3
    }
  }
  return -1
}

export function stripCfgTestItems(source) {
  const out = []
  const n = source.length
  let i = 0
  while (i < n) {
    const skipped = skipRustNonCode(source, i)
    if (skipped !== -1) {
      out.push(source.slice(i, skipped))
      i = skipped
      continue
    }
    if (source.startsWith("#[cfg(test)]", i)) {
      let j = i + "#[cfg(test)]".length
      while (j < n) {
        while (j < n && /\s/.test(source[j])) j += 1
        const c = skipRustNonCode(source, j)
        if (c !== -1 && (source[j] === "/" || source[j] === "*")) {
          j = c
          continue
        }
        if (source[j] === "#" && source[j + 1] === "[") {
          let bracket = 0
          j += 1
          while (j < n) {
            const inner = skipRustNonCode(source, j)
            if (inner !== -1) {
              j = inner
              continue
            }
            if (source[j] === "[") bracket += 1
            else if (source[j] === "]") {
              bracket -= 1
              j += 1
              if (bracket === 0) break
              continue
            }
            j += 1
          }
          continue
        }
        break
      }
      let depth = 0
      let sawBrace = false
      while (j < n) {
        const inner = skipRustNonCode(source, j)
        if (inner !== -1) {
          j = inner
          continue
        }
        const ch = source[j]
        if (ch === "{") {
          depth += 1
          sawBrace = true
          j += 1
        } else if (ch === "}") {
          depth -= 1
          j += 1
          if (sawBrace && depth === 0) {
            let k = j
            while (k < n && /\s/.test(source[k])) k += 1
            if (source[k] === ";") j = k + 1
            break
          }
        } else if (ch === ";" && depth === 0) {
          j += 1
          break
        } else {
          j += 1
        }
      }
      out.push(source.slice(i, j).replace(/[^\n]/g, ""))
      i = j
      continue
    }
    out.push(source[i])
    i += 1
  }
  return out.join("")
}

export function scanImplicitState(repoRoot) {
  let onceLockIgnoredSetCount = 0
  let detachedTokioSpawnCount = 0

  for (const base of ["crates/nessa-conversation/src", "crates/nessa-server/src"]) {
    for (const file of walkFiles(join(repoRoot, base), (name) => name.endsWith(".rs"))) {
      const text = readFileSync(file, "utf8")
      for (const line of text.split("\n")) {
        if (/let\s+_\s*=\s*.*\.set\(/.test(line)) onceLockIgnoredSetCount += 1
      }
    }
  }

  for (const base of ["crates", "src-tauri"]) {
    for (const file of walkFiles(join(repoRoot, base), (name, full) => {
      if (!name.endsWith(".rs")) return false
      const rel = relative(repoRoot, full).replace(/\\/g, "/")
      return (
        (rel.includes("/src/") || rel.startsWith("src-tauri/src/")) &&
        !name.endsWith("_test.rs") &&
        !name.endsWith("_tests.rs")
      )
    })) {
      const text = readFileSync(file, "utf8")
      const prodOnly = stripCfgTestItems(text)
      for (const line of prodOnly.split("\n")) {
        const trimmed = line.trim()
        if (
          trimmed.startsWith("tokio::spawn(") ||
          trimmed.startsWith("let _ = tokio::spawn(")
        ) {
          detachedTokioSpawnCount += 1
        }
      }
    }
  }

  let tauriInvokeCount = 0
  const windowHostPath = join(repoRoot, "src/host/window.ts")
  if (existsSync(windowHostPath)) {
    const text = readFileSync(windowHostPath, "utf8")
    tauriInvokeCount = (text.match(/\binvoke(?:<[^>]+>)?\(/g) ?? []).length
  }

  let windowCustomEventCount = 0
  let tsModuleMutableMapSetCount = 0
  for (const file of walkFiles(join(repoRoot, "src"), (name) => {
    return (
      (name.endsWith(".ts") || name.endsWith(".tsx")) &&
      !name.includes(".test.") &&
      !name.includes(".spec.")
    )
  })) {
    const text = readFileSync(file, "utf8")
    windowCustomEventCount += (text.match(/\bnew CustomEvent\(/g) ?? []).length
    for (const line of text.split("\n")) {
      if (
        /^(?:export\s+)?const\s+[A-Za-z0-9_]+\s*=\s*new\s+(?:Map|Set)\s*[<(]/.test(line)
      ) {
        tsModuleMutableMapSetCount += 1
      }
    }
  }

  return {
    onceLockIgnoredSetCount,
    detachedTokioSpawnCount,
    tauriInvokeCount,
    windowCustomEventCount,
    tsModuleMutableMapSetCount,
  }
}

export function collectHealthMetrics(repoRoot = root, { commits = 50 } = {}) {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
      cwd: repoRoot,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    }),
  )
  const sizes = crateSizes(metadata.packages)
  const costs = rebuildCosts(metadata.packages, sizes)

  const sortedByOwn = [...sizes.entries()].sort((a, b) => b[1] - a[1])
  const totalRustProdLoc = sortedByOwn.reduce((acc, [, loc]) => acc + loc, 0)
  const top5Loc = sortedByOwn.slice(0, 5).reduce((acc, [, loc]) => acc + loc, 0)
  const top5CrateLocPct =
    totalRustProdLoc > 0 ? Number(((top5Loc / totalRustProdLoc) * 100).toFixed(1)) : 0

  const topRebuildCrates = [...costs.entries()]
    .sort((a, b) => b[1].lines - a[1].lines)
    .slice(0, 5)
    .map(([crate, stat]) => ({ crate, ...stat }))

  const keyCrateRebuilds = Object.fromEntries(
    KEY_CRATES.filter((crate) => costs.has(crate)).map((crate) => [
      crate,
      costs.get(crate),
    ]),
  )

  return {
    concurrency: analyzeCommitHistory(readGitCommitFiles(repoRoot, commits)),
    topology: {
      totalCrates: metadata.packages.length,
      totalRustProdLoc,
      top5CrateLocPct,
      top5Crates: sortedByOwn.slice(0, 5).map(([crate, loc]) => ({ crate, loc })),
      topRebuildCrates,
      keyCrateRebuilds,
    },
    explicitState: scanImplicitState(repoRoot),
  }
}

export function formatHealthReport(metrics) {
  const lines = [
    "Nessa Codebase Health Scorecard",
    "",
    `Concurrency (last ${metrics.concurrency.commits} commits):`,
    `  Top-10 hotspot collision rate : ${metrics.concurrency.top10HotspotCollisionRatePct}%`,
    `  Files per commit (p50 / p90)  : ${metrics.concurrency.medianFilesPerCommit} / ${metrics.concurrency.p90FilesPerCommit}`,
    "",
    "Topology & Rebuild Blast Radius:",
    `  Workspace crates / Rust LOC   : ${metrics.topology.totalCrates} / ${metrics.topology.totalRustProdLoc.toLocaleString("en-US")}`,
    `  Top-5 crate LOC concentration : ${metrics.topology.top5CrateLocPct}%`,
  ]
  for (const [crate, stat] of Object.entries(metrics.topology.keyCrateRebuilds)) {
    lines.push(
      `  ${crate.padEnd(28)}: ${stat.lines.toLocaleString("en-US").padStart(9)} LOC (${stat.dependents} dependents)`,
    )
  }
  lines.push(
    "",
    "Explicit State & Coupling:",
    `  OnceLock ignored .set()       : ${metrics.explicitState.onceLockIgnoredSetCount}`,
    `  Detached tokio::spawn()       : ${metrics.explicitState.detachedTokioSpawnCount}`,
    `  Hand-typed Tauri invoke()     : ${metrics.explicitState.tauriInvokeCount}`,
    `  Untyped window CustomEvent    : ${metrics.explicitState.windowCustomEventCount}`,
    `  TS module-level Map/Set       : ${metrics.explicitState.tsModuleMutableMapSetCount}`,
  )
  return lines.join("\n")
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const args = process.argv.slice(2)
  const json = args.includes("--json")
  let commits = 50
  const idx = args.indexOf("--commits")
  if (idx !== -1) {
    commits = Number(args[idx + 1])
    if (!Number.isInteger(commits) || commits <= 0) {
      process.stderr.write("--commits must be a positive integer\n")
      process.exit(2)
    }
  }
  const metrics = collectHealthMetrics(root, { commits })
  if (json) {
    process.stdout.write(`${JSON.stringify(metrics, null, 2)}\n`)
  } else {
    process.stdout.write(`${formatHealthReport(metrics)}\n`)
  }
}
