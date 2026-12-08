import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { test } from "node:test"
import { fileURLToPath } from "node:url"

const scanner = fileURLToPath(new URL("./time-sources.mjs", import.meta.url))
const listed = JSON.parse(
  readFileSync(new URL("../clock-clean.json", import.meta.url), "utf8"),
).crates

test("every crate clock-clean.json lists has no time read outside nessa_timer", () => {
  const report = JSON.parse(
    execFileSync(process.execPath, [scanner, "--json"], { encoding: "utf8" }),
  )
  const dirty = listed.filter((name) => !report.clean.includes(name))
  assert.deepEqual(dirty, [])
})
