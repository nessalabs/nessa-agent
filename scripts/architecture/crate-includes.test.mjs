import assert from "node:assert/strict"
import test from "node:test"
import { crateIncludeFailures, crateIncludes, filesThatUse } from "./crate-includes.mjs"

const from = "crates/chats/src/lib.rs"
const to = "crates/stores/src/shared.rs"
const line = '#[path = "../../stores/src/shared.rs"]\npub mod stores;\n'
const gated = `#[cfg(test)]\n${line}`
const one = { includes: [{ from, to }] }

const only = (failures, pattern) => {
  assert.equal(failures.length, 1, failures.join("\n"))
  assert.match(failures[0], pattern)
}

test("[BORDER-009] a file of another crate is found however it is taken in", () => {
  for (const text of [
    line,
    '    #[path = "../../stores/src/shared.rs"]\n    mod stores;\n',
    '#[cfg_attr(test, path = "../../stores/src/shared.rs")]\nmod stores;\n',
    'include!("../../stores/src/shared.rs");\n',
  ])
    assert.deepEqual(
      crateIncludes([[from, text]]).map((found) => found.to),
      [to],
      text,
    )
  for (const text of [
    '#[path = "../tests/support.rs"]\nmod support;\n',
    '#[path = "../../../verification/golden.rs"]\nmod golden;\n',
    'include!("tables.rs");\n',
  ])
    assert.deepEqual(crateIncludes([[from, text]]), [], text)
})

test("[BORDER-009] it is refused unless it is listed, once, and only for tests", () => {
  only(crateIncludeFailures([[from, gated]], { includes: [] }), /a file of another crate/)
  assert.deepEqual(crateIncludeFailures([[from, gated]], one), [])
  only(crateIncludeFailures([[from, line]], one), /without #\[cfg\(test\)\]/)
  only(
    crateIncludeFailures([[from, `#[cfg(any(test, feature = "x"))]\n${line}`]], one),
    /without #\[cfg\(test\)\]/,
  )
  only(crateIncludeFailures([[from, gated + gated]], one), /2 times, not once/)
  only(crateIncludeFailures([[from, ""]], one), /0 times, not once; take it off/)
  const support = "crates/chats/tests/support.rs"
  assert.deepEqual(
    crateIncludeFailures([[support, line]], { includes: [{ from: support, to }] }),
    [],
  )
})

test("[BORDER-010] the files that lean on it are counted, and the count only falls", () => {
  const modules = ["infrastructure", "stores"]
  const sources = [
    [from, gated],
    ["crates/chats/tests/a.rs", "use crate::infrastructure::Store;"],
    ["crates/chats/tests/b.rs", "use crate::{domain::{Id, stores}, stores::Store};"],
    ["crates/chats/tests/c.rs", "use crate::domain::{infrastructure};"],
    ["crates/chats/tests/d.rs", "use crate::work::infrastructure::Box;"],
    ["crates/other/tests/e.rs", "use crate::infrastructure::Store;"],
  ]
  const table = (files) => ({ includes: [{ from, to, modules, files }] })
  assert.equal(filesThatUse(sources, table(2).includes[0]), 2)
  assert.deepEqual(crateIncludeFailures(sources, table(2)), [])
  assert.deepEqual(crateIncludeFailures(sources, table(2), table(3)), [])
  only(crateIncludeFailures(sources, table(3), table(3)), /2 files .* not 3/)
  only(crateIncludeFailures(sources, table(2), table(1)), /the base has 1/)
  only(crateIncludeFailures([[from, gated]], table(0)), /nothing uses .* remove it/)
})
