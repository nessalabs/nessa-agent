import assert from "node:assert/strict"
import test from "node:test"
import { registry } from "../../verification/eval/src/capabilities.ts"
import {
  CHAOS_RUNNERS,
  PAIR_RUNNER,
  SCRIPTED_RUNNER,
  STRESS_RUNNER,
} from "../../verification/eval/src/layout.ts"
import { SEAM_COMMIT } from "./eval-old-places.mjs"
import {
  baseLists,
  baseRef,
  comparesBase,
  computedImporters,
  crateRootOf,
  FOLDER_POINTERS,
  isPointer,
  lastAreaFailures,
  lineFeeds,
  mockAgentsPin,
  namedPaths,
  oldPlaceFailures,
  PACKAGE,
  packageScripts,
  pinnedAtSeam,
  POINTER_FILES,
  readsReferences,
  relativeImports,
  resolvedCommand,
  runPaths,
  scriptedChecks,
  shippedByRepo,
  SOURCE_COMMENTS,
  STRESS_PLAN,
  stepsStillOpen,
  stressRunners,
} from "./eval-old-places.mjs"

const CENSUS = "verification/eval/census/old-places.json"
const TURNS = "verification/eval/turns/old-places.json"
const DESKTOP = "verification/eval/desktop/old-places.json"
const STEPS = "verification/desktop/scripts/stress-steps"
const EVIDENCE = "verification/desktop/evidence"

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
        place("scripts/smoke-example.mjs"),
        place("scripts/mcp-test-server/fixtures/example-frames.json"),
        place("verification/desktop/fixtures/example-check/state.json"),
        place("verification/desktop/scripts/example-check.mjs"),
      ],
    },
    {
      path: DESKTOP,
      places: [
        place("scripts/desktop/native-smoke-example.mjs", "desktop", "A4"),
        place("scripts/e2e-example.mjs", "desktop", "A4"),
      ],
    },
    {
      path: CENSUS,
      places: [
        place(`${EVIDENCE}/**`, "core", "final", { open: true }),
        place(
          "scripts/mcp-test-server/scenarios/enterprise/P9-9.mjs",
          "enterprise",
          "final",
        ),
      ],
    },
  ],
  files: [
    `${STEPS}/reply.mjs`,
    "scripts/smoke-example.mjs",
    "scripts/mcp-test-server/fixtures/example-frames.json",
    "scripts/mcp-test-server/scenarios/enterprise/P9-9.mjs",
    "verification/desktop/fixtures/example-check/state.json",
    "verification/desktop/scripts/example-check.mjs",
    `${EVIDENCE}/reply/shot.png`,
    "scripts/desktop/native-smoke-example.mjs",
    "scripts/desktop/build.mjs",
    "scripts/e2e-example.mjs",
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
        checks: ["verification/desktop/scripts/example-check.mjs"],
      },
    },
    { path: "verification/eval/issues/legacy.json", list: { area: "issues" } },
  ],
  bridgeExists: true,
  base: null,
  present: notShipped,
}

const withFile = (...files) => ({ ...base, files: [...base.files, ...files] })

const atBase = () => ({
  ref: "origin/main",
  paths: new Set(base.lists.flatMap(({ places }) => places.map(({ path }) => path))),
  lists: new Map(base.lists.map(({ path, places }) => [path, places.map((p) => p.path)])),
})

const TURNS_REPLACED = "verification/eval/turns/replaced.json"

const withoutSmoke = (receipts) =>
  oldPlaceFailures({
    ...base,
    files: base.files.filter((file) => file !== "scripts/smoke-example.mjs"),
    lists: [
      {
        path: TURNS,
        places: base.lists[0].places.filter(
          ({ path }) => path !== "scripts/smoke-example.mjs",
        ),
      },
      base.lists[1],
      base.lists[2],
    ],
    base: atBase(),
    receipts,
  })

test("a place gone from an area list since the base tip needs a receipt in the area's replaced.json", () => {
  assert.deepEqual(withoutSmoke([]), [
    `${TURNS}: scripts/smoke-example.mjs was listed at origin/main and is gone; add it to ${TURNS_REPLACED} with the (rule, scenario) cases that replace it (docs/design/eval-suite.md)`,
  ])
  assert.deepEqual(
    withoutSmoke([
      { path: TURNS_REPLACED, area: "turns", replaced: ["scripts/smoke-example.mjs"] },
    ]),
    [],
  )
  assert.equal(
    withoutSmoke([
      {
        path: "verification/eval/issues/replaced.json",
        area: "issues",
        replaced: ["scripts/smoke-example.mjs"],
      },
    ]).length,
    1,
  )
})

test("a replaced place must be off every list, and an unreadable replaced.json fails", () => {
  assert.deepEqual(
    oldPlaceFailures({
      ...base,
      receipts: [
        { path: TURNS_REPLACED, area: "turns", replaced: ["scripts/e2e-example.mjs"] },
        { path: "verification/eval/issues/replaced.json", area: "issues", error: "bad" },
      ],
    }),
    [
      `${TURNS_REPLACED}: scripts/e2e-example.mjs is still on an old-place list; a replaced place is deleted, so it leaves the list in the same change`,
      "verification/eval/issues/replaced.json: bad",
    ],
  )
})

