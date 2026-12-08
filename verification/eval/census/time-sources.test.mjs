import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readdirSync } from "node:fs"
import { join } from "node:path"
import { test } from "node:test"
import { fileURLToPath } from "node:url"
import { repoRoot } from "../src/capabilities.ts"
import { CLOCK_CLEAN } from "../src/layout.ts"

const scanner = fileURLToPath(new URL("./time-sources.mjs", import.meta.url))
const listed = readdirSync(join(repoRoot, CLOCK_CLEAN))

test("every crate marked in the clock-clean folder has no time read outside nessa_timer", () => {
  const report = JSON.parse(
    execFileSync(process.execPath, [scanner, "--json"], { encoding: "utf8" }),
  )
  const dirty = listed.filter((name) => !report.clean.includes(name))
  assert.deepEqual(dirty, [])
})
