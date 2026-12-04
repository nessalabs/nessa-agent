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
  "pub const MAX_ROWS: usize = 64;\npub const MAX_WIDE: usize = 1_000;\npub enum Kind { A, B }\n",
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
  assert.deepEqual(ok("crates/caps.rs#Kind"), [])
  assert.match(
    ok("crates/caps.rs#MAX_WIDE")[0],
    /1000, more than the answer's maxItems 64/,
  )
  assert.match(ok("crates/caps.rs#MAX_GONE")[0], /does not define/)
  assert.match(ok("crates/missing.rs#MAX_ROWS")[0], /does not exist/)
  assert.match(ok("MAX_ROWS")[0], /must be/)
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
