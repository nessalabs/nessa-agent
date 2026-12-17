import assert from "node:assert/strict"
import test from "node:test"
import {
  catalogFileFailures,
  catalogMembers,
  catalogRevisionBase,
  catalogRevisionFailures,
  readsCatalogFile,
} from "./catalog-files.mjs"

test("[CATALOG-001|test|readers-share-snapshot] only the catalog crate and tests name a catalog file", () => {
  assert.equal(
    readsCatalogFile(
      "crates/nessa-catalog/src/infrastructure/baseline.rs",
      'include_str!("models.json")',
    ),
    false,
  )
  assert.equal(
    readsCatalogFile(
      "crates/nessa-server/src/composition/agent.rs",
      'join("models.json")',
    ),
    true,
  )
  assert.equal(
    readsCatalogFile(
      "crates/nessa-server/src/composition/agent.rs",
      "// models.json\nfn main() {}",
    ),
    false,
  )
  assert.equal(
    readsCatalogFile(
      "crates/nessa-server/examples/bench.rs",
      '"../../catalog/model-prices.json"',
    ),
    true,
  )
  assert.equal(
    readsCatalogFile(
      "scripts/desktop/prepare-runtime.mjs",
      'cpSync("catalog/models.json")',
    ),
    true,
  )
  assert.equal(
    readsCatalogFile("scripts/desktop/prepare-runtime.test.mjs", '"catalog/models.json"'),
    false,
  )
  assert.equal(
    readsCatalogFile(
      "src/desktop/model/composer-options.ts",
      'import catalog from "../../../catalog/models.json"',
    ),
    true,
  )
  assert.equal(
    readsCatalogFile(
      "src/desktop/model/composer-options.test.ts",
      'import catalog from "../../../catalog/models.json"',
    ),
    false,
  )
  assert.equal(
    readsCatalogFile(
      "scripts/fixtures/scripted-agent/frames.mjs",
      '"catalog/models.json"',
    ),
    false,
  )
  assert.equal(
    readsCatalogFile("crates/nessa-sdk/tests/model.rs", '"catalog/models.json"'),
    false,
  )
  assert.equal(
    readsCatalogFile("verification/eval/stories/a.ts", '"catalog/models.json"'),
    false,
  )
  assert.deepEqual(
    catalogFileFailures({
      "crates/nessa-server/src/a.rs": '"runtimes.json"',
      "crates/nessa-server/src/b.rs": "fn b() {}",
    }).map((failure) => failure.split(":")[0]),
    ["crates/nessa-server/src/a.rs"],
  )
})

test("a member change needs a higher revision than the base's", () => {
  const base = {
    ref: "origin/main",
    revision: '{ "revision": 1 }',
    members: { "catalog/runtimes.json": "a" },
  }
  const same = {
    revision: '{ "revision": 1 }',
    members: { "catalog/runtimes.json": "a" },
  }
  assert.deepEqual(catalogRevisionFailures({ base, head: same }), [])
  const changed = {
    revision: '{ "revision": 1 }',
    members: { "catalog/runtimes.json": "b" },
  }
  assert.match(catalogRevisionFailures({ base, head: changed })[0], /must rise above 1/)
  const added = {
    revision: '{ "revision": 1 }',
    members: { "catalog/runtimes.json": "a", "catalog/models.json": "m" },
  }
  assert.match(catalogRevisionFailures({ base, head: added })[0], /catalog\/models\.json/)
  assert.deepEqual(
    catalogRevisionFailures({ base, head: { ...added, revision: '{ "revision": 2 }' } }),
    [],
  )
  assert.equal(
    catalogRevisionFailures({ base, head: { ...changed, revision: '{ "revision": 0 }' } })
      .length,
    1,
  )
  assert.deepEqual(catalogRevisionFailures({ base: null, head: changed }), [])
})

test("members are the catalog's json files other than the revision", () => {
  const files = {
    "catalog/models.json": "m",
    "catalog/revision.json": "r",
    "catalog/README.md": "x",
    "src/a.json": "s",
  }
  assert.deepEqual(
    catalogMembers(Object.keys(files), (path) => files[path]),
    { "catalog/models.json": "m" },
  )
})

test("the revision is compared with the merge base, and a missing base fails in CI", () => {
  const ci = {
    GITHUB_ACTIONS: "true",
    GITHUB_EVENT_NAME: "pull_request",
    GITHUB_BASE_REF: "main",
  }
  const absent = () => undefined
  const missing = catalogRevisionBase(ci, absent)
  assert.deepEqual(missing, { ref: "origin/main", missing: true })
  assert.match(
    catalogRevisionFailures({
      base: missing,
      head: { revision: undefined, members: {} },
    })[0],
    /origin\/main is not fetched/,
  )
  assert.equal(catalogRevisionBase({}, absent), null)
  assert.equal(
    catalogRevisionBase({ GITHUB_ACTIONS: "true", GITHUB_EVENT_NAME: "push" }, absent),
    null,
  )
  const asked = []
  const git = (args) => {
    asked.push(args.join(" "))
    if (args[0] === "rev-parse") return "base\n"
    if (args[0] === "merge-base") return "fork\n"
    if (args[0] === "ls-tree") return "catalog/models.json\ncatalog/revision.json\n"
    if (args[1] === "fork:catalog/revision.json") return '{ "revision": 3 }'
    if (args[1] === "fork:catalog/models.json") return "[]"
    return undefined
  }
  assert.deepEqual(catalogRevisionBase(ci, git), {
    ref: "origin/main",
    revision: '{ "revision": 3 }',
    members: { "catalog/models.json": "[]" },
  })
  assert.ok(asked.includes("ls-tree -r --name-only fork -- catalog/"))
})
