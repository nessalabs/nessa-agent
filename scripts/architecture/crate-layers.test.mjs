import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import {
  CRATE_LAYERS,
  crateLayerBase,
  crateLayerFailures,
  namesNoCrate,
  withEmptyAreas,
} from "./crate-layers.mjs"

const layers = [
  "domain",
  "ports",
  "helpers",
  "use cases",
  "I/O tools",
  "adapters",
  "front",
  "composition",
]

const crates = {
  values: { layer: "domain" },
  ports: { layer: "ports", only: ["values"] },
  words: { layer: "helpers" },
  files: { layer: "I/O tools" },
  turns: { layer: "use cases" },
  chats: { layer: "use cases", beside: ["turns"] },
  store: { layer: "adapters" },
  program: { layer: "adapters" },
  "gate-people": { layer: "adapters", area: "people" },
  "words-people": { layer: "domain", area: "people" },
  "words-work": { layer: "domain", area: "work" },
  server: { layer: "composition" },
}

const tableWith = (changes = {}) => ({
  layers,
  crates,
  pieces: ["S", "P"],
  expected: {},
  toRemove: [],
  ...changes,
})

const workspace = (needs = {}, names = Object.keys(crates)) =>
  names.map((name) => ({
    name,
    manifest: `crates/${name}/Cargo.toml`,
    manifest_path: `/repo/crates/${name}/Cargo.toml`,
    dependencies: (Object.hasOwn(needs, name) ? needs[name] : []).map((dep) =>
      typeof dep === "string" ? { name: dep, kind: null } : dep,
    ),
  }))

const only = (failures, ...patterns) => {
  assert.equal(failures.length, 1, failures.join("\n"))
  for (const pattern of patterns) assert.match(failures[0], pattern)
}

test("[BORDER-001] a crate names lower layers, those listed beside it, and crates outside the workspace", () => {
  const needs = {
    ports: ["values"],
    chats: ["turns", "words", "ports", "serde"],
    store: ["chats", "files"],
    "gate-people": ["words-people", "chats"],
    server: ["store", "program", "chats"],
  }
  assert.deepEqual(crateLayerFailures(workspace(needs), tableWith()), [])
})

test("[BORDER-001] a crate that names a higher layer is told to own a port", () => {
  only(
    crateLayerFailures(workspace({ turns: ["store"] }), tableWith()),
    /^crates\/turns\/Cargo\.toml: must not depend on store: use cases never name adapters/,
    /port in its own words/,
  )
  only(
    crateLayerFailures(workspace({ values: ["files"] }), tableWith()),
    /domain never name I\/O tools/,
  )
})

test("[BORDER-001] a neighbour is allowed only in the direction that is listed", () => {
  only(
    crateLayerFailures(workspace({ turns: ["chats"] }), tableWith()),
    /chats is not listed beside turns/,
  )
})

test("[BORDER-001] a crate with a whole list may name nothing else, lower or not", () => {
  const table = tableWith({
    crates: { ...crates, turns: { layer: "use cases", only: [] } },
  })
  only(
    crateLayerFailures(workspace({ turns: ["values"] }), table),
    /turns may name only: none of our crates/,
  )
})

test("[BORDER-002] only composition names an adapter, and tests may", () => {
  only(
    crateLayerFailures(workspace({ program: ["store"] }), tableWith()),
    /only the front and composition name an adapter/,
    /\[dev-dependencies\]/,
  )
  const tested = { program: [{ name: "store", kind: "dev" }] }
  assert.deepEqual(crateLayerFailures(workspace(tested), tableWith()), [])
})

test("[BORDER-002] a build, optional or platform dependency counts like any other", () => {
  for (const dep of [
    { name: "store", kind: "build" },
    { name: "store", kind: null, optional: true },
    { name: "store", kind: null, target: "cfg(windows)" },
  ])
    only(crateLayerFailures(workspace({ turns: [dep] }), tableWith()), /on store/)
})

test("[BORDER-002] an optional dependency that only test features turn on is a test's", () => {
  const optional = { name: "store", kind: null, optional: true }
  const packages = (features) =>
    workspace({ program: [optional] }).map((pkg) =>
      pkg.name === "program" ? { ...pkg, features } : pkg,
    )
  const lent = { "test-support": ["dep:store"] }
  assert.deepEqual(crateLayerFailures(packages(lent), tableWith()), [])
  only(
    crateLayerFailures(packages({ ...lent, fast: ["dep:store"] }), tableWith()),
    /on store/,
  )
})

