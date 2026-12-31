import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"
import {
  FILE_SIZE_BUDGETS,
  FILE_SIZE_LIMIT,
  countLines,
  fileSizeFailures,
  isCheckedRustFile,
  parseFileSizeBudgets,
  rustFileSizes,
} from "./file-size.mjs"

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..")

const sampleSizes = () =>
  new Map([
    ["crates/nessa-small/src/lib.rs", 250],
    ["crates/nessa-edge/src/lib.rs", FILE_SIZE_LIMIT],
    ["crates/nessa-big/src/supervise.rs", 3_022],
    ["crates/nessa-big/src/hub.rs", 2_127],
  ])

const sampleBudgets = () => ({
  "crates/nessa-big/src/hub.rs": 2_127,
  "crates/nessa-big/src/supervise.rs": 3_022,
})

test("isCheckedRustFile includes non-test Rust files under crates/ and excludes tests, proofs, benches, and examples", () => {
  assert.equal(isCheckedRustFile("crates/nessa-gateway-desk/src/terminal/hub.rs"), true)
  assert.equal(isCheckedRustFile("crates\\nessa-gateway-desk\\src\\lib.rs"), true)
  assert.equal(isCheckedRustFile("crates/nessa-cloud-contract/generated/types.rs"), true)

  assert.equal(isCheckedRustFile("crates/nessa-contract-work/src/methods.rs"), false)
  assert.equal(isCheckedRustFile("crates\\nessa-contract-work\\src\\shapes.rs"), false)
  assert.equal(isCheckedRustFile("crates/nessa-product-values/src/shapes.rs"), false)
  assert.equal(isCheckedRustFile("crates/nessa-contract-work/src/by_hand.rs"), true)

  assert.equal(isCheckedRustFile("src-tauri/src/lib.rs"), false)
  assert.equal(isCheckedRustFile("scripts/architecture/file-size.mjs"), false)
  assert.equal(isCheckedRustFile("crates/nessa-foo/Cargo.toml"), false)
  assert.equal(isCheckedRustFile("crates/nessa-foo/tests/integration.rs"), false)
  assert.equal(isCheckedRustFile("crates/nessa-foo/src/tests/helpers.rs"), false)
  assert.equal(isCheckedRustFile("crates/nessa-foo/src/tests.rs"), false)
  assert.equal(isCheckedRustFile("crates/nessa-foo/src/parser_tests.rs"), false)
  assert.equal(isCheckedRustFile("crates/nessa-foo/src/state_proofs.rs"), false)
  assert.equal(isCheckedRustFile("crates/nessa-foo/benches/perf.rs"), false)
  assert.equal(isCheckedRustFile("crates/nessa-foo/examples/demo.rs"), false)
})

test("countLines and rustFileSizes count lines accurately and filter excluded files", () => {
  assert.equal(countLines(""), 0)
  assert.equal(countLines("fn main() {}\n"), 1)
  assert.equal(countLines("fn main() {}"), 1)
  assert.equal(countLines("a\nb\nc\n"), 3)
  assert.equal(countLines("a\nb\nc"), 3)

  const sources = new Map([
    ["crates/nessa-a/src/lib.rs", "a\nb\n"],
    ["crates/nessa-a/src/foo_tests.rs", "a\nb\nc\nd\n"],
    ["crates/nessa-a/tests/bar.rs", "a\nb\n"],
    ["crates/nessa-a/benches/bench.rs", "a\n"],
    ["crates/nessa-a/examples/ex.rs", "a\n"],
    ["crates/nessa-a/src/spec_proofs.rs", "a\n"],
    ["src-tauri/src/main.rs", "a\n"],
  ])
  const sizes = rustFileSizes(sources)
  assert.deepEqual([...sizes.entries()], [["crates/nessa-a/src/lib.rs", 2]])
})

test("[FSIZE-001] files at or under 800 pass without a budget and budgeted files pass at or below their limit", () => {
  assert.deepEqual(fileSizeFailures(sampleSizes(), sampleBudgets()), [])

  const shrunk = sampleSizes()
  shrunk.set("crates/nessa-big/src/supervise.rs", 1_500)
  shrunk.set("crates/nessa-big/src/hub.rs", 500)
  assert.deepEqual(fileSizeFailures(shrunk, sampleBudgets()), [])
})

