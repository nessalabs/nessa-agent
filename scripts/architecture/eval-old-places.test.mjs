import assert from "node:assert/strict"
import test from "node:test"
import { oldPlaceFailures } from "./eval-old-places.mjs"

const place = (path, area = "turns", phase = "A1") => ({
  path,
  area,
  phase,
  kind: "step",
})
const turns = {
  path: "verification/eval/turns/legacy.json",
  list: { area: "turns", stress: ["reply"] },
}
const empty = (area) => ({
  path: `verification/eval/${area}/legacy.json`,
  list: { area, stress: [] },
})

const base = {
  places: [
    place("verification/desktop/scripts/stress-steps/reply.mjs"),
    place("verification/desktop/evidence/**", "desktop", "A4"),
  ],
  files: [
    "verification/desktop/scripts/stress-steps/reply.mjs",
    "verification/desktop/evidence/reply/shot.png",
    "verification/eval/src/api.ts",
    "scripts/ci-plan.mjs",
  ],
  legacyLists: [turns, empty("issues")],
  bridgeExists: true,
}

test("listed old files, new files outside old places and a bridge with work pass", () => {
  assert.deepEqual(oldPlaceFailures(base), [])
})

test("a new file in an old place is refused", () => {
  const failures = oldPlaceFailures({
    ...base,
    files: [
      ...base.files,
      "verification/desktop/scripts/stress-steps/newKind.mjs",
      "scripts/mcp-test-server/scenarios/x.mjs",
    ],
  })
  assert.equal(failures.length, 2)
  assert.match(
    failures[0],
    /^verification\/desktop\/scripts\/stress-steps\/newKind\.mjs: is new in an old test place/,
  )
  assert.match(
    failures[1],
    /^scripts\/mcp-test-server\/scenarios\/x\.mjs: is new in an old test place/,
  )
})

test("a file under a listed folder is covered by the folder's entry", () => {
  assert.deepEqual(
    oldPlaceFailures({
      ...base,
      files: [...base.files, "verification/desktop/evidence/new/run.json"],
    }),
    [],
  )
})

test("a listed file that is gone must leave the list", () => {
  const failures = oldPlaceFailures({
    ...base,
    files: base.files.filter((file) => !file.endsWith("reply.mjs")),
  })
  assert.deepEqual(failures, [
    "verification/eval/census/old-places.json: verification/desktop/scripts/stress-steps/reply.mjs no longer exists; take it off the list in the change that deletes it",
  ])
})

test("a listed folder with nothing left in it must leave the list", () => {
  const failures = oldPlaceFailures({
    ...base,
    files: base.files.filter((file) => !file.includes("/evidence/")),
  })
  assert.equal(failures.length, 1)
  assert.match(failures[0], /verification\/desktop\/evidence\/\*\* no longer exists/)
})

test("an area's phase moves only that area's files", () => {
  const failures = oldPlaceFailures({
    ...base,
    places: [
      place("verification/desktop/scripts/stress-steps/reply.mjs", "turns", "A2"),
      base.places[1],
    ],
  })
  assert.deepEqual(failures, [
    "verification/eval/census/old-places.json: verification/desktop/scripts/stress-steps/reply.mjs is deleted in A2, which moves enterprise, not turns",
  ])
  assert.equal(
    oldPlaceFailures({
      ...base,
      places: [
        place("verification/desktop/scripts/stress-steps/reply.mjs", "core", "E7"),
        base.places[1],
      ],
    }).length,
    1,
  )
})

test("the bridge goes with the last legacy entry", () => {
  assert.deepEqual(
    oldPlaceFailures({ ...base, legacyLists: [empty("turns"), empty("issues")] }),
    [
      "verification/eval/legacy: every legacy.json is empty, so the bridge goes in the same change",
    ],
  )
  assert.deepEqual(oldPlaceFailures({ ...base, legacyLists: [] }), [
    "verification/eval/legacy: no area has a legacy.json, so the bridge goes too",
  ])
  assert.deepEqual(
    oldPlaceFailures({ ...base, legacyLists: [empty("turns")], bridgeExists: false }),
    [],
  )
})

test("a legacy list without the bridge is refused", () => {
  assert.deepEqual(oldPlaceFailures({ ...base, bridgeExists: false }), [
    "verification/eval/turns/legacy.json: lists old steps or checks, but verification/eval/legacy that runs them is gone",
  ])
})