test("[BORDER-006] a use case names no I/O tool unless its crate is a whole context", () => {
  const needs = workspace({ turns: ["files"] })
  only(crateLayerFailures(needs, tableWith()), /use cases never name I\/O tools/)
  const whole = (extra) =>
    tableWith({
      crates: { ...crates, turns: { layer: "use cases", whole: true, ...extra } },
    })
  assert.deepEqual(crateLayerFailures(needs, whole()), [])
  only(
    crateLayerFailures(workspace({ turns: ["store"] }), whole()),
    /use cases never name adapters/,
  )
  only(crateLayerFailures(workspace(), whole({ only: [] })), /has "only" and more/)
  only(
    crateLayerFailures(
      workspace(),
      tableWith({ crates: { ...crates, store: { layer: "adapters", whole: true } } }),
    ),
    /only a crate in "use cases" can be/,
  )
  const since = (table) => ({ ref: "origin/build/sdk", table })
  assert.deepEqual(crateLayerFailures(needs, whole(), since(whole())), [])
  only(crateLayerFailures(needs, whole(), since(tableWith())), /became "whole"/)
  const { turns: _, ...others } = crates
  only(
    crateLayerFailures(needs, whole(), since(tableWith({ crates: others }))),
    /became "whole"/,
  )
})

test("[BORDER-011] a crate below the I/O tools names no outside crate that does I/O", () => {
  const table = (changes) => tableWith({ outside: ["http", "rt/net"], ...changes })
  const failures = (needs, changes) =>
    crateLayerFailures(workspace(needs), table(changes))
  for (const name of ["values", "ports", "words", "turns"])
    only(
      failures({ [name]: ["http"] }),
      new RegExp(`${name}/Cargo.toml: must not depend on http: .* do no I/O`),
    )
  assert.deepEqual(failures({ files: ["http"], store: ["http"], server: ["http"] }), [])
  assert.deepEqual(failures({ turns: [{ name: "http", kind: "dev" }] }), [])
  const whole = { ...crates, turns: { layer: "use cases", whole: true } }
  assert.deepEqual(failures({ turns: ["http"] }, { crates: whole }), [])
  const listed = { toRemove: [{ from: "turns", to: "http", piece: "S" }] }
  assert.deepEqual(failures({ turns: ["http"] }, listed), [])
  only(failures({}, listed), /turns -> http is gone or allowed now/)
})

test("[BORDER-011] a part of an outside crate counts when its feature is asked for", () => {
  const failures = (features) =>
    crateLayerFailures(
      workspace({ turns: [{ name: "rt", kind: null, features }] }),
      tableWith({ outside: ["rt/net", "rt/fs"] }),
    )
  assert.deepEqual(failures(["sync"]), [])
  only(failures(["sync", "net"]), /must not depend on rt\/net/)
  assert.equal(failures(["full"]).length, 2)
})

test("[BORDER-011] a part counts when a feature of the crate itself turns it on", () => {
  const failures = (features, dep = {}) =>
    crateLayerFailures(
      workspace({ turns: [{ name: "rt", kind: null, ...dep }] }).map((pkg) =>
        pkg.name === "turns" ? { ...pkg, features } : pkg,
      ),
      tableWith({ outside: ["rt/net"] }),
    )
  const refused = /must not depend on rt\/net/
  only(failures({ default: ["online"], online: ["rt/net"] }), refused)
  only(failures({ online: ["rt?/net"] }, { optional: true }), refused)
  only(failures({ online: ["loop/net"] }, { rename: "loop" }), refused)
  assert.deepEqual(failures({ online: ["rt/sync", "net"] }), [])
  assert.deepEqual(failures({ "test-support": ["rt/net"] }), [])
})

