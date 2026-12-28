import assert from "node:assert/strict"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"

import {
  analyzeCommitHistory,
  formatHealthReport,
  percentile,
  scanImplicitState,
} from "./health-metrics.mjs"

test("analyzeCommitHistory computes collision rate, percentiles, and top hotspots", () => {
  const result = analyzeCommitHistory([
    ["a.ts", "hot.ts"],
    ["b.ts", "hot.ts"],
    ["c.ts", "d.ts", "e.ts", "f.ts"],
  ])
  assert.equal(result.commits, 3)
  assert.equal(result.top10HotspotCollisionRatePct, 100)
  assert.equal(result.medianFilesPerCommit, 2)
  assert.equal(result.p90FilesPerCommit, 2)
  assert.equal(result.topHotspots[0].file, "hot.ts")
  assert.equal(result.topHotspots[0].hits, 2)
  assert.equal(percentile([1, 2, 10], 1), 10)
})

test("scanImplicitState counts OnceLock ignored sets, detached spawns, invokes, CustomEvents, and module Maps", () => {
  const dir = mkdtempSync(join(tmpdir(), "health-metrics-"))
  try {
    mkdirSync(join(dir, "crates/nessa-conversation/src"), { recursive: true })
    mkdirSync(join(dir, "crates/demo/src"), { recursive: true })
    mkdirSync(join(dir, "src/host"), { recursive: true })
    mkdirSync(join(dir, "src/ui"), { recursive: true })

    writeFileSync(
      join(dir, "crates/nessa-conversation/src/lib.rs"),
      "fn wire() { let _ = self.field.set(1); }\n",
    )
    writeFileSync(
      join(dir, "crates/demo/src/lib.rs"),
      [
        "fn run() {",
        "  tokio::spawn(async {});",
        "  let handle = tokio::spawn(async {});",
        "}",
        "#[cfg(test)]",
        "mod tests { fn t() { tokio::spawn(async {}); } }",
      ].join("\n"),
    )
    writeFileSync(
      join(dir, "src/host/window.ts"),
      "export const a = () => invoke('one'); export const b = () => invoke<void>('two');\n",
    )
    writeFileSync(
      join(dir, "crates/nessa-conversation/src/after_test_import.rs"),
      [
        "#[cfg(test)]",
        "use std::sync::{Arc, Mutex};",
        "#[cfg(test)]",
        "use std::collections::HashMap;",
        "fn prod() {",
        "  tokio::spawn(async move {});",
        "  let _ = tokio::spawn(async move {});",
        "}",
        "#[cfg(test)]",
        "mod tests {",
        "  fn t() { tokio::spawn(async {}); }",
        "}",
      ].join("\n"),
    )
    mkdirSync(join(dir, "crates/nessa-local-storage/src/read_workers"), {
      recursive: true,
    })
    writeFileSync(
      join(dir, "crates/nessa-local-storage/src/read_workers/mod.rs"),
      ["pub fn run() {}", "#[cfg(test)]", "mod tests;"].join("\n"),
    )
    writeFileSync(
      join(dir, "crates/nessa-local-storage/src/read_workers/tests.rs"),
      [
        "fn helper() {",
        "  tokio::spawn(async move {});",
        "  let _ = tokio::spawn(async {});",
        "}",
      ].join("\n"),
    )
    mkdirSync(join(dir, "src/desktop/adapters"), { recursive: true })
    writeFileSync(
      join(dir, "src/desktop/adapters/titlebar.ts"),
      "element.dispatchEvent(new CustomEvent<FramePress>('nessa:frame-titlebar'))\n",
    )
    writeFileSync(
      join(dir, "src/ui/bus.ts"),
      [
        "const cache = new Map<string, number>()",
        "const typed: Set<string> = new Set()",
        "const allowed: ReadonlySet<string> = new Set(['a'])",
        "const lookup: ReadonlyMap<string, number> = new Map([['a', 1]])",
        "window.dispatchEvent(new CustomEvent('nessa:ping'))",
        "window.dispatchEvent(new CustomEvent<string>('nessa:pong', { detail: 'ok' }))",
      ].join("\n"),
    )

    const counts = scanImplicitState(dir)
    assert.equal(counts.onceLockIgnoredSetCount, 1)
    assert.equal(counts.detachedTokioSpawnCount, 3)
    assert.equal(counts.tauriInvokeCount, 2)
    assert.equal(counts.windowCustomEventCount, 2)
    assert.equal(counts.tsModuleMutableMapSetCount, 2)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test("formatHealthReport renders key metrics cleanly", () => {
  const report = formatHealthReport({
    concurrency: {
      commits: 10,
      top10HotspotCollisionRatePct: 40,
      medianFilesPerCommit: 5,
      p90FilesPerCommit: 20,
      topHotspots: [],
    },
    topology: {
      totalCrates: 140,
      totalRustProdLoc: 1000000,
      top5CrateLocPct: 28.5,
      top5Crates: [],
      topRebuildCrates: [],
      keyCrateRebuilds: {
        "nessa-eval-control": { own: 600, dependents: 2, lines: 45000 },
      },
    },
    explicitState: {
      onceLockIgnoredSetCount: 10,
      detachedTokioSpawnCount: 50,
      tauriInvokeCount: 80,
      windowCustomEventCount: 12,
      tsModuleMutableMapSetCount: 20,
    },
  })
  assert.match(report, /Top-10 hotspot collision rate : 40%/)
  assert.match(report, /nessa-eval-control\s+:    45,000 LOC \(2 dependents\)/)
})
