import assert from "node:assert/strict"
import { existsSync } from "node:fs"
import { join } from "node:path"
import { describe, test } from "node:test"
import { readWorkspace } from "../../../scripts/ci-plan.mjs"
import type { RunResult } from "./api.ts"
import { evalRoot, repoRoot } from "./capabilities.ts"
import { AREAS } from "./layout.ts"
import type { ProcessPort } from "./process.ts"
import {
  type AreaReach,
  changedFiles,
  type CrateGraph,
  parseReach,
  pathPrefix,
  readReaches,
  reachedCrates,
  reachesNothing,
  selectAreas,
} from "./reach.ts"

const graph: CrateGraph = {
  members: [
    { name: "nessa-types", dir: "crates/nessa-types" },
    { name: "nessa-conversation", dir: "crates/nessa-conversation" },
    { name: "nessa-issues", dir: "crates/nessa-issues" },
    { name: "nessa-app", dir: "src-tauri" },
    { name: "nessa-window", dir: "crates/nessa-window" },
    { name: "nessa-rules", dir: "crates/nessa-rules" },
    { name: "nessa-server", dir: "crates/nessa-server" },
  ],
  dependents: new Map([
    ["nessa-types", new Set(["nessa-conversation"])],
    ["nessa-conversation", new Set<string>()],
    ["nessa-issues", new Set<string>()],
    ["nessa-app", new Set<string>()],
    ["nessa-window", new Set(["nessa-app"])],
    ["nessa-rules", new Set(["nessa-server"])],
    ["nessa-server", new Set<string>()],
  ]),
}

const reaches: readonly AreaReach[] = [
  { area: "turns", crates: ["nessa-conversation"], paths: ["src/desktop/model/**"] },
  { area: "enterprise", crates: [], paths: ["src/desktop/teams/**"] },
  { area: "issues", crates: ["nessa-issues"], paths: ["src/desktop/issues/**"] },
  { area: "desktop", crates: [], paths: ["src-tauri/**", "package.json"] },
]

const areas = (changed: readonly string[]) => [
  ...selectAreas(reaches, changed, graph).keys(),
]

describe("which areas a change reaches", () => {
  test("a crate reaches the areas that list it and the areas of crates depending on it", () => {
    assert.deepEqual(areas(["crates/nessa-issues/src/lib.rs"]), ["issues"])
    assert.deepEqual(areas(["crates/nessa-types/src/lib.rs"]), ["turns"])
    assert.deepEqual(
      [...reachedCrates(["crates/nessa-types/src/lib.rs"], graph)],
      [
        ["nessa-types", "crates/nessa-types/src/lib.rs"],
        ["nessa-conversation", "crates/nessa-types/src/lib.rs"],
      ],
    )
  })

  test("a crate whose users end in one no reach.json lists reaches every area", () => {
    const served: CrateGraph = {
      members: graph.members,
      dependents: new Map([
        ...graph.dependents,
        ["nessa-conversation", new Set(["nessa-server"])],
      ]),
    }
    assert.deepEqual(
      [...selectAreas(reaches, ["crates/nessa-types/src/lib.rs"], served).keys()].sort(),
      [...AREAS].sort(),
    )
    assert.equal(
      selectAreas(reaches, ["crates/nessa-types/src/lib.rs"], served).get("issues"),
      "crates/nessa-types/src/lib.rs is in nessa-types, which nessa-server uses, and no reach.json lists nessa-server",
    )
  })

  test("a crate no reach.json lists, and no listed crate uses, reaches every area", () => {
    for (const file of [
      "crates/nessa-server/src/main.rs",
      "crates/nessa-rules/src/lib.rs",
    ])
      assert.deepEqual(areas([file]).sort(), [...AREAS].sort(), file)
    assert.equal(
      selectAreas(reaches, ["crates/nessa-rules/src/lib.rs"], graph).get("issues"),
      "crates/nessa-rules/src/lib.rs is in nessa-rules, which nessa-server uses, and no reach.json lists nessa-server",
    )
    assert.deepEqual(areas(["crates/nessa-window/src/lib.rs"]), ["desktop"])
    assert.deepEqual(areas(["crates/nessa-types/src/lib.rs"]), ["turns"])
  })

  test("a path reaches an area by folder prefix or exact file, never by substring", () => {
    assert.deepEqual(areas(["src/desktop/teams/Teams.tsx"]), ["enterprise"])
    assert.deepEqual(areas(["package.json"]), ["desktop"])
    assert.deepEqual(areas(["src-tauri/src/main.rs"]), ["desktop"])
    for (const file of ["src/desktop/teamsList.tsx", "verification/package.json"])
      assert.equal(
        selectAreas(reaches, [file], graph).get("enterprise"),
        `${file} is in no crate, area path or area folder`,
      )
  })

  test("a change nothing recognises reaches every area", () => {
    for (const file of [
      "src/conversation/x.ts",
      "protocol/product/v1.json",
      "pnpm-lock.yaml",
      ".github/workflows/local-auth.yml",
      "scripts/ci-plan.mjs",
      "docs/guides/headless-gateway/gateway.env",
    ])
      assert.deepEqual(areas([file]).sort(), [...AREAS].sort(), file)
  })

  test("an area's own folder reaches it; the suite's core and the build reach every area", () => {
    assert.deepEqual(areas(["verification/eval/issues/stories/a.ts"]), ["issues"])
    for (const core of [
      "verification/eval/src/run.ts",
      "verification/eval/legacy/run.ts",
      "verification/eval/package.json",
      "Cargo.lock",
      "crates/nessa-issues/Cargo.toml",
    ])
      assert.deepEqual(areas([core]).sort(), [...AREAS].sort(), core)
  })

  test("negative control: a record nothing reads reaches no area", () => {
    assert.deepEqual(
      areas([
        "docs/x.md",
        "docs/design/eval-suite.md",
        "verification/evals.md",
        "design/features/turns/a.md",
        "docs/reviews/evidence/run/shot.png",
        "crates/nessa-issues/README.md",
      ]),
      [],
    )
    assert.deepEqual(areas([]), [])
    assert.equal(reachesNothing("docs/limits.md"), false)
    assert.equal(reachesNothing("docs/state/nessa-docs.yaml"), false)
  })

  test("each area says why it was reached", () => {
    assert.equal(
      selectAreas(reaches, ["crates/nessa-types/src/a.rs"], graph).get("turns"),
      "crates/nessa-types/src/a.rs reaches nessa-conversation",
    )
  })

  test("a reach path is a file, a folder or a folder/**, and reach.json has no other field", () => {
    assert.equal(pathPrefix("src/desktop/**"), "src/desktop/")
    assert.throws(() => pathPrefix("src/*.ts"), /folder\/\*\*/)
    assert.throws(
      () =>
        parseReach(
          JSON.stringify({ area: "turns", crates: [], paths: [], tier: 1 }),
          "x",
        ),
      /unknown field tier/,
    )
    assert.throws(() => parseReach(JSON.stringify({ area: "apps" }), "x"), /area/)
  })
})

