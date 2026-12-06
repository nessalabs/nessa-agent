import assert from "node:assert/strict"
import { mkdtempSync, mkdirSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"

import { answerListViolations } from "./answer-lists.mjs"

const root = mkdtempSync(join(tmpdir(), "answer-lists-"))
mkdirSync(join(root, "crates"), { recursive: true })
writeFileSync(
  join(root, "crates/caps.rs"),
  "pub const MAX_ROWS: usize = 64;\npub const MAX_WIDE: usize = 1_000;\npub const MAX_SUM: usize = MAX_ROWS * 2;\npub enum Kind {\n    #[default]\n    A,\n    B,\n    C,\n}\npub struct Row;\n",
)

const manifest = { methods: { "thing.list": { result: "ThingListResult" } } }
const answer = (rows, siblings = {}) => ({
  $defs: {
    ThingListResult: { type: "object", properties: { rows, ...siblings } },
    Row: { type: "object" },
  },
})
const rows = (extra = {}) => ({
  type: "array",
  maxItems: 64,
  items: { $ref: "#/$defs/Row" },
  ...extra,
})

test("a list with no continuation and no stated cap is refused", () => {
  const [violation] = answerListViolations(root, answer(rows()), manifest, {})
  assert.match(violation, /ThingListResult\.rows .* no way to say there is more/)
})

test("a continuation beside the list decides it", () => {
  for (const sibling of [
    "next",
    "cursor",
    "more",
    "moreEntries",
    "complete",
    "truncated",
  ])
    assert.deepEqual(
      answerListViolations(
        root,
        answer(rows(), { [sibling]: { type: "boolean" } }),
        manifest,
        {},
      ),
      [],
      sibling,
    )
})

test("a stated cap must exist and fit within maxItems", () => {
  const ok = (whole) =>
    answerListViolations(root, answer(rows({ "x-whole": whole })), manifest, {})
  assert.deepEqual(ok("crates/caps.rs#MAX_ROWS"), [])
  assert.match(
    ok("crates/caps.rs#MAX_WIDE")[0],
    /allows 1000, more than the answer's maxItems 64/,
  )
  assert.match(ok("crates/caps.rs#MAX_GONE")[0], /does not define as/)
  assert.match(ok("crates/missing.rs#MAX_ROWS")[0], /does not exist/)
  assert.match(ok("MAX_ROWS")[0], /must be/)
  assert.match(
    ok("crates/caps.rs#MAX_ROWS+1")[0],
    /allows 65, more than the answer's maxItems 64/,
  )
  assert.deepEqual(
    answerListViolations(
      root,
      answer(rows({ "x-whole": "crates/caps.rs#MAX_ROWS+1", maxItems: 65 })),
      manifest,
      {},
    ),
    [],
  )
  assert.match(ok("crates/caps.rs#MAX_ROWS+x")[0], /must be/)
})

test("a fixed-size value is not a list", () => {
  const key = { type: "array", minItems: 32, maxItems: 32, items: { type: "integer" } }
  assert.deepEqual(answerListViolations(root, answer(key), manifest, {}), [])
})

test("a known gap stays only while it is still a gap", () => {
  const gaps = { "ThingListResult.rows": "issue" }
  assert.deepEqual(answerListViolations(root, answer(rows()), manifest, gaps), [])
  assert.match(
    answerListViolations(
      root,
      answer(rows(), { more: { type: "boolean" } }),
      manifest,
      gaps,
    )[0],
    /take it out of knownGaps/,
  )
  assert.match(
    answerListViolations(root, answer(rows()), manifest, {
      ...gaps,
      "Gone.rows": "issue",
    })[0],
    /no longer an answer list/,
  )
})

test("an enum counts its variants, a computed constant or a type is refused", () => {
  const check = (whole, maxItems = 64) =>
    answerListViolations(root, answer(rows({ "x-whole": whole, maxItems })), manifest, {})
  assert.deepEqual(check("crates/caps.rs#Kind", 3), [])
  assert.match(
    check("crates/caps.rs#Kind", 2)[0],
    /allows 3, more than the answer's maxItems 2/,
  )
  assert.match(check("crates/caps.rs#MAX_SUM")[0], /not a plain number/)
  assert.match(check("crates/caps.rs#Row")[0], /does not define as a number constant/)
})

test("a JSON entry counts its entries, a generator must set maxItems from the name", () => {
  writeFileSync(
    join(root, "crates/list.json"),
    JSON.stringify({ kinds: ["a", "b", "c"] }),
  )
  writeFileSync(
    join(root, "crates/gen.mjs"),
    "schema.$defs.ThingListResult.properties.rows.maxItems = names.length\n",
  )
  const check = (whole, maxItems = 64) =>
    answerListViolations(root, answer(rows({ "x-whole": whole, maxItems })), manifest, {})
  assert.deepEqual(check("crates/list.json#kinds"), [])
  assert.match(check("crates/list.json#kinds", 2)[0], /allows 3/)
  assert.deepEqual(check("crates/gen.mjs#names.length"), [])
  assert.match(check("crates/gen.mjs#other.length")[0], /does not set rows's maxItems/)
})

test("with several lists, a continuation covers only the lists it names", () => {
  const two = (marker) => ({
    $defs: {
      ThingListResult: {
        type: "object",
        properties: { rows: rows(), names: rows(), more: { type: "boolean", ...marker } },
      },
      Row: { type: "object" },
    },
  })
  assert.equal(answerListViolations(root, two({}), manifest, {}).length, 2)
  const [only] = answerListViolations(root, two({ "x-continues": "rows" }), manifest, {})
  assert.match(only, /^ThingListResult\.names /)
})

test("a result-specific marker covers only its explicitly named list", () => {
  for (const name of ["queueComplete", "unreadableTruncated", "artifactsTotal"]) {
    const field = name === "artifactsTotal" ? { type: "integer" } : { type: "boolean" }
    assert.equal(
      answerListViolations(root, answer(rows(), { [name]: field }), manifest, {}).length,
      1,
    )
    assert.deepEqual(
      answerListViolations(
        root,
        answer(rows(), { [name]: { ...field, "x-continues": "rows" } }),
        manifest,
        {},
      ),
      [],
    )
  }
})

test("a field that only starts with more is not a continuation", () => {
  assert.equal(
    answerListViolations(
      root,
      answer(rows(), { moreInfo: { type: "string" } }),
      manifest,
      {},
    ).length,
    1,
  )
})

test("a generator line counts only for its own definition", () => {
  writeFileSync(
    join(root, "crates/other.mjs"),
    "schema.$defs.OtherResult.properties.rows.maxItems = names.length\n",
  )
  assert.match(
    answerListViolations(
      root,
      answer(rows({ "x-whole": "crates/other.mjs#names.length" })),
      manifest,
      {},
    )[0],
    /does not set rows's maxItems/,
  )
})
