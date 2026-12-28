import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { existsSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { test } from "node:test"
import { fileURLToPath } from "node:url"
import { repoRoot } from "../src/capabilities.ts"
import { CLOCK_CLEAN } from "../src/layout.ts"

const scanner = fileURLToPath(new URL("./time-sources.mjs", import.meta.url))
const listed = readdirSync(join(repoRoot, CLOCK_CLEAN))
let cachedReport = null

function readReport() {
  if (cachedReport === null) {
    cachedReport = JSON.parse(
      execFileSync(process.execPath, [scanner, "--json"], { encoding: "utf8" }),
    )
  }
  return cachedReport
}

test("every crate marked in the clock-clean folder has no time read outside nessa_timer", () => {
  const report = readReport()
  const dirty = listed.filter((name) => !report.clean.includes(name))
  assert.deepEqual(dirty, [])
})

test("every crate is marked clock-clean or has a time read the scanner reports", () => {
  const report = readReport()
  const scanned = new Map(report.crates.map((entry) => [entry.member, entry]))
  const unexplained = readdirSync(join(repoRoot, "crates"), { withFileTypes: true })
    .filter((entry) => existsSync(join(repoRoot, "crates", entry.name, "Cargo.toml")))
    .map((entry) => `crates/${entry.name}`)
    .filter((member) => {
      const entry = scanned.get(member)
      return !entry || (entry.findings.length === 0 && !listed.includes(entry.crate))
    })
  assert.deepEqual(unexplained, [])
})