describe("the real workspace and reach.json files fail closed", () => {
  test("the reviewer's changes reach every area, and a document none", () => {
    const real = readReaches(evalRoot)
    const workspace = readWorkspace(repoRoot)
    for (const file of [
      "crates/nessa-gateway/src/socket.rs",
      "crates/nessa-conversation/src/lib.rs",
      "src/conversation/x.ts",
      "protocol/product/v1.json",
      "pnpm-lock.yaml",
      ".github/workflows/local-auth.yml",
      "scripts/ci-plan.mjs",
      "scripts/documentation-only.mjs",
    ])
      assert.deepEqual(
        [...selectAreas(real, [file], workspace).keys()].sort(),
        [...AREAS].sort(),
        file,
      )
    assert.deepEqual([...selectAreas(real, ["docs/x.md"], workspace).keys()], [])
  })
})

describe("every reach.json names what exists", () => {
  test("each listed crate is a folder under crates/ and each listed path exists", () => {
    const listed = readReaches(evalRoot)
    assert.deepEqual(
      listed.map((each) => each.area),
      [...AREAS],
    )
    const missing = listed.flatMap((reach) => [
      ...reach.crates
        .filter((crate) => !existsSync(join(repoRoot, "crates", crate, "Cargo.toml")))
        .map((crate) => `${reach.area}: crates/${crate}`),
      ...reach.paths
        .filter((path) => !existsSync(join(repoRoot, pathPrefix(path))))
        .map((path) => `${reach.area}: ${path}`),
    ])
    assert.deepEqual(missing, [])
  })
})

describe("the changed files come through the process adapter", () => {
  const port = (result: RunResult, seen: string[][] = []): ProcessPort => ({
    spawn: () => {
      throw new Error("not used")
    },
    openJsonRpc: () => {
      throw new Error("not used")
    },
    signalGroup: () => false,
    groupMembers: () => [],
    runUntil: async () => ({ status: null, stdout: "", stderr: "" }),
    signal: () => false,
    alive: () => false,
    left: () => [],
    run: (command, args) => {
      seen.push([command, ...args])
      return result
    },
  })
  const options = { ref: "origin/main", root: "/repo", env: {}, tag: "t" }

  test("git's list is read one file per line", () => {
    const seen: string[][] = []
    assert.deepEqual(
      changedFiles(
        port({ status: 0, stdout: "a/b.ts\n\nc.rs\n", stderr: "" }, seen),
        options,
      ),
      ["a/b.ts", "c.rs"],
    )
    assert.deepEqual(seen, [
      ["git", "-C", "/repo", "diff", "--name-only", "--no-renames", "origin/main"],
    ])
  })

  test("a ref git cannot read, or git missing, fails rather than reaching nothing", () => {
    assert.throws(
      () =>
        changedFiles(
          port({ status: 128, stdout: "", stderr: "fatal: bad revision\n" }),
          options,
        ),
      /exited 128: fatal: bad revision$/,
    )
    assert.throws(
      () =>
        changedFiles(
          port({ status: null, stdout: "", stderr: "spawn git ENOENT" }),
          options,
        ),
      /exited null: spawn git ENOENT/,
    )
  })
})