test("[BORDER-011] a name given to an outside crate may bring the uses it finds", () => {
  const toRemove = [{ from: "turns", to: "http", piece: "S" }]
  const head = tableWith({ outside: ["http"], toRemove })
  const needs = workspace({ turns: ["http"] })
  const since = (outside) => ({
    ref: "origin/build/sdk",
    table: tableWith({ outside }),
  })
  assert.deepEqual(crateLayerFailures(needs, head, since(undefined)), [])
  assert.deepEqual(crateLayerFailures(needs, head, since(["sockets"])), [])
  only(crateLayerFailures(needs, head, since(["http"])), /which only shrinks/)
  const swapped = {
    ref: "origin/build/sdk",
    table: tableWith({
      outside: ["http", "sockets"],
      toRemove: [{ from: "turns", to: "sockets", piece: "S" }],
    }),
  }
  only(crateLayerFailures(needs, head, swapped), /which only shrinks/)
  const both = tableWith({ outside: ["http", "sockets"], toRemove })
  assert.deepEqual(crateLayerFailures(needs, both, swapped), [])
  only(
    crateLayerFailures(workspace(), tableWith({ outside: ["files"] })),
    /files is ours/,
  )
})

test("[BORDER-003] an area's crate names no other area's, whatever its layer", () => {
  only(
    crateLayerFailures(workspace({ "gate-people": ["words-work"] }), tableWith()),
    /an area's crate names no other area's/,
  )
})

test("[BORDER-004] a crate without a layer fails, also one named like an object's own key", () => {
  for (const name of ["newcomer", "constructor"])
    only(
      crateLayerFailures(workspace({}, [...Object.keys(crates), name]), tableWith()),
      new RegExp(`${name} has no layer`),
    )
})

test("[BORDER-004] the table names only crates that are here or expected", () => {
  const without = Object.keys(crates).filter((name) => name !== "program")
  only(crateLayerFailures(workspace({}, without), tableWith()), /program is no longer/)
  const expecting = tableWith({ expected: { program: "S" } })
  assert.deepEqual(crateLayerFailures(workspace({}, without), expecting), [])
  only(crateLayerFailures(workspace(), expecting), /program has arrived/)
})

test("[BORDER-004] the table cannot allow what the layers refuse", () => {
  const changed = (turns) => tableWith({ crates: { ...crates, turns } })
  only(
    crateLayerFailures(workspace(), changed({ layer: "use cases", beside: ["store"] })),
    /turns lists store, which is in a layer above it/,
  )
  only(
    crateLayerFailures(workspace(), changed({ layer: "use cases", only: ["gone"] })),
    /turns lists gone, which has no layer here/,
  )
  const besideAdapter = { ...crates, program: { layer: "adapters", beside: ["store"] } }
  only(
    crateLayerFailures(workspace(), tableWith({ crates: besideAdapter })),
    /no adapter names another/,
  )
  only(
    crateLayerFailures(
      workspace(
        {},
        Object.keys(crates).filter((name) => name !== "program"),
      ),
      tableWith({ expected: { program: "Z" } }),
    ),
    /not in "pieces"/,
  )
  only(
    crateLayerFailures(workspace(), changed({ layer: "usecases" })),
    /has the layer "usecases"/,
  )
  only(
    crateLayerFailures(
      workspace(),
      changed({ layer: "use cases", only: [], beside: [] }),
    ),
    /has "only" and more/,
  )
  only(
    crateLayerFailures(workspace(), tableWith({ expected: { ghost: "S" } })),
    /ghost is expected but has no layer/,
  )
})

const debt = { from: "turns", to: "store", piece: "S" }

test("[BORDER-005] a listed violation passes until it is removed, then must leave the list", () => {
  const table = tableWith({ toRemove: [debt] })
  assert.deepEqual(crateLayerFailures(workspace({ turns: ["store"] }), table), [])
  only(crateLayerFailures(workspace(), table), /turns -> store is gone or allowed now/)
  only(
    crateLayerFailures(workspace({ turns: ["store", "program"] }), table),
    /must not depend on program/,
  )
})

test("[BORDER-005] an entry names its piece and stands once", () => {
  const needs = workspace({ turns: ["store"] })
  for (const piece of [undefined, "Z"])
    only(
      crateLayerFailures(needs, tableWith({ toRemove: [{ ...debt, piece }] })),
      /must name the piece/,
    )
  only(crateLayerFailures(needs, tableWith({ toRemove: [debt, debt] })), /twice/)
})