test("the engine imports no old place, whatever its phase", () => {
  const failures = oldPlaceFailures({
    ...base,
    sources: {
      "verification/eval/src/world.ts": [
        'import { a } from "../../../scripts/smoke-example.mjs"',
        'const b = await import("../../../scripts/mcp-test-server/scenarios/enterprise/P9-9.mjs")',
        'const c = new URL("../../desktop/evidence/reply/shot.png", import.meta.url)',
        'import { d } from "./api.ts"',
      ].join("\n"),
    },
  })
  assert.deepEqual(
    failures.filter((each) => each.startsWith("verification/eval/src/")),
    [
      "verification/eval/src/world.ts: imports scripts/smoke-example.mjs, an old place (phase A1); the engine depends on no old file, so move what it needs into verification/eval/src/",
      "verification/eval/src/world.ts: imports scripts/mcp-test-server/scenarios/enterprise/P9-9.mjs, an old place (phase final); the engine depends on no old file, so move what it needs into verification/eval/src/",
      "verification/eval/src/world.ts: imports verification/desktop/evidence/reply/shot.png, an old place (phase final); the engine depends on no old file, so move what it needs into verification/eval/src/",
    ],
  )
})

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
        `${EVIDENCE}/new-check/shot.png`,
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
    files: base.files.filter((file) => file !== "scripts/smoke-example.mjs"),
  })
  assert.deepEqual(failures, [
    `${TURNS}: scripts/smoke-example.mjs no longer exists; take it off the list in the change that deletes it`,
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
      places: [
        ...base.lists[2].places,
        place("scripts/e2e-shared-example.mjs", "turns", "A1"),
      ],
    },
  ]
  const failures = oldPlaceFailures({
    ...withFile("scripts/e2e-shared-example.mjs"),
    lists,
  })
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
      `${CENSUS}: scripts/e2e-shared-example.mjs has phase A1; the shared list holds only phase final`,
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

test("a list that adds an entry against the base tip is refused", () => {
  assert.deepEqual(oldPlaceFailures({ ...base, base: atBase() }), [])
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
    base: atBase(),
  })
  assert.deepEqual(failures, [
    `${TURNS}: scripts/smoke-newthing.mjs is added to the old places against origin/main; old places only shrink, and new checks go under verification/eval/<area>/ (docs/design/eval-suite.md) (if this branch is behind origin/main, merge main first)`,
  ])
})

test("moving an entry between lists is not an addition", () => {
  const lists = [
    { path: TURNS, places: base.lists[0].places },
    { path: DESKTOP, places: [base.lists[1].places[0]] },
    {
      path: CENSUS,
      places: [
        ...base.lists[2].places,
        place("scripts/e2e-example.mjs", "desktop", "final"),
      ],
    },
  ]
  assert.deepEqual(oldPlaceFailures({ ...base, lists, base: atBase() }), [])
})

const newStep = (present) =>
  oldPlaceFailures({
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
    base: atBase(),
    present,
  })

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

