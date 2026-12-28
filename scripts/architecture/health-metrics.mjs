#!/usr/bin/env node
import { execFileSync } from "node:child_process"
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { dirname, join, relative } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

import { testCodeFiles, withoutTestItems } from "./policy-engine.mjs"
import { crateSizes, rebuildCosts } from "./rebuild-cost.mjs"
import { maskRustNonCode } from "./rust-boundaries.mjs"
import { RAW_TAURI_INVOKE_PATTERN } from "./tauri-ipc.mjs"
import { WINDOW_CUSTOM_EVENT_ALLOWLIST } from "./window-custom-events.mjs"

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..")

const KEY_CRATES = [
  "nessa-eval-control",
  "nessa-data",
  "nessa-postgres",
  "nessa-auth",
  "nessa-conversation",
]

const BESPOKE_MOCK_TRAITS = [
  ["Clock", /\bimpl(?:\s*<[^>]*>)?\s+(?:[A-Za-z0-9_]+::)*Clock\s+for\b/g],
  [
    "ExecutionAudit",
    /\bimpl(?:\s*<[^>]*>)?\s+(?:[A-Za-z0-9_]+::)*ExecutionAudit\s+for\b/g,
  ],
  [
    "ProviderSessionBackend",
    /\bimpl(?:\s*<[^>]*>)?\s+(?:[A-Za-z0-9_]+::)*ProviderSessionBackend\s+for\b/g,
  ],
  ["AgentProvider", /\bimpl(?:\s*<[^>]*>)?\s+(?:[A-Za-z0-9_]+::)*AgentProvider\s+for\b/g],
]

function countLines(text) {
  return text.split("\n").length - (text === "" || text.endsWith("\n") ? 1 : 0)
}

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

export function scanImplicitState(repoRoot) {
  let onceLockIgnoredSetCount = 0
  let detachedTokioSpawnCount = 0

  const rustSources = new Map()
  for (const base of ["crates", "src-tauri"]) {
    for (const file of walkFiles(join(repoRoot, base), (name, full) => {
      if (!name.endsWith(".rs")) return false
      const rel = relative(repoRoot, full).replace(/\\/g, "/")
      return rel.includes("/src/") || rel.startsWith("src-tauri/src/")
    })) {
      const rel = relative(repoRoot, file).replace(/\\/g, "/")
      rustSources.set(rel, readFileSync(file, "utf8"))
    }
  }

  const testOnlyFiles = testCodeFiles(rustSources)

  for (const [rel, text] of rustSources) {
    if (testOnlyFiles.has(rel)) continue
    const prodOnly = withoutTestItems(maskRustNonCode(text))
    if (
      rel.startsWith("crates/nessa-conversation/src/") ||
      rel.startsWith("crates/nessa-server/src/")
    ) {
      for (const line of prodOnly.split("\n")) {
        if (/let\s+_\s*=\s*.*\.set\(/.test(line)) onceLockIgnoredSetCount += 1
      }
    }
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

  let tauriInvokeCount = 0
  const windowHostPath = join(repoRoot, "src/host/window.ts")
  if (existsSync(windowHostPath)) {
    const text = readFileSync(windowHostPath, "utf8")
    tauriInvokeCount = (
      text.match(new RegExp(RAW_TAURI_INVOKE_PATTERN.source, "g")) ?? []
    ).length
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
    const rel = relative(repoRoot, file).replace(/\\/g, "/")
    const text = readFileSync(file, "utf8")
    if (!WINDOW_CUSTOM_EVENT_ALLOWLIST.has(rel)) {
      windowCustomEventCount += (text.match(/\bnew CustomEvent(?:<[^>]*>)?\(/g) ?? [])
        .length
    }
    for (const line of text.split("\n")) {
      const match =
        /^(?:export\s+)?const\s+[A-Za-z0-9_]+(?:\s*:\s*([^=]+?))?\s*=\s*new\s+(?:Map|Set)\s*[<(]/.exec(
          line,
        )
      if (match && (!match[1] || /^(?:Map|Set)\b/.test(match[1].trim()))) {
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

export function scanTestHealth(repoRoot) {
  let rustSrcLoc = 0
  let rustTestLoc = 0
  const bespokeMockCounts = new Map(BESPOKE_MOCK_TRAITS.map(([trait]) => [trait, 0]))

  for (const base of ["crates", "src-tauri"]) {
    for (const file of walkFiles(join(repoRoot, base), (name) => name.endsWith(".rs"))) {
      const rel = relative(repoRoot, file).replace(/\\/g, "/")
      if (rel.includes("/src/") || rel.startsWith("src-tauri/src/")) {
        rustSrcLoc += countLines(readFileSync(file, "utf8"))
      } else if (rel.includes("/tests/") || rel.startsWith("src-tauri/tests/")) {
        const text = readFileSync(file, "utf8")
        rustTestLoc += countLines(text)
        if (rel.startsWith("crates/") && rel.includes("/tests/")) {
          const code = maskRustNonCode(text)
          for (const [trait, pattern] of BESPOKE_MOCK_TRAITS) {
            pattern.lastIndex = 0
            const hits = (code.match(pattern) ?? []).length
            bespokeMockCounts.set(trait, (bespokeMockCounts.get(trait) ?? 0) + hits)
          }
        }
      }
    }
  }

  const bespokeMocks = Object.fromEntries(bespokeMockCounts)
  const bespokeMockTotal = [...bespokeMockCounts.values()].reduce((a, b) => a + b, 0)
  const testToSrcRatio =
    rustSrcLoc > 0 ? Number((rustTestLoc / rustSrcLoc).toFixed(2)) : 0

  return {
    rustSrcLoc,
    rustTestLoc,
    testToSrcRatio,
    bespokeMocks,
    bespokeMockTotal,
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
    testHealth: scanTestHealth(repoRoot),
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
  if (metrics.testHealth) {
    const mocks = metrics.testHealth.bespokeMocks ?? {}
    const breakdown = Object.entries(mocks)
      .map(([trait, count]) => `${trait}: ${count}`)
      .join(", ")
    lines.push(
      "",
      "Test Health:",
      `  Test LOC / Src LOC            : ${metrics.testHealth.rustTestLoc.toLocaleString("en-US")} / ${metrics.testHealth.rustSrcLoc.toLocaleString("en-US")} (${metrics.testHealth.testToSrcRatio}x)`,
      `  Bespoke mocks (crates/*/tests): ${metrics.testHealth.bespokeMockTotal} (${breakdown})`,
    )
  }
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
