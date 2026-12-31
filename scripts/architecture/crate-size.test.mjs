import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"
import {
  CRATE_SIZE_BUDGETS,
  CRATE_SIZE_LIMIT,
  crateSizeFailures,
  parseCrateSizeBudgets,
} from "./crate-size.mjs"
import { crateRenamesFromLayers } from "./size-budget.mjs"

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..")

const sampleSizes = () =>
  new Map([
    ["nessa-small", 5_000],
    ["nessa-edge", CRATE_SIZE_LIMIT],
    ["nessa-big", 25_000],
    ["nessa-app", 80_000],
  ])

const sampleManifests = () =>
  new Map([
    ["nessa-small", "crates/nessa-small/Cargo.toml"],
    ["nessa-edge", "crates/nessa-edge/Cargo.toml"],
    ["nessa-big", "crates/nessa-big/Cargo.toml"],
    ["nessa-app", "src-tauri/Cargo.toml"],
  ])

const sampleBudgets = () => ({
  "nessa-app": 80_000,
  "nessa-big": 25_000,
})

test("[SIZE-001] crates at or under 20,000 pass without a budget and listed crates pass at their limit", () => {
  assert.deepEqual(
    crateSizeFailures(sampleSizes(), sampleBudgets(), sampleManifests()),
    [],
  )
})

test("[SIZE-001] an unlisted crate one line over 20,000 fails", () => {
  const sizes = sampleSizes()
  sizes.set("nessa-edge", CRATE_SIZE_LIMIT + 1)
  const failures = crateSizeFailures(sizes, sampleBudgets(), sampleManifests())
  assert.equal(failures.length, 1)
  assert.match(failures[0], /crates\/nessa-edge\/Cargo\.toml/)
  assert.match(failures[0], /20,001/)
  assert.match(failures[0], /20,000/)
  assert.match(failures[0], /Split code out/)
})

test("[SIZE-001] a listed crate one line over its budget fails", () => {
  const sizes = sampleSizes()
  sizes.set("nessa-big", 25_001)
  const failures = crateSizeFailures(sizes, sampleBudgets(), sampleManifests())
  assert.equal(failures.length, 1)
  assert.match(failures[0], /crates\/nessa-big\/Cargo\.toml/)
  assert.match(failures[0], /25,001/)
  assert.match(failures[0], /25,000/)
})

test("[SIZE-001] inherited Object.prototype keys do not bypass unlisted crate checks", () => {
  const sizes = new Map([
    ["nessa-big", 25_000],
    ["toString", 21_000],
    ["constructor", 22_000],
  ])
  const failures = crateSizeFailures(sizes, { "nessa-big": 25_000 })
  assert.equal(failures.length, 2)
  assert.match(failures[0], /^toString:.*21,000.*20,000/)
  assert.match(failures[1], /^constructor:.*22,000.*20,000/)
})

test("[SIZE-001] missing or invalid measured sizes fail closed", () => {
  const manifests = new Map([
    ["nessa-big", "crates/nessa-big/Cargo.toml"],
    ["nessa-missing", "crates/nessa-missing/Cargo.toml"],
  ])
  const sizes = new Map([["nessa-big", 25_000]])
  const missing = crateSizeFailures(sizes, { "nessa-big": 25_000 }, manifests)
  assert.equal(missing.length, 1)
  assert.match(
    missing[0],
    /crates\/nessa-missing\/Cargo\.toml: missing measured line count/,
  )

  for (const bad of [
    -1,
    1.5,
    Number.NaN,
    Number.POSITIVE_INFINITY,
    "100",
    Number.MAX_SAFE_INTEGER + 1,
  ]) {
    const broken = new Map([
      ["nessa-big", 25_000],
      ["nessa-bad", bad],
    ])
    const failures = crateSizeFailures(broken, { "nessa-big": 25_000 })
    assert.equal(failures.length, 1)
    assert.match(failures[0], /nessa-bad: measured line count/)
  }
})

