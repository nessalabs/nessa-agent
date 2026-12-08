import { strict as assert } from "node:assert"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"
import { evalRoot, repoRoot } from "../src/capabilities.ts"
import {
  AREAS,
  areaOldPlaces,
  CENSUS_OLD_PLACES,
  isLegacyEmpty,
  RUN_ALL_DIR,
} from "../src/layout.ts"
import { parseLegacyList, readLegacyLists, runAllChecks } from "./lists.ts"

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
    runAll: {},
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

const check = (name: string) => `${RUN_ALL_DIR}/${name}.mjs`

test("runAll places checks the list names, directly in the run-all folder", () => {
  const parse = (value: unknown) =>
    parseLegacyList(JSON.stringify({ area: "turns", ...(value as object) }), "x")
  assert.deepEqual(parse({ checks: [check("a")], runAll: { [check("a")]: 3 } }).runAll, {
    [check("a")]: 3,
  })
  assert.throws(
    () => parse({ runAll: { [check("a")]: 1 } }),
    /which checks does not list/,
  )
  assert.throws(
    () =>
      parse({
        checks: [`${RUN_ALL_DIR}/lib/a.mjs`],
        runAll: { [`${RUN_ALL_DIR}/lib/a.mjs`]: 1 },
      }),
    /not a check in/,
  )
  assert.throws(
    () => parse({ checks: [check("a")], runAll: { [check("a")]: 0 } }),
    /whole number/,
  )
  assert.throws(() => parse({ runAll: [] }), /runAll must map/)
})

test("run-all's checks come from every list, in their places", () => {
  const lists = readLegacyLists(
    root({
      turns: { area: "turns", checks: [check("b")], runAll: { [check("b")]: 2 } },
      desktop: {
        area: "desktop",
        checks: [check("a"), check("c")],
        runAll: { [check("a")]: 1, [check("c")]: 3 },
      },
    }),
  )
  assert.deepEqual(runAllChecks(lists), ["a", "b", "c"])
  assert.throws(
    () =>
      runAllChecks(
        readLegacyLists(
          root({
            turns: { area: "turns", checks: [check("b")], runAll: { [check("b")]: 1 } },
            desktop: {
              area: "desktop",
              checks: [check("a")],
              runAll: { [check("a")]: 1 },
            },
          }),
        ),
      ),
    /both at 1/,
  )
})

test("every check run-all runs is an existing file on an old-place list", () => {
  const listed = new Set(
    [CENSUS_OLD_PLACES, ...AREAS.map(areaOldPlaces)].flatMap((path) =>
      (JSON.parse(readFileSync(join(repoRoot, path), "utf8")) as { path: string }[]).map(
        (place) => place.path,
      ),
    ),
  )
  const checks = runAllChecks(readLegacyLists(evalRoot))
  assert.ok(checks.length > 0)
  assert.ok(!checks.includes("workspace-load"))
  for (const name of checks) {
    assert.ok(existsSync(join(repoRoot, check(name))), check(name))
    assert.ok(listed.has(check(name)), check(name))
  }
})