test("[FSIZE-001] an unlisted file one line over 800 fails", () => {
  const sizes = sampleSizes()
  sizes.set("crates/nessa-edge/src/lib.rs", FILE_SIZE_LIMIT + 1)
  const failures = fileSizeFailures(sizes, sampleBudgets())
  assert.equal(failures.length, 1)
  assert.match(failures[0], /^crates\/nessa-edge\/src\/lib\.rs:/)
  assert.match(failures[0], /801/)
  assert.match(failures[0], /800/)
  assert.match(failures[0], /Split code out/)
})

test("[FSIZE-001] a budgeted file one line over its budget fails", () => {
  const sizes = sampleSizes()
  sizes.set("crates/nessa-big/src/supervise.rs", 3_023)
  const failures = fileSizeFailures(sizes, sampleBudgets())
  assert.equal(failures.length, 1)
  assert.match(failures[0], /^crates\/nessa-big\/src\/supervise\.rs:/)
  assert.match(failures[0], /3,023/)
  assert.match(failures[0], /3,022/)
  assert.match(failures[0], new RegExp(FILE_SIZE_BUDGETS))
})

test("[FSIZE-001] inherited Object.prototype keys do not bypass unlisted file checks", () => {
  const sizes = new Map([
    ["crates/nessa-big/src/hub.rs", 2_127],
    ["toString", 900],
    ["constructor", 950],
  ])
  const failures = fileSizeFailures(sizes, { "crates/nessa-big/src/hub.rs": 2_127 })
  assert.equal(failures.length, 2)
  assert.match(failures[0], /^toString:.*900.*800/)
  assert.match(failures[1], /^constructor:.*950.*800/)
})

test("[FSIZE-001] invalid measured sizes or empty measured set fail closed", () => {
  assert.equal(fileSizeFailures(new Map(), sampleBudgets()).length, 1)

  for (const bad of [
    -1,
    1.5,
    Number.NaN,
    Number.POSITIVE_INFINITY,
    "100",
    Number.MAX_SAFE_INTEGER + 1,
  ]) {
    const broken = new Map([
      ["crates/nessa-big/src/hub.rs", 2_127],
      ["crates/nessa-bad/src/lib.rs", bad],
    ])
    const failures = fileSizeFailures(broken, { "crates/nessa-big/src/hub.rs": 2_127 })
    assert.equal(failures.length, 1)
    assert.match(failures[0], /^crates\/nessa-bad\/src\/lib\.rs: measured line count/)
  }
})

test("[FSIZE-002] a file in budgets that is not a checked Rust file fails", () => {
  const failures = fileSizeFailures(sampleSizes(), {
    ...sampleBudgets(),
    "crates/nessa-gone/src/lib.rs": 1_200,
  })
  assert.equal(failures.length, 1)
  assert.match(
    failures[0],
    /crates\/nessa-gone\/src\/lib\.rs is not a checked Rust file under crates\/; take it off/,
  )
})

test("[FSIZE-002] invalid limits and non-object budgets fail closed; empty budgets still enforce 800-line cap", () => {
  for (const bad of [
    0,
    -5,
    1.5,
    Number.NaN,
    Number.POSITIVE_INFINITY,
    Number.MAX_SAFE_INTEGER + 1,
    "2127",
    null,
    undefined,
    true,
  ]) {
    const failures = fileSizeFailures(sampleSizes(), {
      "crates/nessa-big/src/supervise.rs": 3_022,
      "crates/nessa-big/src/hub.rs": bad,
    })
    assert.equal(failures.length, 1)
    assert.match(
      failures[0],
      /"crates\/nessa-big\/src\/hub\.rs" must have a positive whole-number line limit/,
    )
  }

  for (const broken of [null, [], "{}", 42, new Map()]) {
    const failures = fileSizeFailures(sampleSizes(), broken)
    assert.equal(failures.length, 1)
    assert.match(failures[0], new RegExp(FILE_SIZE_BUDGETS))
  }

  const smallSizes = new Map([["crates/nessa-small/src/lib.rs", 250]])
  assert.deepEqual(fileSizeFailures(smallSizes, {}), [])

  const overSizes = new Map([["crates/nessa-small/src/lib.rs", 801]])
  assert.equal(fileSizeFailures(overSizes, {}).length, 1)
})

