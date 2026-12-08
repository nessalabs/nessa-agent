import assert from "node:assert/strict"
import test from "node:test"
import { detect } from "../../verification/eval/src/capabilities.ts"
import { baseRef, oldPlaceFailures, stepsStillOpen } from "./eval-old-places.mjs"

const CENSUS = "verification/eval/census/old-places.json"
const TURNS = "verification/eval/turns/old-places.json"
const DESKTOP = "verification/eval/desktop/old-places.json"
const STEPS = "verification/desktop/scripts/stress-steps"

const place = (path, area = "turns", phase = "A1", extra = {}) => ({
  path,
  kind: "step",
  area,
  phase,
  replacement: "story in eval/turns",
  ...extra,
})

const shipped = () => true
const notShipped = () => false

const base = {
  lists: [
    {
      path: TURNS,
      places: [
        place(`${STEPS}/reply.mjs`),
        place("scripts/smoke-connect.mjs"),
        place("scripts/mcp-test-server/fixtures/http-frames.json"),
        place("verification/desktop/fixtures/turn-outcomes/state.json"),
        place("verification/desktop/scripts/turn-outcomes.mjs"),
      ],
    },
    {
      path: DESKTOP,
      places: [
        place("scripts/desktop/native-smoke-build.mjs", "desktop", "A4"),
        place("scripts/e2e-verdict.mjs", "desktop", "A4"),
      ],
    },
    {
      path: CENSUS,
      places: [
        place("verification/desktop/evidence/**", "core", "final", { open: true }),
        place(
          "scripts/mcp-test-server/scenarios/enterprise/P2-5.mjs",
          "enterprise",
          "final",
        ),
      ],
    },
  ],
  files: [
    `${STEPS}/reply.mjs`,
    "scripts/smoke-connect.mjs",
    "scripts/mcp-test-server/fixtures/http-frames.json",
    "scripts/mcp-test-server/scenarios/enterprise/P2-5.mjs",
    "verification/desktop/fixtures/turn-outcomes/state.json",
    "verification/desktop/scripts/turn-outcomes.mjs",
    "verification/desktop/evidence/reply/shot.png",
    "scripts/desktop/native-smoke-build.mjs",
    "scripts/desktop/build.mjs",
    "scripts/e2e-verdict.mjs",
    "scripts/ci-plan.mjs",
    "verification/eval/src/api.ts",
    "verification/state-models/README.md",
  ],
  legacyLists: [
    {
      path: "verification/eval/turns/legacy.json",
      list: {
        area: "turns",
        stress: ["reply"],
        checks: ["verification/desktop/scripts/turn-outcomes.mjs"],
      },
    },
    { path: "verification/eval/issues/legacy.json", list: { area: "issues" } },
  ],
  bridgeExists: true,
  basePaths: null,
  present: notShipped,
}

const withFile = (...files) => ({ ...base, files: [...base.files, ...files] })

test("listed old files, files outside old places and a bridge with work pass", () => {
  assert.deepEqual(oldPlaceFailures(base), [])
})

for (const file of [
  "scripts/smoke-newthing.mjs",
  "scripts/desktop/native-smoke-new.mjs",
  "scripts/e2e-new.mjs",
  "scripts/mcp-test-server/fixtures/new-check.mjs",
  "scripts/mcp-test-server/scenarios/enterprise/new.mjs",
  "verification/desktop/fixtures/turn-outcomes/new-check.mjs",
  "verification/newplace/check.mjs",
  "verification/desktop/scripts/new-check.mjs",
]) {
  test(`a new file in an old place is refused: ${file}`, () => {
    const failures = oldPlaceFailures(withFile(file))
    assert.equal(failures.length, 1)
    assert.match(failures[0], /is new in an old test place/)
    assert.ok(failures[0].startsWith(`${file}:`))
  })
}

test("a new file beside old ones in a mixed folder, under eval or in review evidence passes", () => {
  assert.deepEqual(
    oldPlaceFailures(
      withFile(
        "scripts/new-tool.mjs",
        "scripts/desktop/host-new.mjs",
        "verification/eval/turns/stories/new.ts",
        "verification/state-models/new.png",
        "verification/desktop/evidence/new-check/shot.png",
      ),
    ),
    [],
  )
})

test("a folder entry must list its files unless it is the open evidence store", () => {
  const lists = [
    ...base.lists,
    {
      path: "verification/eval/issues/old-places.json",
      places: [place("verification/desktop/fixtures/issues/**", "issues", "A3")],
    },
  ]
  const failures = oldPlaceFailures({
    ...withFile("verification/desktop/fixtures/issues/a.json"),
    lists,
  })
  assert.deepEqual(failures, [
    "verification/eval/issues/old-places.json: verification/desktop/fixtures/issues/** names a folder; list its files, so a new file below it is refused",
  ])
})