test("[SIZE-002] a crate in budgets that is not in the workspace fails", () => {
  const failures = crateSizeFailures(sampleSizes(), {
    ...sampleBudgets(),
    "nessa-gone": 25_000,
  })
  assert.equal(failures.length, 1)
  assert.match(failures[0], /nessa-gone is not a crate of the workspace; take it off/)
})

test("[SIZE-002] invalid limits, empty budgets, and non-object budgets fail closed", () => {
  for (const bad of [
    0,
    -5,
    1.5,
    Number.NaN,
    Number.POSITIVE_INFINITY,
    Number.MAX_SAFE_INTEGER + 1,
    "25000",
    null,
    undefined,
    true,
  ]) {
    const failures = crateSizeFailures(sampleSizes(), {
      "nessa-app": 80_000,
      "nessa-big": bad,
    })
    assert.equal(failures.length, 1)
    assert.match(failures[0], /"nessa-big" must have a positive whole-number line limit/)
  }

  for (const broken of [{}, null, [], "{}", 42, new Map()]) {
    const failures = crateSizeFailures(sampleSizes(), broken)
    assert.equal(failures.length, 1)
    assert.match(failures[0], new RegExp(CRATE_SIZE_BUDGETS))
  }
})

test("[SIZE-002] parseCrateSizeBudgets fails closed on missing, malformed, or invalid JSON without throwing", () => {
  for (const raw of [undefined, null, "", "{not json", "[]", "null", "42", "{}"]) {
    const result = parseCrateSizeBudgets(raw, "custom/budgets.json")
    assert.equal(result.budgets, null)
    assert.ok(result.failures.length > 0)
    assert.match(result.failures[0], /^custom\/budgets\.json:/)
  }

  const badValue = parseCrateSizeBudgets(
    '{"nessa-big": 0, "nessa-app": -1}',
    "custom/budgets.json",
  )
  assert.equal(badValue.budgets, null)
  assert.equal(badValue.failures.length, 2)
  assert.match(badValue.failures[0], /^custom\/budgets\.json: "nessa-big"/)
  assert.match(badValue.failures[1], /^custom\/budgets\.json: "nessa-app"/)

  const ok = parseCrateSizeBudgets('{"nessa-big": 25000}')
  assert.deepEqual(ok, { budgets: { "nessa-big": 25000 }, failures: [] })
})

test("[SIZE-003] null base skips monotonicity while still running SIZE-001 and SIZE-002", () => {
  const sizes = sampleSizes()
  sizes.set("nessa-big", 25_001)
  const failures = crateSizeFailures(
    sizes,
    { ...sampleBudgets(), "nessa-gone": 21_000 },
    sampleManifests(),
    null,
  )
  assert.equal(failures.length, 2)
  assert.match(failures[0], /nessa-gone is not a crate of the workspace/)
  assert.match(failures[1], /25,001/)
})

test("[SIZE-003] missing or corrupt base fails closed naming base.ref", () => {
  const missing = crateSizeFailures(sampleSizes(), sampleBudgets(), sampleManifests(), {
    ref: "origin/refactor",
    missing: true,
  })
  assert.equal(missing.length, 1)
  assert.match(missing[0], /origin\/refactor/)

  for (const badTable of [
    null,
    undefined,
    [],
    "bad",
    { "nessa-big": 0 },
    { "nessa-big": 1.5 },
  ]) {
    const corrupt = crateSizeFailures(sampleSizes(), sampleBudgets(), sampleManifests(), {
      ref: "origin/refactor",
      table: badTable,
    })
    assert.equal(corrupt.length, 1)
    assert.match(corrupt[0], /origin\/refactor/)
  }
})

