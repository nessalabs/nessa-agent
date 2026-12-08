import { strict as assert } from "node:assert"
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"
import { evalRoot } from "../src/capabilities.ts"
import { AREAS, isLegacyEmpty } from "../src/layout.ts"
import { parseLegacyList, readLegacyLists } from "./lists.ts"

function root(lists: Readonly<Record<string, unknown>>): string {
  const dir = mkdtempSync(join(tmpdir(), "legacy-lists-"))
  for (const [area, value] of Object.entries(lists)) {
    mkdirSync(join(dir, area), { recursive: true })
    writeFileSync(join(dir, area, "legacy.json"), JSON.stringify(value))
  }
  return dir
}

test("a list fills every field it leaves out with nothing", () => {
  const list = parseLegacyList(
    JSON.stringify({ area: "issues", stress: ["issue"] }),
    "issues/legacy.json",
  )
  assert.deepEqual(list, {
    area: "issues",
    stress: ["issue"],
    stressArgs: {},
    pair: [],
    checks: [],
    chaos: [],
    chaosActions: [],
    nested: [],
    placeholders: [],
  })
  assert.equal(isLegacyEmpty(list), false)
  assert.equal(
    isLegacyEmpty(parseLegacyList(JSON.stringify({ area: "issues" }), "x")),
    true,
  )
})

test("a list refuses an unknown area, field, chaos runner or doubled name", () => {
  assert.throws(() => parseLegacyList(JSON.stringify({ area: "apps" }), "x"), /area/)
  assert.throws(
    () => parseLegacyList(JSON.stringify({ area: "turns", steps: [] }), "x"),
    /unknown field steps/,
  )
  assert.throws(
    () => parseLegacyList(JSON.stringify({ area: "turns", chaos: ["window"] }), "x"),
    /chaos names window/,
  )
  assert.throws(
    () =>
      parseLegacyList(
        JSON.stringify({ area: "enterprise", chaosActions: ["leaderKill"] }),
        "x",
      ),
    /chaosActions are run by the enterprise chaos runner/,
  )
  assert.throws(
    () =>
      parseLegacyList(JSON.stringify({ area: "turns", stress: ["reply", "reply"] }), "x"),
    /twice/,
  )
  assert.throws(
    () =>
      parseLegacyList(
        JSON.stringify({
          area: "turns",
          stress: ["reply"],
          stressArgs: { steer: ["--x"] },
        }),
        "x",
      ),
    /stressArgs names steer/,
  )
})

test("lists are read in area order and an absent list is no list", () => {
  const dir = root({
    issues: { area: "issues", stress: ["issue"] },
    turns: { area: "turns", stress: ["reply"] },
  })
  assert.deepEqual(
    readLegacyLists(dir).map((each) => each.area),
    ["turns", "issues"],
  )
})

test("a step is listed once across every step field", () => {
  assert.throws(
    () =>
      readLegacyLists(root({ turns: { area: "turns", stress: ["a"], nested: ["a"] } })),
    /a is in both turns\/legacy.json and turns/,
  )
})

test("a step or check is listed by one area only", () => {
  assert.throws(
    () =>
      readLegacyLists(
        root({
          turns: { area: "turns", stress: ["reply"] },
          desktop: { area: "desktop", pair: ["reply"] },
        }),
      ),
    /reply is in both turns\/legacy.json and desktop/,
  )
  assert.throws(
    () =>
      readLegacyLists(
        root({
          turns: { area: "turns", checks: ["a.mjs"] },
          issues: { area: "issues", checks: ["a.mjs"] },
        }),
      ),
    /a.mjs is in both/,
  )
})

test("a list in another area's folder is refused", () => {
  assert.throws(
    () => readLegacyLists(root({ turns: { area: "issues" } })),
    /names area issues, not turns/,
  )
})

test("the four lists in the repository load and name every area", () => {
  const lists = readLegacyLists(evalRoot)
  assert.deepEqual(
    lists.map((each) => each.area),
    [...AREAS],
  )
})