test("an old file in a mixed folder needs a declared family", () => {
  const lists = [
    {
      path: DESKTOP,
      places: [...base.lists[1].places, place("scripts/odd.mjs", "desktop", "A4")],
    },
    base.lists[0],
    base.lists[2],
  ]
  const failures = oldPlaceFailures({ ...withFile("scripts/odd.mjs"), lists })
  assert.equal(failures.length, 1)
  assert.match(
    failures[0],
    /scripts\/odd\.mjs is in scripts\/, which holds other files too/,
  )
})

test("a listed file that is gone must leave the list", () => {
  const failures = oldPlaceFailures({
    ...base,
    files: base.files.filter((file) => file !== "scripts/smoke-connect.mjs"),
  })
  assert.deepEqual(failures, [
    `${TURNS}: scripts/smoke-connect.mjs no longer exists; take it off the list in the change that deletes it`,
  ])
})

test("an area list holds only its own area and phase; the census holds only final", () => {
  const lists = [
    {
      path: TURNS,
      places: [
        ...base.lists[0].places.slice(1),
        place(`${STEPS}/reply.mjs`, "enterprise", "A2"),
      ],
    },
    base.lists[1],
    {
      path: CENSUS,
      places: [...base.lists[2].places, place("scripts/e2e-agent.mjs", "turns", "A1")],
    },
  ]
  const failures = oldPlaceFailures({ ...withFile("scripts/e2e-agent.mjs"), lists })
  assert.ok(
    failures.includes(
      `${TURNS}: ${STEPS}/reply.mjs has area enterprise, but this is turns's list`,
    ),
  )
  assert.ok(
    failures.includes(
      `${TURNS}: ${STEPS}/reply.mjs has phase A2; turns deletes its places in A1`,
    ),
  )
  assert.ok(
    failures.includes(
      `${CENSUS}: scripts/e2e-agent.mjs has phase A1; the shared list holds only phase final`,
    ),
  )
})

test("one path is listed in one list only", () => {
  const lists = [
    base.lists[0],
    base.lists[1],
    {
      path: CENSUS,
      places: [...base.lists[2].places, place(`${STEPS}/reply.mjs`, "turns", "final")],
    },
  ]
  assert.deepEqual(oldPlaceFailures({ ...base, lists }), [
    `${CENSUS}: ${STEPS}/reply.mjs is listed twice across the old-place lists`,
  ])
})

test("a list that adds an entry against the merge base is refused", () => {
  const basePaths = new Set(
    base.lists.flatMap(({ places }) => places.map(({ path }) => path)),
  )
  assert.deepEqual(oldPlaceFailures({ ...base, basePaths }), [])
  const lists = [
    {
      path: TURNS,
      places: [...base.lists[0].places, place("scripts/smoke-newthing.mjs")],
    },
    base.lists[1],
    base.lists[2],
  ]
  const failures = oldPlaceFailures({
    ...withFile("scripts/smoke-newthing.mjs"),
    lists,
    basePaths,
  })
  assert.deepEqual(failures, [
    `${TURNS}: scripts/smoke-newthing.mjs is added to the old places; old places only shrink, and new checks go under verification/eval/<area>/ (docs/design/eval-suite.md)`,
  ])
})

test("moving an entry between lists is not an addition", () => {
  const basePaths = new Set(
    base.lists.flatMap(({ places }) => places.map(({ path }) => path)),
  )
  const lists = [
    { path: TURNS, places: base.lists[0].places },
    { path: DESKTOP, places: [base.lists[1].places[0]] },
    {
      path: CENSUS,
      places: [
        ...base.lists[2].places,
        place("scripts/e2e-verdict.mjs", "desktop", "final"),
      ],
    },
  ]
  assert.deepEqual(oldPlaceFailures({ ...base, lists, basePaths }), [])
})

const newStep = (present) => {
  const basePaths = new Set(
    base.lists.flatMap(({ places }) => places.map(({ path }) => path)),
  )
  return oldPlaceFailures({
    ...withFile(`${STEPS}/newKind.mjs`),
    lists: [
      { path: TURNS, places: [...base.lists[0].places, place(`${STEPS}/newKind.mjs`)] },
      base.lists[1],
      base.lists[2],
    ],
    legacyLists: [
      {
        path: "verification/eval/turns/legacy.json",
        list: { ...base.legacyLists[0].list, stress: ["reply", "newKind"] },
      },
    ],
    basePaths,
    present,
  })
}