test("[SIZE-003] unchanged or lowered limits pass; raised limits or new limits over 20,000 fail", () => {
  const base = {
    ref: "origin/refactor",
    table: { "nessa-app": 80_000, "nessa-big": 25_000 },
  }

  assert.deepEqual(
    crateSizeFailures(sampleSizes(), sampleBudgets(), sampleManifests(), base),
    [],
  )

  const loweredSizes = sampleSizes()
  loweredSizes.set("nessa-big", 24_000)
  assert.deepEqual(
    crateSizeFailures(
      loweredSizes,
      { "nessa-app": 80_000, "nessa-big": 24_000 },
      sampleManifests(),
      base,
    ),
    [],
  )

  const raised = crateSizeFailures(
    sampleSizes(),
    { "nessa-app": 80_000, "nessa-big": 25_001 },
    sampleManifests(),
    base,
  )
  assert.equal(raised.length, 1)
  assert.match(
    raised[0],
    /nessa-big limit rose from 25,000 to 25,001 against origin\/refactor/,
  )
  assert.match(raised[0], /limits may only fall/)

  const addedHigh = crateSizeFailures(
    sampleSizes(),
    { ...sampleBudgets(), "nessa-edge": 20_001 },
    sampleManifests(),
    base,
  )
  assert.equal(addedHigh.length, 1)
  assert.match(
    addedHigh[0],
    /nessa-edge was added with limit 20,001 against origin\/refactor/,
  )

  const addedTight = crateSizeFailures(
    sampleSizes(),
    { ...sampleBudgets(), "nessa-small": 10_000 },
    sampleManifests(),
    base,
  )
  assert.deepEqual(addedTight, [])
})

test("[SIZE-003] removing a budget entry is allowed only for deleted crates or grandfathered crates now at or under 20,000", () => {
  const base = {
    ref: "origin/refactor",
    table: {
      "nessa-app": 80_000,
      "nessa-big": 25_000,
      "nessa-capped": 15_000,
      "nessa-deleted": 30_000,
    },
  }

  const graduatedSizes = new Map([
    ["nessa-app", 80_000],
    ["nessa-big", 20_000],
    ["nessa-capped", 15_000],
  ])
  assert.deepEqual(
    crateSizeFailures(
      graduatedSizes,
      { "nessa-app": 80_000, "nessa-capped": 15_000 },
      new Map(),
      base,
    ),
    [],
  )

  const stillOverSizes = new Map([
    ["nessa-app", 80_000],
    ["nessa-big", 22_000],
    ["nessa-capped", 15_000],
  ])
  const stillOver = crateSizeFailures(
    stillOverSizes,
    { "nessa-app": 80_000, "nessa-capped": 15_000 },
    new Map(),
    base,
  )
  assert.equal(stillOver.length, 2)
  assert.match(stillOver[0], /nessa-big.*22,000.*20,000/)
  assert.match(stillOver[1], /nessa-big.*cannot be removed/)

  const loosenCap = crateSizeFailures(
    graduatedSizes,
    { "nessa-app": 80_000 },
    new Map(),
    base,
  )
  assert.equal(loosenCap.length, 1)
  assert.match(
    loosenCap[0],
    /nessa-capped \(limit 15,000 at origin\/refactor\) cannot be removed/,
  )
})

test("[SIZE-003] inherited keys on base.table do not spoof previous limits", () => {
  const sizes = new Map([
    ["nessa-big", 25_000],
    ["toString", 21_000],
  ])
  const failures = crateSizeFailures(
    sizes,
    { "nessa-big": 25_000, toString: 21_000 },
    new Map(),
    { ref: "origin/refactor", table: { "nessa-big": 25_000 } },
  )
  assert.equal(failures.length, 1)
  assert.match(failures[0], /toString was added with limit 21,000/)
})

test("[SIZE-004] failure messages name the manifest including src-tauri/Cargo.toml, counts, and split guidance", () => {
  const sizes = sampleSizes()
  sizes.set("nessa-app", 80_001)
  const withManifest = crateSizeFailures(sizes, sampleBudgets(), sampleManifests())
  assert.equal(withManifest.length, 1)
  assert.match(withManifest[0], /^src-tauri\/Cargo\.toml:/)
  assert.match(withManifest[0], /80,001/)
  assert.match(withManifest[0], /80,000/)
  assert.match(withManifest[0], new RegExp(CRATE_SIZE_BUDGETS))
  assert.match(withManifest[0], /Split code out/)

  const withoutManifest = crateSizeFailures(sizes, sampleBudgets())
  assert.equal(withoutManifest.length, 1)
  assert.match(withoutManifest[0], /^nessa-app:/)
})