test("[BORDER-005] the list grows only for a crate that is new in the change", () => {
  const head = tableWith({ toRemove: [debt] })
  const needs = workspace({ turns: ["store"] })
  const since = (table) => ({ ref: "origin/build/sdk", table })
  only(crateLayerFailures(needs, head, since(tableWith())), /which only shrinks/)
  assert.deepEqual(crateLayerFailures(needs, head, since(head)), [])
  const expected = tableWith({ expected: { turns: "S" } })
  assert.deepEqual(crateLayerFailures(needs, head, since(expected)), [])
  const { turns: _, ...others } = crates
  assert.deepEqual(
    crateLayerFailures(needs, head, since(tableWith({ crates: others }))),
    [],
  )
})

test("[BORDER-005] an entry may move with its code, or take the place of another", () => {
  const base = { ref: "origin/build/sdk", table: tableWith({ toRemove: [debt] }) }
  const needs = workspace({ turns: ["store"], program: ["store"] })
  const listing = (entry) =>
    tableWith({
      toRemove: [debt, { from: "program", to: "store", piece: "P", ...entry }],
    })
  only(crateLayerFailures(needs, listing({}), base), /name that crate in "movedFrom"/)
  only(crateLayerFailures(needs, listing({ movedFrom: "chats" }), base), /only shrinks/)
  assert.deepEqual(crateLayerFailures(needs, listing({ movedFrom: "turns" }), base), [])
  const instead = tableWith({ toRemove: [{ from: "turns", to: "program", piece: "S" }] })
  assert.deepEqual(
    crateLayerFailures(workspace({ turns: ["program"] }), instead, base),
    [],
  )
})

test("[BORDER-005] one entry that goes pays for one that comes", () => {
  const since = (toRemove, extra) => ({
    ref: "origin/build/sdk",
    table: tableWith({ toRemove, ...extra }),
  })
  const entry = (from, to, extra) => ({ from, to, piece: "S", ...extra })
  const failures = (toRemove, base, changes = {}) => {
    const needs = {}
    for (const { from, to } of toRemove) (needs[from] ??= []).push(to)
    return crateLayerFailures(
      workspace(needs, Object.keys(changes.crates ?? crates)),
      tableWith({ toRemove, ...changes }),
      base,
    )
  }
  const added = [entry("words", "store"), entry("chats", "store")]
  assert.equal(failures(added, since([debt])).length, 2)
  assert.deepEqual(failures(added, since([debt, entry("turns", "program")])), [])

  const { turns, ...others } = crates
  const renamed = { crates: { ...others, chats: { layer: "use cases" }, rounds: turns } }
  const took = entry("rounds", "store")
  assert.deepEqual(failures([took], since([debt]), renamed), [])
  only(
    failures([took, entry("words", "store")], since([debt]), renamed),
    /words -> store was added/,
  )

  const moved = entry("words", "store", { movedFrom: "turns" })
  only(
    failures([moved, entry("chats", "files")], since([debt])),
    /chats -> files was added/,
  )
  only(
    failures(
      [debt, moved, entry("chats", "store", { movedFrom: "turns" })],
      since([debt]),
    ),
    /chats -> store was added/,
  )
})

test("[BORDER-005] the gateway may name an area's crate from the change that first fills it", () => {
  const withGateway = {
    ...crates,
    "nessa-gateway": { layer: "adapters" },
    "gate-work": { layer: "adapters", area: "work" },
  }
  const filled = { "gate-people": ["words"], "gate-work": ["words"] }
  const failures = (entries, empty, areas = filled) => {
    const needs = { ...areas }
    for (const { from, to } of entries) (needs[from] ??= []).push(to)
    return crateLayerFailures(
      workspace(needs, Object.keys(withGateway)),
      tableWith({ crates: withGateway, toRemove: entries }),
      { ref: "origin/build/sdk", table: tableWith({ crates: withGateway }), empty },
    )
  }
  const names = (to, extra) => ({ from: "nessa-gateway", to, piece: "P", ...extra })
  const people = names("gate-people")
  assert.deepEqual(failures([people], ["gate-people"]), [])
  assert.deepEqual(
    failures([people, names("gate-work")], ["gate-people", "gate-work"]),
    [],
  )
  only(failures([people], []), /which only shrinks/)
  only(failures([people], ["gate-people"], {}), /which only shrinks/)
  only(failures([people], ["gate-work"]), /which only shrinks/)
  only(failures([names("gate-people", { piece: "S" })], ["gate-people"]), /only shrinks/)
  only(failures([{ ...people, from: "program" }], ["gate-people"]), /which only shrinks/)
  const twice = failures([people, people], ["gate-people"])
  assert.match(twice.join("\n"), /is in "toRemove" twice/)
  assert.match(twice.join("\n"), /gate-people was added/)
  only(
    failures([people, names("store")], ["gate-people"]),
    /nessa-gateway -> store was added/,
  )
})