test("a new stress step is allowed while the eval world cannot run a window with mock agents", () => {
  assert.equal(stepsStillOpen(notShipped), true)
  assert.equal(
    stepsStillOpen((name) => name === "agent.mock"),
    true,
  )
  assert.deepEqual(newStep(notShipped), [])
  assert.deepEqual(
    newStep((name) => name === "world.window.chromium"),
    [],
  )
})

test("a new stress step is refused once mock agents and a window are both present", () => {
  assert.equal(stepsStillOpen(shipped), false)
  const failures = newStep(shipped)
  assert.equal(failures.length, 1)
  assert.match(failures[0], /stress-steps\/newKind\.mjs is added to the old places/)
})

test("an unlisted stress step is refused in either state", () => {
  for (const present of [shipped, notShipped]) {
    const failures = oldPlaceFailures({ ...withFile(`${STEPS}/newKind.mjs`), present })
    assert.ok(
      failures.some((each) => /newKind\.mjs: is new in an old test place/.test(each)),
    )
    assert.ok(
      failures.some((each) =>
        /newKind\.mjs: must be named by exactly one legacy/.test(each),
      ),
    )
  }
})

test("a legacy entry must be an existing old place of the same area", () => {
  const failures = oldPlaceFailures({
    ...base,
    legacyLists: [
      {
        path: "verification/eval/desktop/legacy.json",
        list: {
          area: "desktop",
          stress: ["reply"],
          checks: ["verification/desktop/scripts/gone.mjs"],
        },
      },
    ],
  })
  assert.deepEqual(failures, [
    `verification/eval/desktop/legacy.json: stress names ${STEPS}/reply.mjs, which is not an old place of desktop`,
    "verification/eval/desktop/legacy.json: checks names verification/desktop/scripts/gone.mjs, which does not exist",
    "verification/eval/desktop/legacy.json: checks names verification/desktop/scripts/gone.mjs, which is not an old place of desktop",
  ])
})

test("every stress step is named by exactly one legacy step field", () => {
  const twice = oldPlaceFailures({
    ...base,
    legacyLists: [
      {
        path: "verification/eval/turns/legacy.json",
        list: { ...base.legacyLists[0].list, placeholders: ["reply"] },
      },
    ],
  })
  assert.deepEqual(twice, [
    `${STEPS}/reply.mjs: must be named by exactly one legacy.json step field, found verification/eval/turns/legacy.json stress, verification/eval/turns/legacy.json placeholders`,
  ])
  const none = oldPlaceFailures({
    ...base,
    legacyLists: [
      {
        path: "verification/eval/turns/legacy.json",
        list: {
          area: "turns",
          checks: ["verification/desktop/scripts/turn-outcomes.mjs"],
        },
      },
    ],
  })
  assert.deepEqual(none, [
    `${STEPS}/reply.mjs: must be named by exactly one legacy.json step field, found none`,
  ])
})

test("empty legacy lists with the bridge still present pass", () => {
  assert.deepEqual(
    oldPlaceFailures({
      ...base,
      lists: [
        {
          path: TURNS,
          places: base.lists[0].places.filter(
            (each) => !each.path.includes("stress-steps"),
          ),
        },
        base.lists[1],
        base.lists[2],
      ],
      files: base.files.filter((file) => !file.includes("stress-steps")),
      legacyLists: [
        { path: "verification/eval/turns/legacy.json", list: { area: "turns" } },
      ],
    }),
    [],
  )
})

test("a legacy list without the bridge must be empty", () => {
  assert.deepEqual(oldPlaceFailures({ ...base, bridgeExists: false }), [
    "verification/eval/turns/legacy.json: lists old steps or checks, but verification/eval/legacy that runs them is gone",
  ])
})

test("the base is the pull request's target in CI and main otherwise", () => {
  assert.equal(baseRef({ GITHUB_BASE_REF: "release" }), "origin/release")
  assert.equal(baseRef({}), "origin/main")
})

test("the capability registry keeps new stress steps open until it ships a window and mock agents", () => {
  const env = (capabilities) => ({
    repoRoot: "/repo",
    platform: "linux",
    gatewayBinary: () => undefined,
    exists: () => false,
    readText: (path) =>
      path.endsWith("capabilities/eval.json")
        ? JSON.stringify({ capabilities })
        : undefined,
    listDirectories: () => [],
    packageRoot: () => "/mock-agents",
  })
  assert.equal(stepsStillOpen(detect(env([]))), true)
  assert.equal(stepsStillOpen(detect(env(["agent.mock"]))), true)
})