test("a new enterprise chaos action follows the same transition as a stress step", () => {
  const action = "verification/desktop/scripts/chaos-actions/newFault.mjs"
  const added = (present) =>
    oldPlaceFailures({
      ...withFile(action),
      lists: [
        { path: TURNS, places: base.lists[0].places },
        base.lists[1],
        base.lists[2],
        {
          path: "verification/eval/enterprise/old-places.json",
          places: [place(action, "enterprise", "A2")],
        },
      ],
      base: atBase(),
      present,
    })
  assert.deepEqual(added(notShipped), [])
  assert.equal(added(shipped).length, 1)
  assert.match(
    added(shipped)[0],
    /chaos-actions\/newFault\.mjs is added to the old places/,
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
          checks: ["verification/desktop/scripts/example-check.mjs"],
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
  assert.equal(baseRef({ GITHUB_BASE_REF: "" }), "origin/main")
  assert.equal(baseRef({}), "origin/main")
})

test("CI compares on pull requests and the merge queue, not on pushes; local runs always compare", () => {
  const ci = (event) => ({ GITHUB_ACTIONS: "true", GITHUB_EVENT_NAME: event })
  assert.equal(comparesBase(ci("pull_request")), true)
  assert.equal(comparesBase(ci("merge_group")), true)
  assert.equal(comparesBase(ci("push")), false)
  assert.equal(comparesBase(ci("schedule")), false)
  assert.equal(comparesBase({}), true)
})

const gitAt = (lists) => (args) => {
  if (args[0] === "rev-parse") return lists === undefined ? undefined : "abc\n"
  const path = args[1].slice(args[1].indexOf(":") + 1)
  return Object.hasOwn(lists, path) ? JSON.stringify(lists[path]) : undefined
}

test("the base lists are read at the base tip, without a merge base", () => {
  const read = baseLists(
    {
      GITHUB_ACTIONS: "true",
      GITHUB_EVENT_NAME: "pull_request",
      GITHUB_BASE_REF: "main",
    },
    gitAt({ [TURNS]: [place("scripts/smoke-example.mjs")] }),
  )
  assert.equal(read.ref, "origin/main")
  assert.deepEqual([...read.paths], ["scripts/smoke-example.mjs"])
  assert.deepEqual([...read.lists], [[TURNS, ["scripts/smoke-example.mjs"]]])
  assert.equal(baseLists({}, gitAt({})), null)
  assert.equal(
    baseLists({ GITHUB_ACTIONS: "true", GITHUB_EVENT_NAME: "push" }, gitAt(undefined)),
    null,
  )
})

test("an unreadable base skips the comparison locally and fails it in CI", () => {
  assert.equal(baseLists({}, gitAt(undefined)), null)
  const unread = baseLists(
    {
      GITHUB_ACTIONS: "true",
      GITHUB_EVENT_NAME: "pull_request",
      GITHUB_BASE_REF: "main",
    },
    gitAt(undefined),
  )
  assert.deepEqual(unread, { ref: "origin/main", paths: null })
  assert.deepEqual(oldPlaceFailures({ ...base, base: unread }), [
    "verification/eval/*/old-places.json: could not read the base lists at origin/main; fetch it before this check",
  ])
})

test("relative imports are read from every static, dynamic and URL form", () => {
  const text = [
    'import { a } from "./a.mjs"',
    'export { b } from "../lib/b.mjs"',
    'import "./side.mjs"',
    'const c = await import("./c.mjs")',
    'const png = new URL("./d.png", import.meta.url)',
    'import { e } from "node:fs"',
    '// import { f } from "./f.mjs"',
  ].join("\n")
  assert.deepEqual(relativeImports("verification/desktop/scripts/x/y.mjs", text).sort(), [
    "verification/desktop/scripts/lib/b.mjs",
    "verification/desktop/scripts/x/a.mjs",
    "verification/desktop/scripts/x/c.mjs",
    "verification/desktop/scripts/x/d.png",
    "verification/desktop/scripts/x/side.mjs",
  ])
})

const importing = (importerList, importer, sources) =>
  oldPlaceFailures({
    ...base,
    lists: [
      {
        path: TURNS,
        places: [
          ...base.lists[0].places,
          place("scripts/conversation-smoke/example-png.mjs"),
        ],
      },
      {
        path: DESKTOP,
        places: [
          ...base.lists[1].places,
          ...(importerList === DESKTOP ? [place(importer, "desktop", "A4")] : []),
        ],
      },
      {
        path: CENSUS,
        places: [
          ...base.lists[2].places,
          ...(importerList === CENSUS ? [place(importer, "desktop", "final")] : []),
        ],
      },
    ],
    files: [...base.files, "scripts/conversation-smoke/example-png.mjs", importer],
    sources,
  })

test("a file another phase's file imports must be final", () => {
  const importer = `${STEPS}/attach.mjs`
  const failures = importing(DESKTOP, importer, {
    [importer]:
      'import { png } from "../../../../scripts/conversation-smoke/example-png.mjs"',
  })
  assert.ok(
    failures.includes(
      `${TURNS}: scripts/conversation-smoke/example-png.mjs (phase A1) is named by ${importer} (phase A4); move it to ${CENSUS} as phase final, keeping its area`,
    ),
  )
  const finalImporter = "verification/desktop/scripts/lib/example-tour.test.mjs"
  assert.deepEqual(
    importing(CENSUS, finalImporter, {
      [finalImporter]:
        'const png = new URL("../../../../scripts/conversation-smoke/example-png.mjs", import.meta.url)',
    }),
    [
      `${TURNS}: scripts/conversation-smoke/example-png.mjs (phase A1) is named by ${finalImporter} (phase final); move it to ${CENSUS} as phase final, keeping its area`,
    ],
  )
})

test("a repo-relative path string names an old place the way an import does", () => {
  const importer = `${STEPS}/attach.mjs`
  const named = importing(DESKTOP, importer, {
    [importer]: [
      'const png = join(root, "scripts/conversation-smoke/example-png.mjs")',
      '// "scripts/smoke-example.mjs" in a comment is not a reference',
      "const each = `scripts/${name}.mjs`",
    ].join("\n"),
  }).filter((failure) => failure.includes(" is named by "))
  assert.deepEqual(named, [
    `${TURNS}: scripts/conversation-smoke/example-png.mjs (phase A1) is named by ${importer} (phase A4); move it to ${CENSUS} as phase final, keeping its area`,
  ])
})

test("a file on no list may name only final places", () => {
  const failures = oldPlaceFailures({
    ...base,
    sources: {
      "verification/eval/src/example.ts": 'const old = "scripts/smoke-example.mjs"',
      "scripts/example-tool.test.mjs": 'const old = "scripts/e2e-example.mjs"',
    },
  })
  assert.deepEqual(failures, [
    `${TURNS}: scripts/smoke-example.mjs (phase A1) is named by verification/eval/src/example.ts (on no old-place list); move it to ${CENSUS} as phase final, keeping its area`,
    `${DESKTOP}: scripts/e2e-example.mjs (phase A4) is named by scripts/example-tool.test.mjs (on no old-place list); move it to ${CENSUS} as phase final, keeping its area`,
  ])
})

const POINTING = {
  ".github/workflows/ci.yml": "      - run: node scripts/smoke-example.mjs",
  [SOURCE_COMMENTS]:
    'export const cleanScripts = [\n  "scripts/e2e-example.mjs",\n  "verification/desktop/scripts/example-check.mjs",\n]',
  ".gitattributes": "scripts/desktop/native-smoke-example.mjs text eol=lf",
  "eslint.config.js": 'export default [{ files: ["scripts/smoke-example.mjs"] }]',
}

test("a pointer may name an old place of any phase and is never an importer", () => {
  assert.ok(POINTER_FILES.every((pointer) => typeof pointer === "string"))
  assert.ok(Object.keys(POINTING).every(isPointer))
  assert.ok(isPointer(PACKAGE))
  assert.equal(isPointer("scripts/example-tool.test.mjs"), false)
  assert.deepEqual(
    oldPlaceFailures({
      ...withFile(".github/workflows/ci.yml", ...Object.keys(POINTING)),
      sources: POINTING,
      scripts: {
        "smoke:example": "node scripts/smoke-example.mjs",
        "native:example": "node scripts/desktop/native-smoke-example.mjs",
        p9: "node scripts/mcp-test-server/scenarios/enterprise/P9-9.mjs",
      },
    }),
    [],
  )
})

test("a pointer naming a file that no longer exists is refused", () => {
  assert.deepEqual(
    oldPlaceFailures({
      ...base,
      sources: {
        [SOURCE_COMMENTS]:
          'export const cleanScripts = [\n  "scripts/e2e-gone.mjs",\n  "verification/desktop/scripts",\n]',
        ".gitattributes": "scripts/smoke-gone.mjs text eol=lf",
      },
      scripts: { "smoke:gone": "node scripts/smoke-gone.mjs" },
    }),
    [
      `${SOURCE_COMMENTS} names scripts/e2e-gone.mjs, which no longer exists; the pull request that deleted it removes this line`,
      ".gitattributes names scripts/smoke-gone.mjs, which no longer exists; the pull request that deleted it removes this line",
      "package.json#scripts.smoke:gone names scripts/smoke-gone.mjs, which no longer exists; the pull request that deleted it removes this line",
    ],
  )
})

const P9 = "scripts/mcp-test-server/scenarios/enterprise/P9-9.mjs"

const P9_NAMERS = {
  "verification/desktop/scripts/example-check.mjs": `import "../../../scripts/smoke-example.mjs"\nimport "../../../${P9}"`,
  "verification/eval/src/example.ts": `const scenario = "${P9}"`,
}

test("a final entry's importers are derived from the tree, never stored", () => {
  const inputs = { ...base, sources: P9_NAMERS, scripts: { "test:p9": `node ${P9}` } }
  assert.deepEqual(oldPlaceFailures(inputs), [])
  const places = inputs.lists.flatMap(({ path, places }) =>
    places.map((place) => ({ list: path, place })),
  )
  assert.deepEqual(
    computedImporters(places, inputs.sources, inputs.scripts, inputs.files).get(P9),
    [
      {
        referrer: "verification/desktop/scripts/example-check.mjs",
        phase: "A1",
        through: undefined,
      },
      {
        referrer: "verification/eval/src/example.ts",
        phase: undefined,
        through: undefined,
      },
    ],
  )
  const stored = [
    {
      path: TURNS,
      places: [place("scripts/smoke-example.mjs", "turns", "A1", { importers: [] })],
    },
    {
      path: CENSUS,
      places: [
        place(P9, "enterprise", "final", {
          importers: ["verification/eval/src/example.ts"],
        }),
      ],
    },
  ]
  const failures = oldPlaceFailures({ ...base, lists: stored })
  for (const [list, path] of [
    [TURNS, "scripts/smoke-example.mjs"],
    [CENSUS, P9],
  ])
    assert.ok(
      failures.includes(
        `${list}: ${path} has an importers field; importers are derived from the tree, not stored, so leave it out`,
      ),
    )
})

test("an area deleting a file that names a final place leaves the census list alone", () => {
  const before = { ...base, sources: P9_NAMERS }
  assert.deepEqual(oldPlaceFailures(before), [])
  const deleted = "verification/desktop/scripts/example-check.mjs"
  const census = before.lists[2]
  const after = {
    ...before,
    lists: [
      {
        path: TURNS,
        places: before.lists[0].places.filter(({ path }) => path !== deleted),
      },
      before.lists[1],
      census,
    ],
    files: before.files.filter((file) => file !== deleted),
    sources: Object.fromEntries(
      Object.entries(P9_NAMERS).filter(([file]) => file !== deleted),
    ),
    legacyLists: [
      {
        path: "verification/eval/turns/legacy.json",
        list: { area: "turns", stress: ["reply"], checks: [] },
      },
      before.legacyLists[1],
    ],
  }
  assert.deepEqual(oldPlaceFailures(after), [])
  assert.equal(after.lists[2], base.lists[2])
})

test("a file named only from its own phase, or itself final, passes", () => {
  assert.deepEqual(
    oldPlaceFailures({
      ...base,
      sources: {
        "verification/desktop/scripts/example-check.mjs": `import "../../../scripts/smoke-example.mjs"\nimport "../../../${P9}"`,
      },
    }),
    [],
  )
})

const FOLDER_PLACES = [
  place("verification/example-walk/lib/a.mjs", "turns", "A1"),
  place("verification/example-walk/lib/b.mjs", "desktop", "A4"),
  place("verification/example-walk/lib/c.mjs", "enterprise", "final"),
]

const withFolder = (sources, { files = [], present = true } = {}) => {
  const listed = FOLDER_PLACES.map(({ path }) => path)
  return oldPlaceFailures({
    ...base,
    lists: [
      { path: TURNS, places: [...base.lists[0].places, FOLDER_PLACES[0]] },
      { path: DESKTOP, places: [...base.lists[1].places, FOLDER_PLACES[1]] },
      { path: CENSUS, places: [...base.lists[2].places, FOLDER_PLACES[2]] },
    ],
    files: [...base.files, ...(present ? listed : []), ...files],
    sources,
  })
}

const throughLib = (referrer, where = "on no old-place list") => [
  `${TURNS}: verification/example-walk/lib/a.mjs (phase A1) is named by ${referrer} (${where}, through the folder verification/example-walk/lib); move it to ${CENSUS} as phase final, keeping its area`,
  `${DESKTOP}: verification/example-walk/lib/b.mjs (phase A4) is named by ${referrer} (${where}, through the folder verification/example-walk/lib); move it to ${CENSUS} as phase final, keeping its area`,
]

test("a folder a file names is a reference to every listed place under it", () => {
  assert.deepEqual(
    withFolder({
      "verification/eval/src/walk.ts":
        'readdirSync(join(root, "verification/example-walk/lib"))',
    }),
    throughLib("verification/eval/src/walk.ts"),
  )
  assert.deepEqual(
    withFolder(
      {
        "verification/example-walk/walk.mjs":
          'readdirSync(new URL("./lib", import.meta.url))',
      },
      {
        files: ["verification/example-walk/walk.mjs"],
      },
    ).filter((failure) => failure.includes(" is named by ")),
    throughLib("verification/example-walk/walk.mjs"),
  )
})

test("a folder a file sits in, and a Rust path a later join extends, are not folder references", () => {
  assert.deepEqual(
    withFolder(
      {
        "verification/example-walk/lib/d.mjs":
          'const root = new URL("../../../..", import.meta.url)\nconst here = new URL("./", import.meta.url)',
      },
      { files: ["verification/example-walk/lib/d.mjs"] },
    ).filter((failure) => failure.includes(" is named by ")),
    [],
  )
  assert.deepEqual(
    withFolder(
      {
        "crates/x/tests/walk.rs":
          'let lib = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../verification/example-walk/lib");',
      },
      { files: ["crates/x/Cargo.toml", "crates/x/tests/walk.rs"] },
    ),
    [],
  )
})

test("a folder named as a pointer passes while it exists and fails once it is gone", () => {
  const walkers = {
    "src/desktop/styles.test.ts": 'walk(join(root, "verification/desktop/scripts"))',
    justfile: "spec:\n    spec-test verify --specs verification/example-walk/lib",
    "tsconfig.json": '{ "include": ["src", "verification/example-walk/lib"] }',
  }
  assert.ok(isPointer("justfile") && isPointer("tsconfig.json"))
  assert.ok(
    FOLDER_POINTERS["src/desktop/styles.test.ts"].includes(
      "verification/desktop/scripts",
    ),
  )
  assert.deepEqual(withFolder(walkers, { files: Object.keys(walkers) }), [])
  assert.deepEqual(
    withFolder(
      {
        justfile: walkers.justfile,
        "tsconfig.json": '{ "include": ["verification/desktop/gone"] }',
      },
      { files: ["justfile", "tsconfig.json"], present: false },
    ).filter((failure) => failure.includes(" names ")),
    [
      "justfile names verification/example-walk/lib, which no longer exists; the pull request that deleted it removes this line",
      "tsconfig.json names verification/desktop/gone, which no longer exists; the pull request that deleted it removes this line",
    ],
  )
  assert.deepEqual(
    oldPlaceFailures({
      ...base,
      lists: [],
      legacyLists: [],
      files: ["src/desktop/styles.test.ts"],
      sources: { "src/desktop/styles.test.ts": walkers["src/desktop/styles.test.ts"] },
    }),
    [
      "src/desktop/styles.test.ts names verification/desktop/scripts, which no longer exists; the pull request that deleted it removes this line",
    ],
  )
})

test("records, binaries, built output and the lists themselves are not read for references", () => {
  for (const file of [
    "docs/design/eval-suite.md",
    "verification/example/CHECKLIST.md",
    `${EVIDENCE}/reply/run.log`,
    "verification/state-models/notes.txt",
    "node_modules/x/index.js",
    "crates/x/target/debug/build.rs",
    "verification/desktop/fixtures/a.png",
    TURNS,
    "verification/eval/turns/legacy.json",
    "package.json",
  ])
    assert.equal(readsReferences(file), false, file)
  for (const file of [
    "verification/eval/src/run.ts",
    ".github/workflows/ci.yml",
    "crates/x/src/lib.rs",
    "justfile",
  ])
    assert.equal(readsReferences(file), true, file)
})

test("named paths come from imports, URL forms and repo-relative strings, not comments", () => {
  assert.deepEqual(
    namedPaths(
      "verification/eval/src/x.ts",
      [
        'import { a } from "./a.ts"',
        'const b = "verification/desktop/scripts/b.mjs"',
        "const c = `${root}/scripts/c.mjs`",
        'const d = "crates/x/scripts/d.mjs"',
        'const e = "../../scripts/e.mjs"',
        '// "scripts/f.mjs"',
        'const g = "scripts/folder/"',
      ].join("\n"),
    ).sort(),
    ["scripts/c.mjs", "verification/desktop/scripts/b.mjs", "verification/eval/src/a.ts"],
  )
  assert.deepEqual(
    namedPaths(
      ".github/workflows/ci.yml",
      "# node scripts/a.mjs\n  run: node ./scripts/b.mjs",
    ),
    ["scripts/b.mjs"],
  )
})

test("relative path strings resolve against the referring file's folder and count only when they exist", () => {
  const known = (path) =>
    [
      "verification/desktop/scripts/example-widgets.mjs",
      "scripts/smoke-example.mjs",
    ].includes(path)
  assert.deepEqual(
    namedPaths(
      "verification/desktop/scripts/lib/example.test.mjs",
      [
        'const a = join(here, "../example-widgets.mjs")',
        'const b = join(here, "../gone.mjs")',
        "const c = `../${name}.mjs`",
        'const d = "../../../../../outside.mjs"',
      ].join("\n"),
      { known },
    ),
    ["verification/desktop/scripts/example-widgets.mjs"],
  )
  assert.deepEqual(
    namedPaths("scripts/tool.py", 'open("./smoke-example.mjs")\n# open("./x.mjs")', {
      known,
    }),
    ["scripts/smoke-example.mjs"],
  )
})

test("an HTML page names what its src and href attributes load, and its comments are not read", () => {
  const page = "verification/desktop/fixtures/example/index.html"
  const known = (path) =>
    [
      "verification/desktop/fixtures/example/main.tsx",
      "verification/desktop/fixtures/example/style.css",
      "verification/desktop/fixtures/example/old.tsx",
    ].includes(path)
  assert.deepEqual(
    namedPaths(
      page,
      [
        '<script type="module" src="./main.tsx"></script>',
        '<link rel="stylesheet" href="style.css" />',
        '<a href="https://example.com/x.html">x</a>',
        '<!-- <script src="./old.tsx"></script> -->',
      ].join("\n"),
      { known },
    ).sort(),
    [
      "verification/desktop/fixtures/example/main.tsx",
      "verification/desktop/fixtures/example/style.css",
    ],
  )
})

test("a Rust path joined after CARGO_MANIFEST_DIR resolves against the crate root, and comments are not read", () => {
  const files = [
    "crates/x/Cargo.toml",
    "crates/x/tests/a/b.rs",
    "scripts/mcp-test-server/scenarios/example-reply.json",
    "scripts/mcp-test-server/example-server.mjs",
    "verification/hook-behavior/example_cmd.py",
    "verification/desktop/scripts/example-runner.mjs",
  ]
  const crateRoot = crateRootOf(files)("crates/x/tests/a/b.rs")
  assert.equal(crateRoot, "crates/x")
  const text = [
    "//! Runs scripts/smoke-example.mjs by hand.",
    "/* verification/desktop/scripts/example-runner.mjs */",
    'let hook = PathBuf::from(env!("CARGO_MANIFEST_DIR"))',
    '    .join("../../verification/hook-behavior/example_cmd.py");',
    'let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/mcp-test-server");',
    'fixture(&scripts.join("scenarios/example-reply.json"));',
    'let server = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/mcp-test-server/example-server.mjs");',
    "fn f<'a>(x: &'a str) -> char { '/' } // scripts/smoke-example.mjs",
  ].join("\n")
  assert.deepEqual(
    namedPaths("crates/x/tests/a/b.rs", text, {
      known: (path) => files.includes(path),
      crateRoot,
    }).sort(),
    [
      "scripts/mcp-test-server/example-server.mjs",
      "scripts/mcp-test-server/scenarios/example-reply.json",
      "verification/hook-behavior/example_cmd.py",
    ],
  )
})

test("package.json scripts are referrers by name, and a workflow's pnpm script is resolved", () => {
  const scripts = packageScripts(
    JSON.stringify({
      scripts: {
        "test:e2e:stress": `node ${STRESS_RUNNER}`,
        "stress:all": "pnpm test:e2e:stress -- --rounds 2",
        pair: `node ${PAIR_RUNNER}`,
        other: "node scripts/ci-plan.mjs",
      },
    }),
  )
  assert.deepEqual(stressRunners(scripts), [
    STRESS_RUNNER,
    PAIR_RUNNER,
    "test:e2e:stress",
    "stress:all",
    "pair",
  ])
  assert.equal(
    resolvedCommand("pnpm run stress:all --only reply", scripts),
    `pnpm run stress:all --only reply\npnpm test:e2e:stress -- --rounds 2\nnode ${STRESS_RUNNER}`,
  )
  assert.deepEqual(packageScripts("{}"), {})
})

test("product test fixtures and review evidence are kept outside the old places", () => {
  assert.deepEqual(
    oldPlaceFailures(
      withFile(
        "verification/agents/golden/new-golden.json",
        "verification/agents/recordings/new-vendor-1.0.json",
        "verification/agents/golden.rs",
        "verification/hook-behavior/evidence/kiro/rows.jsonl",
      ),
    ),
    [],
  )
  const lists = [
    {
      path: TURNS,
      places: [...base.lists[0].places, place("verification/agents/golden/a.json")],
    },
    base.lists[1],
    base.lists[2],
  ]
  assert.deepEqual(
    oldPlaceFailures({ ...withFile("verification/agents/golden/a.json"), lists }),
    [
      `${TURNS}: verification/agents/golden/a.json is kept outside the old places (REVIEW_EVIDENCE, PRODUCT_TEST_FIXTURES); take it off the list`,
    ],
  )
})

const STRESS_PLAN_TEXT = [
  "const RUN_KNOBS = {",
  "  seed: { default: 1 },",
  "  rounds: { default: 16 },",
  "}",
].join("\n")

const RUNNERS = [PAIR_RUNNER, STRESS_RUNNER]

const withWorkflow = (text, scripts = {}) =>
  oldPlaceFailures({
    ...withFile(...RUNNERS),
    lists: [
      base.lists[0],
      base.lists[1],
      {
        path: CENSUS,
        places: [
          ...base.lists[2].places,
          ...RUNNERS.map((runner) => place(runner, "core", "final")),
        ],
      },
    ],
    sources: {
      [STRESS_PLAN]: STRESS_PLAN_TEXT,
      [`${STEPS}/reply.mjs`]: 'export const plan = { knob: "replies", shuffled: 1 }',
    },
    scripts: {
      "test:e2e:stress": `node ${STRESS_RUNNER}`,
      ...scripts,
    },
    workflows: [{ path: ".github/workflows/ci.yml", text }],
  })

test("a workflow may name listed old places, folders, globs, other scripts and listed steps", () => {
  assert.deepEqual(
    withWorkflow(
      [
        "      - run: cat scripts/smoke-example.mjs",
        "      - run: node verification/desktop/scripts/example-check.mjs --out x",
        "      - run: node --test scripts/mcp-test-server/*.test.mjs",
        "      - run: pnpm exec tsc --noEmit -p verification/eval",
        "      - run: node scripts/ci-plan.mjs",
        "      # node verification/desktop/scripts/gone.mjs",
        '          only="$(jq -r .pair verification/eval/enterprise/legacy.json)"',
        `          node ${PAIR_RUNNER} --only "$only" --rounds 3`,
        "          pnpm test:e2e:stress -- --only reply --seed 1 --rounds 3 --replies 2",
      ].join("\n"),
    ),
    [],
  )
})

test("a workflow naming a deleted old script, an unlisted step or a gone knob is refused", () => {
  const failures = withWorkflow(
    [
      "      - run: node verification/desktop/scripts/example-gone.mjs --out x",
      "      - run: node scripts/smoke-gone.mjs",
      `          node ${STRESS_RUNNER} --only reply,peer --webhooks 1`,
      "      - run: pnpm run smoke:gone",
      "      - run: pnpm test:e2e:stress -- --only peer --replies 2",
    ].join("\n"),
    { "smoke:gone": "tsx scripts/smoke-gone.mjs" },
  )
  assert.deepEqual(failures, [
    "package.json#scripts.smoke:gone names scripts/smoke-gone.mjs, which no longer exists; the pull request that deleted it removes this line",
    ".github/workflows/ci.yml:1: names verification/desktop/scripts/example-gone.mjs, an old place that does not exist; the change that deletes it also deletes this line",
    ".github/workflows/ci.yml:2: names scripts/smoke-gone.mjs, an old place that does not exist; the change that deletes it also deletes this line",
    ".github/workflows/ci.yml:3: --only peer is not a stress or pair step of any legacy.json; the change that deletes it also deletes this line",
    ".github/workflows/ci.yml:3: --webhooks is not a number the stress plan or a listed stress step takes; the change that deletes its step also deletes this line",
    ".github/workflows/ci.yml:5: --only peer is not a stress or pair step of any legacy.json; the change that deletes it also deletes this line",
  ])
})

test("every old check, runner or scripted check a workflow runs is listed in some legacy.json", () => {
  const chaosRunner = CHAOS_RUNNERS.enterprise.path
  const failures = oldPlaceFailures({
    ...withFile(
      chaosRunner,
      SCRIPTED_RUNNER,
      "verification/desktop/scripts/lib/new.test.mjs",
    ),
    lists: [
      {
        path: TURNS,
        places: [
          ...base.lists[0].places,
          place("verification/desktop/scripts/lib/new.test.mjs"),
        ],
      },
      base.lists[1],
      {
        path: CENSUS,
        places: [
          ...base.lists[2].places,
          place(chaosRunner, "core", "final"),
          place(SCRIPTED_RUNNER, "core", "final"),
        ],
      },
    ],
    sources: {
      [SCRIPTED_RUNNER]: [
        "const checks = [",
        '  { name: "example-check", args: [] },',
        '  { name: "example-gone-check", args: [] },',
        "]",
        'const other = [{ name: "x" }]',
      ].join("\n"),
    },
    scripts: {
      "example:smoke": "tsx scripts/e2e-example.mjs",
      "example:scripted": `node ${SCRIPTED_RUNNER}`,
      lint: "node scripts/ci-plan.mjs",
    },
    workflows: [
      {
        path: ".github/workflows/ci.yml",
        text: [
          "      # node scripts/smoke-example.mjs",
          "      - run: node verification/desktop/scripts/example-check.mjs",
          "      - run: node scripts/smoke-example.mjs",
          "      - run: node --test verification/desktop/scripts/lib/new.test.mjs",
          `      - run: node ${chaosRunner} --waves 1`,
          "      - run: xvfb-run pnpm example:smoke && pnpm lint",
          "      - run: pnpm example:scripted -- --channel bundled",
        ].join("\n"),
      },
    ],
  })
  const fix = "list it in its area's legacy.json, or delete this line with it"
  assert.deepEqual(failures, [
    `.github/workflows/ci.yml:3: runs scripts/smoke-example.mjs, an old check no legacy.json checks lists; ${fix}`,
    `.github/workflows/ci.yml:4: runs verification/desktop/scripts/lib/new.test.mjs, an old check no legacy.json checks lists; ${fix}`,
    `.github/workflows/ci.yml:5: runs ${chaosRunner}, a chaos runner no legacy.json chaos lists; ${fix}`,
    `.github/workflows/ci.yml:6: runs scripts/e2e-example.mjs, an old check no legacy.json checks lists; ${fix}`,
    `.github/workflows/ci.yml:7: runs ${SCRIPTED_RUNNER}, which runs verification/desktop/scripts/example-gone-check.mjs, which no legacy.json checks lists; ${fix}`,
  ])
  assert.deepEqual(scriptedChecks('const checks = [\n  { name: "a", args: [] },\n]'), [
    "verification/desktop/scripts/a.mjs",
  ])
  assert.deepEqual(runPaths("node --test ./scripts/a.test.mjs scripts/*.test.mjs"), [
    "scripts/a.test.mjs",
  ])
})

const PRE_SEAM =
  "git+https://github.com/nessalabs/mock-agents.git#baed514b353d6bee9d51bb9a51a82e065ad76eb9"
const AT_SEAM = `git+https://github.com/nessalabs/mock-agents.git#${SEAM_COMMIT}`
const PAST_SEAM = `git+https://github.com/nessalabs/mock-agents.git#${"a".repeat(40)}`

test("the mock-agents pin is at the seam when it names the seam or a commit after it", () => {
  assert.equal(pinnedAtSeam(PRE_SEAM), false)
  assert.equal(pinnedAtSeam(AT_SEAM), true)
  assert.equal(pinnedAtSeam(PAST_SEAM), true)
  assert.equal(
    pinnedAtSeam("git+https://github.com/nessalabs/mock-agents.git#main"),
    false,
  )
  assert.equal(pinnedAtSeam(undefined), false)
  assert.equal(
    mockAgentsPin(
      JSON.stringify({ devDependencies: { "@nessalabs/mock-agents": AT_SEAM } }),
    ),
    AT_SEAM,
  )
  assert.equal(mockAgentsPin(JSON.stringify({ devDependencies: {} })), undefined)
  assert.equal(mockAgentsPin(JSON.stringify({})), undefined)
})

test("new stress steps stay open until the repo ships mock agents that handle turns and a Chromium window", () => {
  const marked = { absence: () => undefined }
  const entries = (overrides) => ({ ...registry, ...overrides })
  const unshipped = registry["agent.mock.native"]
  const window = entries({
    "world.window.chromium": marked,
    "world.window.webkit": unshipped,
  })
  const noWindow = entries({ "world.window.chromium": unshipped })
  assert.equal(stepsStillOpen(shippedByRepo()), true)
  assert.equal(
    stepsStillOpen(shippedByRepo({ entries: window, handles: false, pin: AT_SEAM })),
    true,
  )
  assert.equal(
    stepsStillOpen(shippedByRepo({ entries: noWindow, handles: true, pin: AT_SEAM })),
    true,
  )
  assert.equal(
    stepsStillOpen(shippedByRepo({ entries: window, handles: true, pin: AT_SEAM })),
    false,
  )
  assert.equal(
    shippedByRepo({ entries: window, handles: true, pin: AT_SEAM })(
      "world.window.webkit",
    ),
    false,
  )
})

test("E4's flag before the pin bump keeps steps open; the bump then closes them, in either order", () => {
  const window = { ...registry, "world.window.chromium": { absence: () => undefined } }
  const open = (handles, pin) =>
    stepsStillOpen(shippedByRepo({ entries: window, handles, pin }))
  assert.equal(open(true, PRE_SEAM), true)
  assert.equal(open(false, AT_SEAM), true)
  assert.equal(open(true, AT_SEAM), false)
})

const AREA = "verification/eval/turns/old-places.json"
const OTHER = "verification/eval/issues/old-places.json"
const shared = { path: "scripts/old/runner.mjs", area: "turns", phase: "final" }
const own = { path: "scripts/old/step.mjs", area: "turns", phase: "A1" }

test("the pull request that empties the last area list also deletes the shared pieces", () => {
  const emptied = [
    { path: CENSUS, places: [shared] },
    { path: AREA, places: [] },
    { path: OTHER, places: [] },
  ]
  assert.deepEqual(lastAreaFailures(emptied, true), [
    `${CENSUS}: every area list is empty, so the pull request that emptied the last one also deletes these 1 final entries and their files`,
    "verification/eval/legacy: every area list is empty, so the pull request that emptied the last one also deletes the bridge",
  ])
  assert.deepEqual(
    lastAreaFailures([{ path: CENSUS, places: [] }, ...emptied.slice(1)], false),
    [],
  )
})

test("shared pieces and the bridge stay while any area list has entries", () => {
  assert.deepEqual(
    lastAreaFailures(
      [
        { path: CENSUS, places: [shared] },
        { path: AREA, places: [own] },
        { path: OTHER, places: [] },
      ],
      true,
    ),
    [],
  )
})

test("a Windows checkout's CRLF lines read the same as LF", () => {
  assert.equal(
    lineFeeds("const RUN_KNOBS = {\r\n  seed: 1,\r\n}\r\n"),
    "const RUN_KNOBS = {\n  seed: 1,\n}\n",
  )
})
