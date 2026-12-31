import assert from "node:assert/strict"
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"
import {
  areaFilePath,
  loadProductAreaNames,
  loadProductProtocol,
  loadSurfaceCatalog,
} from "./load-product.mjs"

function writeJson(root, relativePath, value) {
  const full = join(root, relativePath)
  mkdirSync(join(full, ".."), { recursive: true })
  writeFileSync(full, `${JSON.stringify(value, null, 2)}\n`)
}

function makeFixture(mutate) {
  const root = mkdtempSync(join(tmpdir(), "nessa-load-product-"))
  try {
    writeJson(root, "protocol/product/meta.json", {
      schema: { $schema: "https://json-schema.org/draft/2020-12/schema", $id: "test" },
      manifest: {
        version: 1,
        path: "/connection",
        handshakeMethod: "a.hello",
        sharedErrors: {},
      },
      names: { areas: { alpha: {}, beta: {} }, verbs: {}, callers: {} },
      methodFacts: {
        timeLimits: { ordinarySeconds: 25, travelSeconds: 5 },
        sharedErrorDetails: {},
      },
    })
    for (const area of ["shared", "alpha", "beta"]) {
      writeJson(root, areaFilePath(area, "schema.json"), {
        $defs: { [`${area}Shape`]: { type: "object" } },
      })
      writeJson(root, areaFilePath(area, "manifest.json"), {
        methods:
          area === "shared"
            ? {}
            : { [`${area}.ping`]: { params: null, result: `${area}Shape` } },
        events: area === "shared" ? { "shared.ev": "sharedShape" } : {},
      })
      writeJson(root, areaFilePath(area, "names.json"), {
        nouns: area === "shared" ? {} : { [area]: { area } },
        methods: area === "shared" ? {} : { [`${area}.ping`]: { area } },
        events: area === "shared" ? {} : {},
      })
      writeJson(root, areaFilePath(area, "method-facts.json"), {
        methods: area === "shared" ? {} : { [`${area}.ping`]: { reads: true } },
        errorDetails: {},
        errorGroups: {},
      })
      writeJson(
        root,
        areaFilePath(area, "surface-hints.json"),
        area === "shared"
          ? {}
          : {
              [`${area}.ping`]: { readOnly: true, destructive: false },
            },
      )
    }
    if (mutate) mutate(root)
    return {
      root,
      cleanup: () => rmSync(root, { recursive: true, force: true }),
    }
  } catch (error) {
    rmSync(root, { recursive: true, force: true })
    throw error
  }
}

test("loads sharded repository protocol", () => {
  const areas = loadProductAreaNames()
  assert.deepEqual(areas, [
    "people",
    "machines",
    "sessions",
    "work",
    "cloud",
    "desk",
    "services",
    "databases",
    "apis",
  ])
  const loaded = loadProductProtocol()
  assert.equal(loaded.manifest.handshakeMethod, "connection.authenticate")
  assert.ok(Object.keys(loaded.schema.$defs).length > 1000)
  assert.ok(Object.keys(loaded.manifest.methods).length > 500)
  assert.ok(Object.keys(loaded.names.nouns).length > 50)
  assert.ok(Object.keys(loaded.factTable.methods).length > 500)
  assert.ok(Object.keys(loaded.surfaceHints).length > 400)
})

test("merges synthetic areas cleanly", () => {
  const fixture = makeFixture()
  try {
    const loaded = loadProductProtocol(fixture.root)
    assert.deepEqual(Object.keys(loaded.schema.$defs), [
      "sharedShape",
      "alphaShape",
      "betaShape",
    ])
    assert.deepEqual(Object.keys(loaded.manifest.methods), ["alpha.ping", "beta.ping"])
    assert.deepEqual(Object.keys(loaded.manifest.events), ["shared.ev"])
    assert.deepEqual(Object.keys(loaded.surfaceHints), ["alpha.ping", "beta.ping"])
  } finally {
    fixture.cleanup()
  }
})

for (const [label, file, patch] of [
  ["schema.$defs", "schema.json", { $defs: { alphaShape: { type: "string" } } }],
  [
    "manifest.methods",
    "manifest.json",
    { methods: { "alpha.ping": { params: null, result: "betaShape" } }, events: {} },
  ],
  [
    "manifest.events",
    "manifest.json",
    { methods: {}, events: { "shared.ev": "betaShape" } },
  ],
  [
    "names.nouns",
    "names.json",
    { nouns: { alpha: { area: "beta" } }, methods: {}, events: {} },
  ],
  [
    "names.methods",
    "names.json",
    { nouns: {}, methods: { "alpha.ping": { area: "beta" } }, events: {} },
  ],
  [
    "method-facts.methods",
    "method-facts.json",
    { methods: { "alpha.ping": { reads: true } }, errorDetails: {}, errorGroups: {} },
  ],
  [
    "surface-hints",
    "surface-hints.json",
    { "alpha.ping": { readOnly: true, destructive: false } },
  ],
]) {
  test(`rejects duplicate ${label} key across areas`, () => {
    const fixture = makeFixture((root) => {
      writeJson(root, areaFilePath("beta", file), patch)
    })
    try {
      assert.throws(() => loadProductProtocol(fixture.root), /Duplicate/)
    } finally {
      fixture.cleanup()
    }
  })
}

test("rejects unknown top-level key in area file", () => {
  const fixture = makeFixture((root) => {
    writeJson(root, areaFilePath("beta", "schema.json"), { $defs: {}, extra: true })
  })
  try {
    assert.throws(() => loadProductProtocol(fixture.root), /Unknown key extra/)
  } finally {
    fixture.cleanup()
  }
})

test("loads per-area surface catalogs", () => {
  const fixture = makeFixture((root) => {
    writeJson(root, areaFilePath("alpha", "surface-catalog.generated.json"), {
      excluded: [{ method: "alpha.secret", reason: "internal" }],
      methods: [
        {
          name: "alpha.ping",
          params: null,
          grant: null,
          readOnly: true,
          destructive: false,
        },
      ],
    })
    writeJson(root, areaFilePath("beta", "surface-catalog.generated.json"), {
      excluded: [],
      methods: [
        {
          name: "beta.ping",
          params: null,
          grant: null,
          readOnly: true,
          destructive: false,
        },
      ],
    })
  })
  try {
    const catalog = loadSurfaceCatalog(fixture.root)
    assert.equal(catalog.excluded.length, 1)
    assert.deepEqual(
      catalog.methods.map((m) => m.name),
      ["alpha.ping", "beta.ping"],
    )
  } finally {
    fixture.cleanup()
  }
})