test("[BORDER-005] a new name for an area's crate buys the gateway no second entry", () => {
  const { "gate-people": people, ...others } = crates
  const withGateway = { ...others, "nessa-gateway": { layer: "adapters" } }
  const renamed = {
    ...withGateway,
    "gate-persons": { ...people, movedFrom: "gate-people" },
  }
  const entry = {
    from: "nessa-gateway",
    to: "gate-persons",
    piece: "P",
    movedFrom: "gate-people",
  }
  only(
    crateLayerFailures(
      workspace(
        { "nessa-gateway": ["gate-persons"], "gate-persons": ["words"] },
        Object.keys(renamed),
      ),
      tableWith({ crates: renamed, toRemove: [entry] }),
      {
        ref: "origin/build/sdk",
        table: tableWith({ crates: { ...withGateway, "gate-people": people } }),
        empty: ["gate-people"],
      },
    ),
    /nessa-gateway -> gate-persons was added/,
  )
})

test("[BORDER-005] an area's crate is empty while its manifest depends on nothing", () => {
  const table = tableWith({ crates })
  const base = (manifest) => {
    const show = ([command, path]) => {
      if (command === "rev-parse") return "abc"
      return path === `fork:${CRATE_LAYERS}` ? JSON.stringify(table) : manifest
    }
    return withEmptyAreas(
      crateLayerBase({}, show, () => "fork"),
      show,
    )
  }
  for (const manifest of [
    "[dependencies]\n",
    "[package]\nname = 'a'\n\n[dependencies]\n# { path = '../b' }\n\n[lints]\nworkspace = true\n",
  ])
    assert.deepEqual(base(manifest).empty, ["gate-people"], manifest)
  for (const manifest of [
    undefined,
    '[dependencies]\nwords = { path = "../words" }\n',
    '[dependencies]\nwords.path = "../words"\n',
    "[dependencies]\nwords.workspace = true\n",
    '[dependencies]\nserde = "1"\n',
    "[dependencies.words]\npath = '../words'\n",
    "[dependencies]\n[target.'cfg(unix)'.dependencies]\nlibc = '1'\n",
    "[dependencies]\n\n[dev-dependencies]\nwords.workspace = true\n",
  ])
    assert.deepEqual(base(manifest).empty, [], manifest)
  assert.equal(withEmptyAreas(null), null)
  const missing = { ref: "fork", missing: true }
  assert.deepEqual(withEmptyAreas(missing), missing)
})

test("[BORDER-006] a whole crate keeps its mark under a new name, once", () => {
  const { program: _, ...others } = crates
  const whole = { layer: "use cases", whole: true }
  const since = {
    ref: "origin/build/sdk",
    table: tableWith({ crates: { ...others, program: whole } }),
  }
  const failures = (changes) => {
    const table = tableWith({ crates: { ...others, ...changes } })
    return crateLayerFailures(workspace({}, Object.keys(table.crates)), table, since)
  }
  const renamed = { ...whole, movedFrom: "program" }
  assert.deepEqual(failures({ apps: renamed }), [])
  assert.deepEqual(failures({ apps: renamed, program: { layer: "use cases" } }), [])
  only(failures({ apps: whole }), /apps became "whole".*"movedFrom"/)
  only(failures({ apps: renamed, tools: renamed }), /tools became "whole"/)
  only(failures({ apps: renamed, program: whole }), /apps became "whole"/)
  only(failures({ apps: { ...whole, movedFrom: "store" } }), /apps became "whole"/)
})