test("checked-in crate-size-budgets.json parses cleanly with sorted keys and positive safe integers", () => {
  const raw = readFileSync(join(root, CRATE_SIZE_BUDGETS), "utf8")
  const { budgets, failures } = parseCrateSizeBudgets(raw)
  assert.deepEqual(failures, [])
  assert.notEqual(budgets, null)
  const keys = Object.keys(budgets)
  assert.ok(keys.length > 0)
  const sorted = [...keys].sort()
  assert.deepEqual(keys, sorted)
  for (const name of keys) {
    const limit = budgets[name]
    assert.equal(typeof limit, "number")
    assert.ok(Number.isSafeInteger(limit) && limit > 0)
  }
})

test("[SIZE-003] a renamed crate carries over its previous limit and cannot raise it", () => {
  const sizes = new Map([
    ["nessa-app", 80_000],
    ["nessa-renamed", 25_000],
  ])
  const manifests = new Map([
    ["nessa-app", "src-tauri/Cargo.toml"],
    ["nessa-renamed", "crates/nessa-renamed/Cargo.toml"],
  ])
  const base = {
    ref: "origin/main",
    table: { "nessa-app": 80_000, "nessa-big": 25_000 },
  }
  const renames = new Map([["nessa-renamed", "nessa-big"]])

  assert.deepEqual(
    crateSizeFailures(
      sizes,
      { "nessa-app": 80_000, "nessa-renamed": 25_000 },
      manifests,
      base,
      renames,
    ),
    [],
  )

  const raised = crateSizeFailures(
    sizes,
    { "nessa-app": 80_000, "nessa-renamed": 25_001 },
    manifests,
    base,
    renames,
  )
  assert.equal(raised.length, 1)
  assert.match(raised[0], /nessa-renamed limit rose from 25,000 to 25,001/)

  const droppedSubDefault = crateSizeFailures(
    new Map([
      ["nessa-app", 80_000],
      ["nessa-uncapped", 18_000],
    ]),
    { "nessa-app": 80_000 },
    new Map([
      ["nessa-app", "src-tauri/Cargo.toml"],
      ["nessa-uncapped", "crates/nessa-uncapped/Cargo.toml"],
    ]),
    {
      ref: "origin/main",
      table: { "nessa-app": 80_000, "nessa-capped": 15_000 },
    },
    new Map([["nessa-uncapped", "nessa-capped"]]),
  )
  assert.equal(droppedSubDefault.length, 1)
  assert.match(droppedSubDefault[0], /nessa-uncapped.*cannot be removed/)
})

test("[SIZE-003] crateRenamesFromLayers admits only unique new-from-deleted base renames", () => {
  const inherited = Object.create({ movedFrom: "nessa-deleted" })
  const crates = {
    "nessa-valid": { movedFrom: "nessa-old" },
    "nessa-dup-a": { movedFrom: "nessa-dup" },
    "nessa-dup-b": { movedFrom: "nessa-dup" },
    "nessa-self": { movedFrom: "nessa-self" },
    "nessa-live-old": { movedFrom: "nessa-still-here" },
    "nessa-still-here": {},
    "nessa-already-on-base": { movedFrom: "nessa-deleted-a" },
    "nessa-from-missing": { movedFrom: "nessa-never-existed" },
    "nessa-absent-now": { movedFrom: "nessa-deleted-b" },
    "nessa-inherited": inherited,
  }
  const currentCrates = new Set([
    "nessa-valid",
    "nessa-dup-a",
    "nessa-dup-b",
    "nessa-self",
    "nessa-live-old",
    "nessa-still-here",
    "nessa-already-on-base",
    "nessa-from-missing",
    "nessa-inherited",
  ])
  const baseCrates = new Set([
    "nessa-old",
    "nessa-dup",
    "nessa-self",
    "nessa-still-here",
    "nessa-already-on-base",
    "nessa-deleted-a",
    "nessa-deleted-b",
    "nessa-deleted",
  ])

  const renames = crateRenamesFromLayers(crates, currentCrates, baseCrates)
  assert.deepEqual([...renames.entries()], [["nessa-valid", "nessa-old"]])
})