test("[FSIZE-002] parseFileSizeBudgets fails closed on missing, malformed, or invalid JSON without throwing", () => {
  for (const raw of [undefined, null, "", "{not json", "[]", "null", "42"]) {
    const result = parseFileSizeBudgets(raw, "custom/file-budgets.json")
    assert.equal(result.budgets, null)
    assert.ok(result.failures.length > 0)
    assert.match(result.failures[0], /^custom\/file-budgets\.json:/)
  }

  const badValue = parseFileSizeBudgets(
    '{"crates/a/src/lib.rs": 0, "crates/b/src/lib.rs": -1}',
    "custom/file-budgets.json",
  )
  assert.equal(badValue.budgets, null)
  assert.equal(badValue.failures.length, 2)
  assert.match(
    badValue.failures[0],
    /^custom\/file-budgets\.json: "crates\/a\/src\/lib\.rs"/,
  )
  assert.match(
    badValue.failures[1],
    /^custom\/file-budgets\.json: "crates\/b\/src\/lib\.rs"/,
  )

  assert.deepEqual(parseFileSizeBudgets("{}"), { budgets: {}, failures: [] })
  assert.deepEqual(parseFileSizeBudgets('{"crates/a/src/lib.rs": 900}'), {
    budgets: { "crates/a/src/lib.rs": 900 },
    failures: [],
  })
})

test("[FSIZE-003] missing or corrupt base fails closed naming base.ref", () => {
  const missing = fileSizeFailures(sampleSizes(), sampleBudgets(), {
    ref: "origin/main",
    missing: true,
  })
  assert.equal(missing.length, 1)
  assert.match(missing[0], /origin\/main/)

  for (const badTable of [
    null,
    undefined,
    [],
    "bad",
    { "crates/nessa-big/src/hub.rs": 0 },
    { "crates/nessa-big/src/hub.rs": 1.5 },
  ]) {
    const corrupt = fileSizeFailures(sampleSizes(), sampleBudgets(), {
      ref: "origin/main",
      table: badTable,
    })
    assert.equal(corrupt.length, 1)
    assert.match(corrupt[0], /origin\/main/)
  }
})

test("[FSIZE-003] unchanged or lowered limits pass; raised limits or new limits over 800 fail", () => {
  const base = {
    ref: "origin/main",
    table: {
      "crates/nessa-big/src/hub.rs": 2_127,
      "crates/nessa-big/src/supervise.rs": 3_022,
    },
  }

  assert.deepEqual(fileSizeFailures(sampleSizes(), sampleBudgets(), base), [])

  const loweredSizes = sampleSizes()
  loweredSizes.set("crates/nessa-big/src/hub.rs", 2_000)
  assert.deepEqual(
    fileSizeFailures(
      loweredSizes,
      {
        "crates/nessa-big/src/hub.rs": 2_000,
        "crates/nessa-big/src/supervise.rs": 3_022,
      },
      base,
    ),
    [],
  )

  const raised = fileSizeFailures(
    sampleSizes(),
    {
      "crates/nessa-big/src/hub.rs": 2_128,
      "crates/nessa-big/src/supervise.rs": 3_022,
    },
    base,
  )
  assert.equal(raised.length, 1)
  assert.match(
    raised[0],
    /crates\/nessa-big\/src\/hub\.rs limit rose from 2,127 to 2,128 against origin\/main/,
  )
  assert.match(raised[0], /limits may only fall/)

  const addedHigh = fileSizeFailures(
    sampleSizes(),
    { ...sampleBudgets(), "crates/nessa-edge/src/lib.rs": 801 },
    base,
  )
  assert.equal(addedHigh.length, 1)
  assert.match(
    addedHigh[0],
    /crates\/nessa-edge\/src\/lib\.rs was added with limit 801 against origin\/main/,
  )

  const addedTight = fileSizeFailures(
    sampleSizes(),
    { ...sampleBudgets(), "crates/nessa-small/src/lib.rs": 500 },
    base,
  )
  assert.deepEqual(addedTight, [])
})