test("[BORDER-004] a crate of this repository that the workspace leaves out is refused", () => {
  const namesake = { name: "words", kind: null, path: "/repo/inner/words" }
  only(
    crateLayerFailures(workspace({ turns: [namesake] }), tableWith()),
    /words is a folder here but no crate of the workspace/,
  )
  const hidden = { name: "hidden", kind: null, path: "/repo/crates/hidden" }
  only(
    crateLayerFailures(workspace({ turns: [hidden] }), tableWith()),
    /^crates\/turns\/Cargo\.toml: hidden is a folder here but no crate of the workspace/,
  )
  const copied = { name: "words", kind: null, path: "/repo/vendor/words" }
  const vendored = new Set(["/repo/vendor/words"])
  const all = workspace({ turns: [copied] })
  assert.deepEqual(crateLayerFailures(all, tableWith(), null, vendored), [])
  only(crateLayerFailures(all, tableWith()), /words is a folder here/)
  const here = { name: "words", kind: null, path: "/repo/crates/words" }
  assert.deepEqual(crateLayerFailures(workspace({ turns: [here] }), tableWith()), [])
})

test("[BORDER-004] a copied crate that names any other crate is not left out", () => {
  assert.equal(namesNoCrate('[package]\nname = "a"\n[features]\nstd = []\n'), true)
  for (const table of [
    "[dependencies]",
    "[dev-dependencies]",
    "[build-dependencies.cc]",
    "[target.'cfg(unix)'.dependencies]",
    "  [dependencies.serde]",
  ])
    assert.equal(namesNoCrate(`[package]\nname = "a"\n${table}\n`), false, table)
})

test("[BORDER-004] a crate that names one without a layer gets that one's refusal only", () => {
  const packages = workspace({ turns: ["newcomer"] }, [
    ...Object.keys(crates),
    "newcomer",
  ])
  only(crateLayerFailures(packages, tableWith()), /newcomer has no layer/)
})

test("[BORDER-005] the list is compared with the request's base, or with the branch's own", () => {
  const atBase = tableWith({ toRemove: [debt] })
  const git =
    (...refs) =>
    ([command, ...rest]) => {
      const ref = rest.at(-1).replace("^{commit}", "").split(":")[0]
      if (!refs.includes(ref)) return undefined
      return command === "rev-parse" ? "abc" : JSON.stringify(atBase)
    }
  const never = () => assert.fail("CI asks for no local base")
  const onRequest = {
    GITHUB_ACTIONS: "true",
    GITHUB_EVENT_NAME: "pull_request",
    GITHUB_BASE_REF: "wave",
  }
  assert.deepEqual(crateLayerBase(onRequest, git("origin/wave"), never), {
    ref: "origin/wave",
    table: atBase,
  })
  const unfetched = crateLayerBase(onRequest, git(), never)
  only(crateLayerFailures(workspace(), tableWith(), unfetched), /is not fetched/)
  assert.deepEqual(
    crateLayerBase({}, git("fork"), () => "fork"),
    { ref: "fork", table: atBase },
  )
  assert.equal(
    crateLayerBase({}, git(), () => null),
    null,
  )
  const before = ([command]) => (command === "rev-parse" ? "abc" : undefined)
  const onQueue = { GITHUB_ACTIONS: "true", GITHUB_EVENT_NAME: "merge_group" }
  assert.equal(crateLayerBase(onQueue, before, never), null)
  const onPush = { GITHUB_ACTIONS: "true", GITHUB_EVENT_NAME: "push" }
  assert.equal(crateLayerBase(onPush, git(), never), null)
})

test("[BORDER-001] in our own table the knots of the SDK build are refused once they are cut", () => {
  const table = JSON.parse(readFileSync(new URL("crate-layers.json", import.meta.url)))
  const names = Object.keys(table.crates)
  for (const [from, to] of [
    ["nessa-conversation", "nessa-acp"],
    ["nessa-conversation", "nessa-device-pairing"],
    ["nessa-conversation", "nessa-sdk"],
    ["nessa-conversation", "nessa-data"],
    ["nessa-agent-engine", "nessa-local-storage"],
    ["nessa-gateway", "nessa-conversation-stores"],
    ["nessa-gateway-people", "nessa-contract-work"],
    ["nessa-gateway-people", "nessa-gateway-work"],
    ["nessa-attachments", "nessa-protocol"],
    ["nessa-terminal-helper", "nessa-gateway"],
    ["nessa-sdk", "nessa-data"],
  ])
    only(
      crateLayerFailures(workspace({ [from]: [to] }, names), {
        ...table,
        expected: {},
        toRemove: [],
      }),
      new RegExp(`${from}/Cargo.toml: must not depend on ${to}:`),
    )
})