test("[FSIZE-003] removing a budget entry is allowed only for deleted files or grandfathered files now at or under 800", () => {
  const base = {
    ref: "origin/main",
    table: {
      "crates/nessa-big/src/supervise.rs": 3_022,
      "crates/nessa-big/src/hub.rs": 2_127,
      "crates/nessa-capped/src/lib.rs": 600,
      "crates/nessa-deleted/src/lib.rs": 1_500,
    },
  }

  const graduatedSizes = new Map([
    ["crates/nessa-big/src/supervise.rs", 3_022],
    ["crates/nessa-big/src/hub.rs", 800],
    ["crates/nessa-capped/src/lib.rs", 600],
  ])
  assert.deepEqual(
    fileSizeFailures(
      graduatedSizes,
      {
        "crates/nessa-big/src/supervise.rs": 3_022,
        "crates/nessa-capped/src/lib.rs": 600,
      },
      base,
    ),
    [],
  )

  const stillOverSizes = new Map([
    ["crates/nessa-big/src/supervise.rs", 3_022],
    ["crates/nessa-big/src/hub.rs", 900],
    ["crates/nessa-capped/src/lib.rs", 600],
  ])
  const stillOver = fileSizeFailures(
    stillOverSizes,
    {
      "crates/nessa-big/src/supervise.rs": 3_022,
      "crates/nessa-capped/src/lib.rs": 600,
    },
    base,
  )
  assert.equal(stillOver.length, 2)
  assert.match(stillOver[0], /crates\/nessa-big\/src\/hub\.rs.*900.*800/)
  assert.match(stillOver[1], /crates\/nessa-big\/src\/hub\.rs.*cannot be removed/)

  const loosenCap = fileSizeFailures(
    graduatedSizes,
    { "crates/nessa-big/src/supervise.rs": 3_022 },
    base,
  )
  assert.equal(loosenCap.length, 1)
  assert.match(
    loosenCap[0],
    /crates\/nessa-capped\/src\/lib\.rs \(limit 600 at origin\/main\) cannot be removed/,
  )
})

test("[FSIZE-003] inherited keys on base.table do not spoof previous limits", () => {
  const sizes = new Map([
    ["crates/nessa-big/src/hub.rs", 2_127],
    ["toString", 900],
  ])
  const failures = fileSizeFailures(
    sizes,
    { "crates/nessa-big/src/hub.rs": 2_127, toString: 900 },
    { ref: "origin/main", table: { "crates/nessa-big/src/hub.rs": 2_127 } },
  )
  assert.equal(failures.length, 1)
  assert.match(failures[0], /toString was added with limit 900/)
})

test("checked-in file-size-budgets.json parses cleanly with sorted keys and positive safe integers over 800", () => {
  const raw = readFileSync(join(root, FILE_SIZE_BUDGETS), "utf8")
  const { budgets, failures } = parseFileSizeBudgets(raw)
  assert.deepEqual(failures, [])
  assert.notEqual(budgets, null)
  const keys = Object.keys(budgets)
  assert.ok(keys.length > 0)
  const sorted = [...keys].sort()
  assert.deepEqual(keys, sorted)
  for (const path of keys) {
    assert.equal(isCheckedRustFile(path), true)
    const limit = Object.hasOwn(budgets, path) ? budgets[path] : undefined
    assert.equal(typeof limit, "number")
    assert.ok(Number.isSafeInteger(limit) && limit > FILE_SIZE_LIMIT)
  }
})

test("[FSIZE-003] files in a renamed crate carry over their previous limit and cannot raise it", () => {
  const sizes = new Map([["crates/nessa-renamed/src/hub.rs", 2_100]])
  const base = {
    ref: "origin/main",
    table: { "crates/nessa-big/src/hub.rs": 2_127 },
  }
  const crateRenames = new Map([["nessa-renamed", "nessa-big"]])

  assert.deepEqual(
    fileSizeFailures(
      sizes,
      { "crates/nessa-renamed/src/hub.rs": 2_127 },
      base,
      crateRenames,
    ),
    [],
  )

  const raised = fileSizeFailures(
    sizes,
    { "crates/nessa-renamed/src/hub.rs": 2_128 },
    base,
    crateRenames,
  )
  assert.equal(raised.length, 1)
  assert.match(
    raised[0],
    /crates\/nessa-renamed\/src\/hub\.rs limit rose from 2,127 to 2,128/,
  )

  const droppedSubDefault = fileSizeFailures(
    new Map([["crates/nessa-uncapped/src/lib.rs", 750]]),
    {},
    {
      ref: "origin/main",
      table: { "crates/nessa-capped/src/lib.rs": 600 },
    },
    new Map([["nessa-uncapped", "nessa-capped"]]),
  )
  assert.equal(droppedSubDefault.length, 1)
  assert.match(
    droppedSubDefault[0],
    /crates\/nessa-uncapped\/src\/lib\.rs.*cannot be removed/,
  )
})
